//! presenting_stage::renderer -- Draws an `OutputState` into frames for the windows that show it.
//! Layer: stage  Rank: 2 (state-driven; NEVER imports ui or mutable app state)
//! Invariant: the same states at the same times give the same frames, whichever window asks.

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::output_diff::diff_output_state;
use presenting_core::screens::state_with_look;
use presenting_core::stage_host::{
  STAGE_HEIGHT, STAGE_WIDTH, StageFrame, StageRenderHost, Thumbnail, WallClock,
};
use presenting_core::timers::FormattedTimerDisplay;
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundSpec, LayoutElement, LayoutElementType, OutputState,
  TextAlign, TextStyle,
};
use presenting_core::video::VideoOpener;
use skia_safe::{
  AlphaType, Canvas, Color, Color4f, ColorType, Image, ImageInfo, Paint, RRect, Rect, surfaces,
};

use crate::background::{BackgroundFade, Cover};
use crate::dissolve::{Dissolve, DissolveOptions};
use crate::elements::{Tools, VIDEO_COLOR, draw_element, draw_source, picture_of, with_timer_text};
use crate::layers::{
  LayerKeys, LayerPlan, fade_duration_ms, foreground_elements, is_covered, plan_layers, safe_area,
};
use crate::media::{PictureLoader, PictureStore, draw_picture};
use crate::overlays::{
  draw_overlays, place_message, place_overlays, prop_picture, timer_displays, timer_text,
};
use crate::surface::draw_on;
use crate::text::{FontBook, TextLook, with_opacity};
use crate::ticker::{self, Ticker};
use crate::video::VideoStore;
use crate::video_layer::{VideoLayer, VideoView};

/// React's logo cover, and the built-in card on it.
const LOGO_BACKDROP: Color = Color::from_rgb(0x0D, 0x0B, 0x08);
const CARD_FILL: Color = Color::from_rgb(0x1E, 0x1B, 0x15);
const CARD_BORDER: Color = Color::from_rgb(0x47, 0x43, 0x39);
const CARD_TEXT: Color = Color::from_rgb(0xFA, 0xFA, 0xF9);

/// Pictures for slide cards are read for this width: a card is at most about 250 px wide, twice that
/// on a dense screen, and a grid on a large screen shows over a hundred.
const CARD_PICTURE_WIDTH: u32 = 640;

/// A layer that was drawn once: key, frame width and picture.
type Drawn = (u64, u32, Image);

/// Text layers to keep: the slide and the one that fades out, for the preview and the Output window.
const MAX_CONTENT_LAYERS: usize = 4;

/// One audience output: what it shows, and what was drawn for it.
#[derive(Default)]
struct Screen {
  shown: Option<Shown>,
  content_layers: Vec<Drawn>,
  /// The running text of the message bar.
  ticker: Ticker,
}

/// Used frames to keep: one for each window.
const MAX_USED_FRAMES: usize = 3;

/// The state on stage with the fades of its layers.
struct Shown {
  state: Rc<OutputState>,
  keys: LayerKeys,
  background: BackgroundFade,
  content: Dissolve<Rc<OutputState>>,
  message: Dissolve<Rc<OutputState>>,
  overlays: Dissolve<Rc<OutputState>>,
  logo: Dissolve<Rc<OutputState>>,
  black: Dissolve<()>,
}

impl Shown {
  /// The first state: everything shows at once.
  fn new(state: Rc<OutputState>) -> Self {
    let keys = LayerKeys::default();
    let plan = plan_layers(&state, false);
    Self {
      background: BackgroundFade::new(plan.background.map(|spec| (keys.background, spec))),
      content: Dissolve::new(plan.content.then_some(keys.content), &state),
      message: Dissolve::new(plan.message.then_some(keys.message), &state),
      overlays: Dissolve::new(plan.overlays.then_some(keys.overlays), &state),
      logo: Dissolve::new(plan.logo.then_some(0), &state),
      black: Dissolve::new(plan.black.then_some(0), &()),
      state,
      keys,
    }
  }

