//! ui::bind::media_pictures -- Pictures of the media cards and of the preview pane (React `MediaTab.tsx`
//! thumbnails).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a picture is drawn when a card on screen asks for it, and again only when its file was
//! still being read or its width changed.

use std::collections::HashMap;
use std::rc::Rc;

use presenting_core::stage_host::StageRenderHost;
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundPriority, BackgroundSpec, create_initial_output_state,
};
use slint::{ComponentHandle, Image};

use super::Studio;
use super::preview::to_image;
use crate::{ControlWindow, MediaBridge};

/// Drawn pictures to keep; the grid itself holds the ones on screen.
const KEEP: usize = 300;

/// Address, whole picture (pane) or cut to 16:9 (card), and width in pixels.
type Key = (String, bool, u32);

/// The pictures drawn so far, and whether each is complete.
#[derive(Default)]
pub(super) struct MediaPictures(HashMap<Key, (Image, bool)>);

impl MediaPictures {
  /// The picture of the file `src`: `whole`, or cut to 16:9.
  fn get(
    &mut self,
    host: &mut dyn StageRenderHost,
    src: &str,
    kind: BackgroundKind,
    whole: bool,
    width: u32,
  ) -> Image {
    let key = (src.to_string(), whole, width);
    if let Some((image, _)) = self.0.get(&key) {
      return image.clone();
    }
    let background = BackgroundSpec {
      kind,
      src: src.to_string(),
      fit: Some(if whole {
        BackgroundFit::Contain
      } else {
        BackgroundFit::Cover
      }),
      muted: None,
      loop_playback: None,
    };
    let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
    state.background = Some(background);
    let card = host.render_thumbnail(&state, width);
    let image = to_image(&card.frame);
    if self.0.len() >= KEEP {
      self.0.clear();
    }
    self.0.insert(key, (image.clone(), card.is_complete));
    image
  }

  /// Forget the pictures that waited for their file; true when there were any.
  pub(super) fn drop_incomplete(&mut self) -> bool {
    let before = self.0.len();
    self.0.retain(|_, (_, is_complete)| *is_complete);
    self.0.len() < before
  }

  /// Forget every picture.
  pub(super) fn clear(&mut self) {
    self.0.clear();
  }
}

impl Studio {
  fn media_picture(&self, src: &str, kind: &str, whole: bool, width: u32) -> Image {
    let kind = match kind {
      "video" => BackgroundKind::Video,
      _ => BackgroundKind::Image,
    };
    let (Ok(mut stage), Ok(mut pictures)) = (
      self.stage.try_borrow_mut(),
      self.media_pictures.try_borrow_mut(),
    ) else {
      return Image::default();
    };
    stage.as_mut().map_or_else(Image::default, |stage| {
      pictures.get(stage.host(), src, kind, whole, width)
    })
  }
}

/// Answer the tab when it wants to show a picture.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<MediaBridge>();
  let ask = |whole: bool| {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move |src: slint::SharedString, kind: slint::SharedString, width: f32, _revision: i32| {
      let Some(window) = weak.upgrade() else {
        return Image::default();
      };
      let width = (width * window.window().scale_factor()).round() as u32;
      st.media_picture(&src, &kind, whole, width)
    }
  };
  bridge.on_card_picture(ask(false));
  bridge.on_pane_picture(ask(true));
}

/// Make the cards on screen and the pane ask for their picture again.
pub(super) fn show_again(window: &ControlWindow) {
  let bridge = window.global::<MediaBridge>();
  bridge.set_picture_revision(bridge.get_picture_revision().wrapping_add(1));
}
