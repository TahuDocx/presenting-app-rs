//! presenting_stage::media -- Loads pictures off the UI thread, keeps them, and draws them.
//! Layer: stage  Rank: 2
//! Invariant: reading files is the loader's work (the app gives it); a picture that cannot be read
//! counts as loaded and draws nothing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use presenting_core::screens::COLOR_SOURCE;
use presenting_core::stage_host::{STAGE_HEIGHT, STAGE_WIDTH};
use presenting_core::types::{BackgroundFit, BackgroundKind};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
  Canvas, Data, FilterMode, Image, MipmapMode, Paint, Rect, SamplingOptions, surfaces,
};

use crate::css::parse_color;

/// Memory for pictures that are not on screen; the least recently used ones go first.
const CACHE_LIMIT_BYTES: usize = 256 * 1024 * 1024;
/// Pictures a store reads at the same time; a slide grid asks for dozens at once.
const READERS: usize = 3;

/// What the loader gives for a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureSource {
  /// The bytes of the picture file.
  File,
  /// A PNG of the first moment of a video, or of a picture in a format Skia does not know.
  Still,
}

/// Reads the bytes for a `media://` address; `None` when it is missing or not allowed.
/// Runs on a worker thread and may take a while.
pub type PictureLoader = Arc<dyn Fn(&str, PictureSource) -> Option<Vec<u8>> + Send + Sync>;

enum Picture {
  Loading,
  Ready { image: Image, used: u64 },
  Broken,
}

/// Pictures that wait for a reader, the newest last, and the number of running readers.
#[derive(Default)]
struct Queue {
  waiting: Vec<(String, BackgroundKind)>,
  readers: usize,
}

/// The pictures of the stage by address.
///
/// shortcut: a file that changes on disk keeps its old picture until it leaves the cache.
pub struct PictureStore {
  loader: PictureLoader,
  /// Larger pictures are made smaller, as long as they still cover a 16:9 frame of this width.
  max_width: u32,
  queue: Arc<Mutex<Queue>>,
  pictures: HashMap<String, Picture>,
  sender: Sender<(String, Option<Image>)>,
  receiver: Receiver<(String, Option<Image>)>,
  /// Pictures sent by the workers and pictures taken in here.
  finished: Arc<AtomicUsize>,
  taken: usize,
  uses: u64,
}

impl PictureStore {
  /// A store that reads with `loader` for frames up to `max_width` pixels wide.
  #[must_use]
  pub fn new(loader: PictureLoader, max_width: u32) -> Self {
    let (sender, receiver) = mpsc::channel();
    Self {
      loader,
      max_width,
      queue: Arc::default(),
      pictures: HashMap::new(),
      sender,
      receiver,
      finished: Arc::default(),
      taken: 0,
      uses: 0,
    }
  }

  /// Starts to load `src` unless it is known; the newest request goes first. A video gives its still
  /// picture. A color (`COLOR_SOURCE`) is ready at once.
  ///
  /// # Side Effects
  /// May start a thread, which ends by itself when nothing waits.
  pub fn request(&mut self, src: &str, kind: BackgroundKind) {
    if self.pictures.contains_key(src) {
      return;
    }
    if let Some(color) = src.strip_prefix(COLOR_SOURCE) {
      let used = self.uses;
      let picture =
        one_color(color).map_or(Picture::Broken, |image| Picture::Ready { image, used });
      self.pictures.insert(src.to_string(), picture);
      return;
    }
    self.pictures.insert(src.to_string(), Picture::Loading);
    let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
    queue.waiting.push((src.to_string(), kind));
    if queue.readers == READERS {
      return;
    }
    queue.readers += 1;
    drop(queue);
    let (loader, sender) = (Arc::clone(&self.loader), self.sender.clone());
    let (finished, queue) = (Arc::clone(&self.finished), Arc::clone(&self.queue));
    let max_width = self.max_width;
    std::thread::spawn(move || {
      while let Some((src, kind)) = next_waiting(&queue) {
        let image = read(&loader, &src, kind, max_width);
        if image.is_none() {
          tracing::warn!(%src, "Could not read a stage picture");
        }
        let _ = sender.send((src, image));
        finished.fetch_add(1, Ordering::Release);
      }
    });
  }

  /// True when a loaded picture waits to be taken in with `collect`.
  #[must_use]
  pub fn has_news(&self) -> bool {
    self.finished.load(Ordering::Acquire) != self.taken
  }

  /// True while a worker still reads a picture.
  #[must_use]
  pub fn is_loading(&self) -> bool {
    let is_open = |picture: &Picture| matches!(picture, Picture::Loading);
    let open = self.pictures.values().filter(|p| is_open(p)).count();
    open > self.finished.load(Ordering::Acquire) - self.taken
  }

  /// Takes in the pictures the workers finished; true when there were any.
  pub fn collect(&mut self) -> bool {
    let mut has_new = false;
    while self.has_news() {
      let Ok((src, image)) = self.receiver.try_recv() else {
        break;
      };
      self.taken += 1;
      has_new = true;
      let used = self.uses;
      let picture = image.map_or(Picture::Broken, |image| Picture::Ready { image, used });
      self.pictures.insert(src, picture);
    }
    if has_new {
      self.trim();
    }
    has_new
  }