  /// Starts the fades from the shown state to `next`.
  fn change(&mut self, next: Rc<OutputState>) {
    self.keys.bump(&diff_output_state(Some(&self.state), &next));
    let plan = plan_layers(&next, false);
    let duration = fade_duration_ms(&next, false, false);
    let under = |cover: Cover| DissolveOptions {
      hold: cover.now,
      instant: cover.before,
    };
    let cover = Cover {
      now: is_covered(&next, false),
      before: is_covered(&self.state, false),
    };
    let under_cover = under(cover);
    // A service video covers background and text too; its own fade shows the change.
    let video_cover = Cover {
      now: cover.now || plan.video,
      before: cover.before || plan_layers(&self.state, false).video,
    };
    let desired = plan.background.map(|spec| (self.keys.background, spec));
    self.background.set(desired, duration, video_cover);
    let content = plan.content.then_some(self.keys.content);
    self
      .content
      .set(content, &next, duration, under(video_cover));
    let message = plan.message.then_some(self.keys.message);
    self.message.set(message, &next, duration, under_cover);
    // They lie above the logo, so only black covers them.
    let under_black = under(Cover {
      now: plan.black,
      before: plan_layers(&self.state, false).black,
    });
    let overlays = plan.overlays.then_some(self.keys.overlays);
    self.overlays.set(overlays, &next, duration, under_black);
    let plain = DissolveOptions::default();
    let logo = plan.logo.then_some(0);
    self.logo.set(logo, &next, duration, plain);
    self
      .black
      .set(plan.black.then_some(0), &(), duration, plain);
    self.state = next;
  }

  /// Whether the picture or video of the background can be drawn.
  fn is_decoded(&self, tools: &Tools) -> bool {
    let plan = plan_layers(&self.state, false);
    plan.background.is_none_or(|spec| {
      if spec.kind == BackgroundKind::Video && tools.videos.is_on() {
        tools.videos.is_decoded(&spec.src)
      } else {
        tools.pictures.is_decoded(&spec.src)
      }
    })
  }

  /// Whether what comes under or after the service video can be drawn.
  fn is_ready(&self, tools: &Tools) -> bool {
    let plan = plan_layers(&self.state, false);
    let still = service_video_src(&self.state).filter(|_| plan.video);
    still.map_or_else(
      || self.is_decoded(tools),
      |src| tools.pictures.is_decoded(src),
    )
  }

  /// Moves the fades to `now_ms`; under a video that fades in (`holds_slide`), the slide stays as it is.
  fn advance(&mut self, now_ms: i64, tools: &Tools, holds_slide: bool) {
    let is_decoded = self.is_decoded(tools);
    if !holds_slide {
      self.background.advance(now_ms, is_decoded);
      self.content.advance(now_ms);
    }
    self.message.advance(now_ms);
    self.overlays.advance(now_ms);
    self.logo.advance(now_ms);
    self.black.advance(now_ms);
  }

  /// The elements of the slides on screen, also of one that fades out.
  fn foreground(&self) -> Vec<&LayoutElement> {
    let slides = pictures(&self.content, &self.state);
    slides
      .flat_map(|(state, _)| foreground_elements(state))
      .collect()
  }

  /// Address and loop of every video on stage: the state's own and those that fade out.
  fn videos(&self) -> Vec<(String, bool)> {
    let backgrounds = self.background.view().map(|(spec, _)| spec);
    let logos = pictures(&self.logo, &self.state).filter_map(|(state, _)| logo_picture(state));
    let specs = backgrounds
      .chain(logos)
      .filter(|spec| spec.kind == BackgroundKind::Video)
      .map(|spec| (spec.src.clone(), spec.loop_playback != Some(false)));
    // React plays the videos of a slide in a loop.
    let elements = plan_layers(&self.state, false).slide_backgrounds;
    let elements = elements
      .into_iter()
      .chain(self.foreground())
      .filter_map(picture_of)
      .filter(|(_, kind)| *kind == BackgroundKind::Video)
      .map(|(src, _)| (src.to_string(), true));
    specs.chain(elements).collect()
  }

  fn is_animating(&self) -> bool {
    self.background.is_animating()
      || self.content.is_animating()
      || self.message.is_animating()
      || self.overlays.is_animating()
      || self.logo.is_animating()
      || self.black.is_animating()
  }
}

impl Screen {
  /// Makes `next` the state on this output. A change that nobody sees does not fade.
  fn change(&mut self, next: Rc<OutputState>) {
    let Some(shown) = &mut self.shown else {
      self.shown = Some(Shown::new(next));
      return;
    };
    let before = Rc::clone(&shown.state);
    let keys = shown.keys;
    shown.change(Rc::clone(&next));
    // The slide changed in a way that does not fade, for example the safe area.
    let is_same = before.content == next.content
      && before.template == next.template
      && before.timers == next.timers
      && before.safe_area_pct == next.safe_area_pct;
    if !is_same && shown.keys.content == keys.content {
      self
        .content_layers
        .retain(|(key, _, _)| *key != keys.content);
    }
  }

  /// The slide text and shapes of `state` as one picture, from the last frames when it is there.
  fn content_layer(
    &mut self,
    tools: &mut Tools,
    clock: &WallClock,
    key: u64,
    state: &OutputState,
    width: u32,
  ) -> Option<Image> {
    let mut layers = self.content_layers.iter();
    if let Some(at) = layers.position(|(known, w, _)| (*known, *w) == (key, width)) {
      let layer = self.content_layers.remove(at);
      let image = layer.2.clone();
      self.content_layers.push(layer); // the last one used comes last
      return Some(image);
    }
    let size = StageFrame::size(width);
    let size = (size.0 as i32, size.1 as i32);
    // The same pixel order as the frame: blending then needs no conversion.
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let scale = width as f32 / STAGE_WIDTH as f32;
    surface.canvas().scale((scale, scale));
    draw_content(tools, surface.canvas(), state, clock);
    let image = surface.image_snapshot();
    self.content_layers.push((key, width, image.clone()));
    Some(image)
  }

  /// Moves the running messages of `shown` to `now_ms`, also the one that fades out or is covered.
  fn move_ticker(&mut self, tools: &mut Tools, shown: &Shown, now_ms: i64) {
    let current = Some((shown.keys.message, &*shown.state));
    let outgoing = shown.message.view().outgoing;
    let outgoing = outgoing.and_then(|(state, _)| Some((shown.message.outgoing_key()?, &**state)));
    let keys = [current, outgoing].map(|entry| entry.map(|(key, _)| key));
    self.ticker.keep(&keys);
    for (key, state) in [current, outgoing].into_iter().flatten() {
      if let Some(message) = state.message.as_ref().filter(|message| message.visible) {
        let room = safe_area(state).2;
        self.ticker.advance(tools, key, message, room, now_ms);
      }
    }
  }
}

/// The stage renderer.
///
/// Without `with_videos`, a video shows one still picture.
pub struct StageRenderer {
  tools: Tools,
  service_video: VideoLayer,
  /// The service video has another picture than in the last frame.
  has_video_news: bool,
  /// Small pictures for thumbnails, so a large grid never pushes out or delays a live picture.
  card_pictures: PictureStore,
  main: Screen,
  /// The outputs with a look of their own, by id.
  others: Vec<(String, Screen)>,
  /// Frames that are not needed any more; a new one of 8 MB takes over a millisecond.
  used_frames: Vec<StageFrame>,
  clock: WallClock,
  /// The timers of the shown state as they read now.
  timers: Vec<FormattedTimerDisplay>,
  is_stale: bool,
}

impl StageRenderer {
  /// A renderer without pictures, for text only.
  #[must_use]
  pub fn new() -> Self {
    Self::with_loader(Arc::new(|_, _| None))
  }

  /// A renderer that reads pictures with `loader`. Reads the system's font list, which takes a moment.
  #[must_use]
  pub fn with_loader(loader: PictureLoader) -> Self {
    Self {
      card_pictures: PictureStore::new(Arc::clone(&loader), CARD_PICTURE_WIDTH),
      tools: Tools {
        fonts: FontBook::new(),
        pictures: PictureStore::new(loader, STAGE_WIDTH),
        videos: VideoStore::default(),
      },
      service_video: VideoLayer::default(),
      has_video_news: false,
      main: Screen::default(),
      others: Vec::new(),
      used_frames: Vec::new(),
      clock: WallClock::default(),
      timers: Vec::new(),
      is_stale: false,
    }
  }

  /// This renderer, but videos on stage move; `opener` reads them.
  #[must_use]
  pub fn with_videos(mut self, opener: VideoOpener) -> Self {
    self.service_video = VideoLayer::new(Arc::clone(&opener));
    self.tools.videos = VideoStore::new(opener);
    self
  }

  /// Gives the service video of `state` to its layer, with a fade of `duration_ms`.
  fn set_video(&mut self, state: &OutputState, duration_ms: f64) {
    let playback = state.video_playback.as_ref().and_then(Option::as_ref);
    let playback = playback.filter(|_| plan_layers(state, false).video);
    self.service_video.set(playback, duration_ms);
  }