  /// True when `src` needs no more waiting: it is ready or cannot be read.
  #[must_use]
  pub fn is_decoded(&self, src: &str) -> bool {
    !matches!(self.pictures.get(src), None | Some(Picture::Loading))
  }

  /// True when `src` cannot be read.
  #[must_use]
  pub fn is_broken(&self, src: &str) -> bool {
    matches!(self.pictures.get(src), Some(Picture::Broken))
  }

  /// Forgets that `src` could not be read, so the next request tries it again.
  pub fn retry_broken(&mut self, src: &str) {
    if self.is_broken(src) {
      self.pictures.remove(src);
    }
  }

  /// The picture of `src` once it is ready.
  pub fn get(&mut self, src: &str) -> Option<Image> {
    self.uses += 1;
    match self.pictures.get_mut(src) {
      Some(Picture::Ready { image, used }) => {
        *used = self.uses;
        Some(image.clone())
      }
      _ => None,
    }
  }

  /// Drops the least recently used pictures above the memory limit.
  fn trim(&mut self) {
    let size = |image: &Image| image.width() as usize * image.height() as usize * 4;
    let mut ready: Vec<(u64, usize, String)> = Vec::new();
    for (src, picture) in &self.pictures {
      if let Picture::Ready { image, used } = picture {
        ready.push((*used, size(image), src.clone()));
      }
    }
    ready.sort_unstable();
    let mut total: usize = ready.iter().map(|(_, bytes, _)| bytes).sum();
    for (_, bytes, src) in ready {
      if total <= CACHE_LIMIT_BYTES {
        break;
      }
      total -= bytes;
      self.pictures.remove(&src);
    }
  }
}

/// A small 16:9 picture in a CSS color.
fn one_color(color: &str) -> Option<Image> {
  let mut surface = surfaces::raster_n32_premul((16, 9))?;
  surface.canvas().clear(parse_color(color)?);
  Some(surface.image_snapshot())
}

/// The newest waiting picture. `None` ends the reader: it no longer counts as running.
fn next_waiting(queue: &Mutex<Queue>) -> Option<(String, BackgroundKind)> {
  let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
  let next = queue.waiting.pop();
  if next.is_none() {
    queue.readers -= 1;
  }
  next
}

/// Reads and decodes one picture; a format Skia does not know comes as a still.
fn read(loader: &PictureLoader, src: &str, kind: BackgroundKind, max_width: u32) -> Option<Image> {
  let from = |source| loader(src, source).and_then(|bytes| decode(&bytes, max_width));
  match kind {
    BackgroundKind::Image => from(PictureSource::File).or_else(|| from(PictureSource::Still)),
    BackgroundKind::Video => from(PictureSource::Still),
  }
}

/// Decodes `bytes`, not larger than a frame of `max_width` needs, with smaller copies for sharp small
/// frames.
fn decode(bytes: &[u8], max_width: u32) -> Option<Image> {
  let image = Image::from_encoded(Data::new_copy(bytes))?;
  let (width, height) = (image.width() as f32, image.height() as f32);
  let max_height = (max_width * STAGE_HEIGHT).div_ceil(STAGE_WIDTH);
  let scale = (max_width as f32 / width).max(max_height as f32 / height);
  let image = if scale < 1.0 {
    let size = (
      (width * scale).round().max(1.0),
      (height * scale).round().max(1.0),
    );
    let mut surface = surfaces::raster_n32_premul((size.0 as i32, size.1 as i32))?;
    let target = Rect::from_wh(size.0, size.1);
    let source = image.with_default_mipmaps().unwrap_or(image);
    let paint = Paint::default();
    surface.canvas().draw_image_rect_with_sampling_options(
      &source,
      None,
      target,
      sampling(&source),
      &paint,
    );
    surface.image_snapshot()
  } else {
    image.make_raster_image(None, None)?
  };
  Some(image.with_default_mipmaps().unwrap_or(image))
}

fn sampling(image: &Image) -> SamplingOptions {
  let small_copies = if image.has_mipmaps() {
    MipmapMode::Linear
  } else {
    MipmapMode::None
  };
  SamplingOptions::new(FilterMode::Linear, small_copies)
}

/// Draws `image` in `area`: `Cover` fills it and cuts what is too much, `Contain` shows all of it.
///
/// # Side Effects
/// Draws on `canvas`; its state is the same afterwards.
pub fn draw_picture(canvas: &Canvas, image: &Image, area: Rect, fit: BackgroundFit) {
  let (width, height) = (image.width() as f32, image.height() as f32);
  let (across, down) = (area.width() / width, area.height() / height);
  let scale = match fit {
    BackgroundFit::Cover => across.max(down),
    BackgroundFit::Contain => across.min(down),
  };
  let (w, h) = (width * scale, height * scale);
  let left = area.left + (area.width() - w) / 2.0;
  let top = area.top + (area.height() - h) / 2.0;
  canvas.save();
  canvas.clip_rect(area, None, true);
  let target = Rect::from_xywh(left, top, w, h);
  let source = Rect::from_wh(width, height);
  let source = Some((&source, SrcRectConstraint::Fast));
  let paint = Paint::default();
  canvas.draw_image_rect_with_sampling_options(image, source, target, sampling(image), &paint);
  canvas.restore();
}