  /// Brings the service video to the time of the clock.
  fn follow_video(&mut self) {
    self.has_video_news |= self.service_video.follow(self.clock.epoch_ms);
  }

  /// True while a picture, or the next pictures of a video, are still being read.
  #[must_use]
  pub fn is_loading(&self) -> bool {
    self.tools.pictures.is_loading()
      || self.tools.videos.is_loading()
      || self.service_video.is_loading()
  }

  /// All outputs, the main one first.
  fn screens(&self) -> impl Iterator<Item = &Screen> {
    let others = self.others.iter().map(|(_, screen)| screen);
    std::iter::once(&self.main).chain(others)
  }

  fn screens_mut(&mut self) -> impl Iterator<Item = &mut Screen> {
    let others = self.others.iter_mut().map(|(_, screen)| screen);
    std::iter::once(&mut self.main).chain(others)
  }

  fn all_shown(&self) -> impl Iterator<Item = &Shown> {
    self.screens().filter_map(|screen| screen.shown.as_ref())
  }

  /// Draws the slide text again on every output that shows an element for which `is_changed`.
  fn forget_content(&mut self, is_changed: impl Fn(&LayoutElement) -> bool) {
    for screen in self.screens_mut() {
      let shown = screen.shown.as_ref();
      if shown.is_some_and(|shown| shown.foreground().into_iter().any(&is_changed)) {
        screen.content_layers.clear();
      }
    }
  }

  /// A black frame, in the memory of a used one if there is one of this size.
  fn black_frame(&mut self, width: u32) -> StageFrame {
    let size = StageFrame::size(width);
    let mut used = self.used_frames.iter();
    let Some(at) = used.position(|frame| (frame.width, frame.height) == size) else {
      return StageFrame::black(width);
    };
    let mut frame = self.used_frames.swap_remove(at);
    frame.blacken();
    frame
  }

  /// True while a message runs on screen.
  fn is_running(&self) -> bool {
    self.all_shown().any(|shown| {
      let message = shown.state.message.as_ref();
      message.is_some_and(ticker::runs) && plan_layers(&shown.state, false).message
    })
  }

  /// The main output (`None`) or one of the others.
  fn screen_mut(&mut self, at: Option<usize>) -> &mut Screen {
    at.map_or(&mut self.main, |at| &mut self.others[at].1)
  }

  /// Takes in new pictures and brings the videos of all outputs to `now_ms`, for frames of `width` pixels.
  fn advance_media(&mut self, now_ms: i64, width: u32) {
    if self.tools.pictures.collect() {
      self.forget_content(|_| true);
    }
    self.service_video.fit(width);
    self.follow_video(); // opens at the first frame, when the width is known
    self.has_video_news = false;
    if self.tools.videos.is_on() {
      let wanted: Vec<_> = self.all_shown().flat_map(Shown::videos).collect();
      self.tools.videos.keep(&wanted, width);
      if self.tools.videos.advance(now_ms) {
        self.forget_content(|element| {
          picture_of(element).is_some_and(|(_, kind)| kind == BackgroundKind::Video)
        });
      }
    }
    let is_ready = self.all_shown().all(|shown| shown.is_ready(&self.tools));
    self.service_video.advance(now_ms, is_ready);
  }

  /// The frame of the main output (`None`) or of one of the others at `now_ms`.
  fn draw(&mut self, at: Option<usize>, now_ms: i64, width: u32) -> StageFrame {
    self.is_stale = false;
    let mut frame = self.black_frame(width);
    if self.main.shown.is_none() {
      return frame;
    }
    self.advance_media(now_ms, frame.width);
    let mut screen = std::mem::take(self.screen_mut(at));
    let Some(mut shown) = screen.shown.take() else {
      return frame;
    };
    let holds_slide = self.service_video.is_fading_in();
    shown.advance(now_ms, &self.tools, holds_slide);
    screen.move_ticker(&mut self.tools, &shown, now_ms);

    // Draw the layers first: `draw_on` borrows the frame.
    let view = shown.content.view();
    let mut layer = |key, state: &OutputState| {
      screen.content_layer(&mut self.tools, &self.clock, key, state, frame.width)
    };
    let outgoing = view.outgoing.and_then(|(state, opacity)| {
      let key = shown.content.outgoing_key()?;
      Some((layer(key, state)?, opacity))
    });
    let active = view.active.and_then(|opacity| {
      let key = shown.keys.content;
      Some((layer(key, &shown.state)?, opacity))
    });
    let live = [shown.content.outgoing_key(), Some(shown.keys.content)];
    let layers = &mut screen.content_layers;
    layers.retain(|(key, _, _)| live.contains(&Some(*key)));
    let too_many = layers.len().saturating_sub(MAX_CONTENT_LAYERS);
    layers.drain(..too_many);

    let tools = &mut self.tools;
    let service_video = &self.service_video;
    let ticker = &screen.ticker;
    let clock = self.clock;
    let scale = frame.width as f32 / STAGE_WIDTH as f32;
    let drawn = draw_on(&mut frame, |canvas| {
      canvas.save();
      canvas.scale((scale, scale));
      for (spec, opacity) in shown.background.view() {
        with_opacity(canvas, opacity, || draw_background(tools, canvas, spec));
      }
      draw_slide_backgrounds(tools, canvas, &shown.state, false);
      canvas.restore();
      for (image, opacity) in outgoing.iter().chain(&active) {
        let mut paint = Paint::default();
        paint.set_alpha_f(*opacity);
        canvas.draw_image(image, (0, 0), Some(&paint));
      }
      canvas.scale((scale, scale));
      for video in service_video.view() {
        with_opacity(canvas, video.opacity, || {
          draw_service_video(tools, canvas, video, service_video.is_on());
        });
      }
      let keys = [shown.message.outgoing_key(), Some(shown.keys.message)];
      let view = shown.message.view();
      let outgoing = view.outgoing.map(|(state, opacity)| (&**state, opacity));
      let active = view.active.map(|opacity| (&*shown.state, opacity));
      for (key, part) in keys.into_iter().zip([outgoing, active]) {
        let (Some(key), Some((state, opacity))) = (key, part) else {
          continue;
        };
        with_opacity(canvas, opacity, || {
          draw_message(tools, canvas, state, Some((ticker, key)));
        });
      }
      for (state, opacity) in pictures(&shown.logo, &shown.state) {
        with_opacity(canvas, opacity, || draw_logo(tools, canvas, state));
      }
      for (state, opacity) in pictures(&shown.overlays, &shown.state) {
        with_opacity(canvas, opacity, || {
          draw_overlay_layer(tools, canvas, state, &clock, now_ms);
        });
      }
      let black = shown.black.view();
      let blacks = black.outgoing.map(|(_, opacity)| opacity);
      for opacity in blacks.into_iter().chain(black.active) {
        canvas.draw_color(Color4f::new(0.0, 0.0, 0.0, opacity), None);
      }
    });
    log_failure(drawn);
    screen.shown = Some(shown);
    *self.screen_mut(at) = screen;
    frame
  }

  /// True while a timer on screen blinks.
  fn is_blinking(&self) -> bool {
    let shows = |shown: &Shown| plan_layers(&shown.state, false).overlays;
    self.timers.iter().any(|timer| timer.is_blinking) && self.all_shown().any(shows)
  }
}

impl Default for StageRenderer {
  fn default() -> Self {
    Self::new()
  }
}

impl StageRenderHost for StageRenderer {
  fn set_state(&mut self, state: &OutputState) {
    if let Some(shown) = &self.main.shown
      && *shown.state == *state
    {
      return;
    }
    self.is_stale = true;
    let next = Rc::new(state.clone());
    let is_hidden = |shown: &Shown| is_covered(&shown.state, false);
    let fade = if self.main.shown.as_ref().is_none_or(is_hidden) {
      0.0 // nobody sees the change
    } else {
      fade_duration_ms(&next, false, false)
    };
    self.set_video(&next, fade);
    let looks = state.screen_overrides.as_ref();
    self
      .others
      .retain(|(id, _)| looks.is_some_and(|looks| looks.contains_key(id)));
    let mut changes = vec![(None, Rc::clone(&next))];
    for (id, look) in looks.into_iter().flatten() {
      let at = self.others.iter().position(|(known, _)| known == id);
      let at = at.unwrap_or_else(|| {
        self.others.push((id.clone(), Screen::default()));
        self.others.len() - 1
      });
      changes.push((Some(at), Rc::new(state_with_look(state, look))));
    }
    let videos_move = self.tools.videos.is_on();
    for (at, next) in changes {
      let screen = at.map_or(&mut self.main, |at| &mut self.others[at].1);
      let before = screen.shown.as_ref().map(|shown| shown.keys.background);
      screen.change(Rc::clone(&next));
      let after = screen.shown.as_ref().map(|shown| shown.keys.background);
      if before.is_some()
        && after != before
        && let Some(background) = &next.background
      {
        self.tools.pictures.retry_broken(&background.src);
        self.tools.videos.retry_broken(&background.src);
      }
      // Ask now, so they are there when the layers are drawn.
      // Videos open at the next frame, when its width is known.
      for (src, kind) in pictures_of(&next, false) {
        if kind == BackgroundKind::Image || !videos_move {
          self.tools.pictures.request(src, kind);
        }
      }
    }
    self.timers = timer_displays(&next, &self.clock);
    self.follow_video();
  }

  fn set_clock(&mut self, clock: WallClock) {
    self.clock = clock;
    self.follow_video();
    let Some(shown) = &self.main.shown else {
      return;
    };
    let timers = timer_displays(&shown.state, &clock);
    if timers == self.timers {
      return;
    }
    self.timers = timers;
    self.is_stale = true;
    self.forget_content(is_timer_element);
  }

  fn is_playing(&self) -> bool {
    self.tools.videos.is_playing() || self.service_video.is_moving()
  }

  fn needs_frame(&self, now_ms: i64) -> bool {
    self.is_stale
      || self.has_video_news
      || self.tools.videos.is_due(now_ms)
      || self.tools.pictures.has_news()
      || self.all_shown().any(Shown::is_animating)
      || self.service_video.is_animating()
      || self.is_blinking()
      || self.is_running()
  }

  fn render(&mut self, now_ms: i64, width: u32) -> StageFrame {
    self.draw(None, now_ms, width)
  }

  fn render_screen(&mut self, screen: &str, now_ms: i64, width: u32) -> StageFrame {
    let at = self.others.iter().position(|(id, _)| id == screen);
    self.draw(at, now_ms, width)
  }

  fn recycle(&mut self, frame: StageFrame) {
    if self.used_frames.len() == MAX_USED_FRAMES {
      self.used_frames.remove(0);
    }
    self.used_frames.push(frame);
  }

  fn render_thumbnail(&mut self, state: &OutputState, width: u32) -> Thumbnail {
    std::mem::swap(&mut self.tools.pictures, &mut self.card_pictures);
    let videos = std::mem::take(&mut self.tools.videos);
    let mut frame = StageFrame::black(width);
    let scale = frame.width as f32 / STAGE_WIDTH as f32;
    let tools = &mut self.tools;
    let clock = self.clock;
    let drawn = draw_on(&mut frame, |canvas| {
      canvas.scale((scale, scale));
      let plan: LayerPlan = plan_layers(state, true);
      if let Some(spec) = plan.background {
        draw_background(tools, canvas, spec);
      }
      draw_slide_backgrounds(tools, canvas, state, true);
      if plan.video {
        canvas.draw_color(Color4f::from(VIDEO_COLOR), None);
        if let Some(src) = service_video_src(state) {
          draw_video_still(tools, canvas, src);
        }
      }
      if plan.content {
        draw_content(tools, canvas, state, &clock);
      }
      if plan.message {
        draw_message(tools, canvas, state, None);
      }
      if plan.logo {
        draw_logo(tools, canvas, state);
      }
      if plan.overlays {
        draw_overlay_layer(tools, canvas, state, &clock, 0);
      }
      if plan.black {
        canvas.draw_color(Color4f::from(Color::BLACK), None);
      }
    });
    log_failure(drawn);
    std::mem::swap(&mut self.tools.pictures, &mut self.card_pictures);
    self.tools.videos = videos;
    let is_complete = pictures_of(state, true)
      .into_iter()
      .all(|(src, _)| self.card_pictures.is_decoded(src));
    Thumbnail { frame, is_complete }
  }

  fn thumbnails_changed(&mut self) -> bool {
    self.card_pictures.collect()
  }
}

/// Address and kind of every picture that `state` draws.
fn pictures_of(state: &OutputState, is_thumbnail: bool) -> Vec<(&str, BackgroundKind)> {
  let plan = plan_layers(state, is_thumbnail);
  // The live logo is asked for before it shows; a thumbnail draws only what shows.
  let logo = logo_picture(state).filter(|_| plan.logo || !is_thumbnail);
  let backgrounds = plan.background.into_iter().chain(logo);
  let backgrounds = backgrounds.map(|spec| (spec.src.as_str(), spec.kind));
  let elements = plan.slide_backgrounds.into_iter();
  let elements = elements.chain(
    foreground_elements(state)
      .into_iter()
      .filter(|_| plan.content || !is_thumbnail),
  );
  let props = state.props.iter().flatten().filter(|prop| prop.visible);
  let props = props.filter(|_| plan.overlays || !is_thumbnail);
  let props = props.filter_map(prop_picture);
  let video = service_video_src(state).filter(|_| plan.video);
  backgrounds
    .chain(video.map(|src| (src, BackgroundKind::Video)))
    .chain(elements.filter_map(picture_of))
    .chain(props.map(|src| (src, BackgroundKind::Image)))
    .collect()
}

/// The pictures of a dissolving layer with their opacity: the outgoing state, then the current one.
fn pictures<'a>(
  layer: &'a Dissolve<Rc<OutputState>>,
  current: &'a OutputState,
) -> impl Iterator<Item = (&'a OutputState, f32)> {
  let view = layer.view();
  let outgoing = view.outgoing.map(|(state, opacity)| (&**state, opacity));
  let active = view.active.map(|opacity| (current, opacity));
  outgoing.into_iter().chain(active)
}

fn is_timer_element(element: &LayoutElement) -> bool {
  element.element_type == LayoutElementType::Timer
}

fn log_failure(drawn: presenting_core::AppResult<()>) {
  if let Err(error) = drawn {
    tracing::error!(%error, "Could not draw a stage frame");
  }
}

fn stage_area() -> Rect {
  Rect::from_wh(STAGE_WIDTH as f32, STAGE_HEIGHT as f32)
}

fn draw_background(tools: &mut Tools, canvas: &Canvas, spec: &BackgroundSpec) {
  let fit = spec.fit.unwrap_or(BackgroundFit::Cover);
  draw_source(tools, canvas, &spec.src, spec.kind, stage_area(), fit);
}

/// Address of the live service video.
fn service_video_src(state: &OutputState) -> Option<&str> {
  let video = state.video_playback.as_ref()?.as_ref()?;
  Some(&video.src)
}

/// A service video with black around it; a still picture when videos do not move.
fn draw_service_video(tools: &mut Tools, canvas: &Canvas, video: VideoView, is_moving: bool) {
  canvas.draw_color(Color4f::from(Color::BLACK), None);
  if let Some(image) = video.image {
    draw_picture(canvas, image, stage_area(), BackgroundFit::Contain);
  } else if !is_moving {
    draw_video_still(tools, canvas, video.src);
  }
}

/// The still picture of the service video `src`, for cards and without moving videos.
fn draw_video_still(tools: &mut Tools, canvas: &Canvas, src: &str) {
  let (kind, fit) = (BackgroundKind::Video, BackgroundFit::Contain);
  draw_source(tools, canvas, src, kind, stage_area(), fit);
}

/// Backgrounds that belong to the slide: inside the safe area, never fading.
fn draw_slide_backgrounds(
  tools: &mut Tools,
  canvas: &Canvas,
  state: &OutputState,
  is_thumbnail: bool,
) {
  let (left, top, width, height) = safe_area(state);
  canvas.save();
  canvas.translate((left, top));
  for element in plan_layers(state, is_thumbnail).slide_backgrounds {
    draw_element(tools, canvas, element, &state.content, width, height);
  }
  canvas.restore();
}

fn draw_content(tools: &mut Tools, canvas: &Canvas, state: &OutputState, clock: &WallClock) {
  let (left, top, width, height) = safe_area(state);
  canvas.save();
  canvas.translate((left, top));
  for element in foreground_elements(state) {
    if is_timer_element(element) {
      let element = with_timer_text(element, &timer_text(state, clock));
      draw_element(tools, canvas, &element, &state.content, width, height);
    } else {
      draw_element(tools, canvas, element, &state.content, width, height);
    }
  }
  canvas.restore();
}

/// The message bar. `ticker` holds the running texts and the key of this one; without it, as in a
/// thumbnail, and for a static message the text stands still.
fn draw_message(
  tools: &mut Tools,
  canvas: &Canvas,
  state: &OutputState,
  ticker: Option<(&Ticker, u64)>,
) {
  let (left, top, width, height) = safe_area(state);
  canvas.save();
  canvas.translate((left, top));
  let runs = ticker
    .zip(state.message.as_ref())
    .is_some_and(|((ticker, key), message)| {
      ticker.draw(tools, canvas, key, message.position, (width, height))
    });
  if !runs {
    let message = place_message(tools, state, width, height);
    draw_overlays(tools, canvas, message.as_slice(), 0);
  }
  canvas.restore();
}

/// Alert, timers and props.
fn draw_overlay_layer(
  tools: &mut Tools,
  canvas: &Canvas,
  state: &OutputState,
  clock: &WallClock,
  now_ms: i64,
) {
  let (left, top, width, height) = safe_area(state);
  let overlays = place_overlays(tools, state, clock, width, height);
  canvas.save();
  canvas.translate((left, top));
  draw_overlays(tools, canvas, &overlays, now_ms);
  canvas.restore();
}

/// The user's logo picture, when one is set.
fn logo_picture(state: &OutputState) -> Option<&BackgroundSpec> {
  state.logo_media.as_ref()?.as_ref()
}

/// The logo cover: the user's picture, or React's built-in "LOGO" card.
fn draw_logo(tools: &mut Tools, canvas: &Canvas, state: &OutputState) {
  canvas.draw_color(Color4f::from(LOGO_BACKDROP), None);
  if let Some(spec) = logo_picture(state) {
    let fit = spec.fit.unwrap_or(BackgroundFit::Contain);
    draw_source(tools, canvas, &spec.src, spec.kind, stage_area(), fit);
    return;
  }
  // 48 px bold with 0.08 em between the letters, 28 x 56 px padding and a 2 px border.
  let look = TextLook {
    weight: 700.0,
    color: CARD_TEXT,
    align: TextAlign::Left,
    line_height: 1.21, // `normal` in Inter
    letter_spacing: 0.08 * 48.0,
    ..TextLook::new(&TextStyle::default(), 48.0)
  };
  let text = tools.fonts.paragraph(&look, None, "LOGO", false, 1000.0);
  let text_width = text.line_boxes().first().map_or(0.0, |row| row[2]);
  let size = (text_width + 2.0 * 58.0, text.height() + 2.0 * 30.0);
  let stage = stage_area();
  let left = (stage.width() - size.0) / 2.0;
  let top = (stage.height() - size.1) / 2.0;
  let card = RRect::new_rect_xy(Rect::from_xywh(left, top, size.0, size.1), 16.0, 16.0);
  let mut paint = Paint::new(Color4f::from(CARD_BORDER), None);
  paint.set_anti_alias(true);
  canvas.draw_rrect(card, &paint);
  let inner = Rect::from_xywh(left + 2.0, top + 2.0, size.0 - 4.0, size.1 - 4.0);
  paint.set_color(CARD_FILL);
  canvas.draw_rrect(RRect::new_rect_xy(inner, 14.0, 14.0), &paint);
  tools
    .fonts
    .draw(canvas, &text, (left + 58.0, top + 30.0).into());
}

#[cfg(test)]
mod tests {
  use presenting_core::types::{BackgroundPriority, create_initial_output_state};

  use super::*;

  /// Key, width and identity of the kept text layers.
  fn kept(stage: &StageRenderer) -> Vec<(u64, u32, u32)> {
    let layers = stage.main.content_layers.iter();
    layers
      .map(|(key, width, image)| (*key, *width, image.unique_id()))
      .collect()
  }

  #[test]
  fn text_layers_of_two_windows_stay_ready_and_old_widths_go() {
    let mut stage = StageRenderer::new();
    let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
    state.template.transition.duration_ms = 300.0;
    state.content.lines = vec!["one".to_string()];
    stage.set_state(&state);
    for width in [480, 160] {
      stage.render(0, width);
    }
    let first = kept(&stage);
    assert_eq!(first.len(), 2);

    state.content.lines = vec!["two".to_string()];
    state.rev += 1;
    stage.set_state(&state);
    for width in [480, 160] {
      stage.render(10, width);
    }
    let fading = kept(&stage);
    assert_eq!(fading.len(), 4, "the old and the new slide for each window");
    assert!(first.iter().all(|layer| fading.contains(layer)));
    for width in [480, 160] {
      stage.render(100, width);
    }
    let mut same = kept(&stage);
    same.sort_unstable();
    let mut fading = fading;
    fading.sort_unstable();
    assert_eq!(same, fading, "nothing was drawn again");

    // The window is dragged to another size, step by step.
    for width in 481..500 {
      stage.render(2000, width);
      stage.render(2000, 160);
    }
    let after = kept(&stage);
    assert!(after.len() <= MAX_CONTENT_LAYERS, "{after:?}");
    assert!(after.iter().any(|(_, width, _)| *width == 160));
  }
}
