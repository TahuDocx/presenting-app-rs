//! ui::bind::slide_pictures -- Pictures of the slide cards and of the Slide editor's filmstrip (React
//! `buildThumbnailOutputState`, `buildThumbnailOutput`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a card is drawn when its list shows it, and again only when its slide, the template,
//! the title-safe share, the card width or a media file it waited for changed.

use std::collections::HashMap;
use std::rc::Rc;

use presenting_core::content::DeckItem;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::stage_host::StageRenderHost;
use presenting_core::types::{
  BackgroundPriority, BackgroundSource, OutputState, SlideContent, Template,
  create_initial_output_state, extract_slide_background,
};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use slint::{ComponentHandle, Image};

use super::Studio;
use super::preview::to_image;
use crate::state::control::ControlState;
use crate::{ControlWindow, EditBridge, SlidesBridge};

/// Drawn cards to keep; the list itself holds the ones on screen.
const KEEP: usize = 300;

/// The slides of one list and the cards drawn so far.
#[derive(Default)]
pub(super) struct SlidePictures {
  deck: Option<DeckItem>,
  template: Option<Template>,
  safe_area_pct: f64,
  slides: Vec<SlideContent>,
  width: u32,
  /// Picture by slide index, and whether it is complete.
  drawn: HashMap<usize, (Image, bool)>,
}

impl SlidePictures {
  /// The slides grid: take over deck and template of `state`; true when a card may look different now.
  pub(super) fn sync(&mut self, state: &ControlState) -> bool {
    let template = state.deck_template();
    if self.template.as_ref() == Some(template) && self.deck == state.active_deck {
      return false;
    }
    let flat = build_flat_deck_slides(state.active_deck.as_ref());
    let slides: Vec<_> = flat.into_iter().map(|at| at.content).collect();
    self.deck.clone_from(&state.active_deck);
    self.show(slides, template, 0.0);
    true
  }

  /// The filmstrip: take over the slides of the open presentation, the open one with its draft; true when
  /// a card may look different now.
  pub(super) fn sync_editor(&mut self, state: &ControlState) -> bool {
    let is_editing =
      state.mode == StudioMode::Edit && state.edit_mode_target == EditModeTarget::Slide;
    let Some(open) = state.slide_editor_slide().filter(|_| is_editing) else {
      return false;
    };
    let draft = &state.slide_draft.snapshot;
    let flat = build_flat_deck_slides(state.active_deck.as_ref());
    let slides = flat.into_iter().map(|at| {
      let (lines, elements) = if at.flat_index == open.flat_index {
        let elements = draft.has_override.then(|| draft.elements.clone());
        (draft.lines.clone(), elements)
      } else {
        (at.slide.lines, at.slide.elements)
      };
      SlideContent {
        id: at.slide.id,
        lines,
        elements,
        background: at.slide.background,
        ..SlideContent::default()
      }
    });
    let slides = slides.collect();
    self.show(
      slides,
      &state.slide_deck_template(),
      state.settings.machine.safe_area_pct,
    )
  }

  /// Show `slides` from now on and forget the cards that differ; true when anything is new.
  fn show(&mut self, slides: Vec<SlideContent>, template: &Template, safe_area_pct: f64) -> bool {
    let is_same_look =
      self.template.as_ref() == Some(template) && self.safe_area_pct == safe_area_pct;
    if is_same_look && self.slides == slides {
      return false;
    }
    let old = std::mem::replace(&mut self.slides, slides);
    self
      .drawn
      .retain(|index, _| is_same_look && old.get(*index) == self.slides.get(*index));
    self.template = Some(template.clone());
    self.safe_area_pct = safe_area_pct;
    true
  }

  /// Forget the cards that waited for a media file; true when there were any.
  pub(super) fn drop_incomplete(&mut self) -> bool {
    let before = self.drawn.len();
    self.drawn.retain(|_, (_, is_complete)| *is_complete);
    self.drawn.len() < before
  }

  /// Forget every card.
  pub(super) fn clear(&mut self) {
    self.drawn.clear();
  }

  /// The card of slide `index`, `width` pixels wide; an empty picture when there is no such slide.
  pub(super) fn get(&mut self, host: &mut dyn StageRenderHost, index: usize, width: u32) -> Image {
    let (Some(content), Some(template)) = (self.slides.get(index), &self.template) else {
      return Image::default();
    };
    if width != self.width || self.drawn.len() >= KEEP {
      self.drawn.clear();
      self.width = width;
    }
    if let Some((image, _)) = self.drawn.get(&index) {
      return image.clone();
    }
    let card = host.render_thumbnail(&card_state(content, template, self.safe_area_pct), width);
    let image = to_image(&card.frame);
    self.drawn.insert(index, (image.clone(), card.is_complete));
    image
  }
}

/// The slide alone on the stage, with its own background.
fn card_state(content: &SlideContent, template: &Template, safe_area_pct: f64) -> OutputState {
  let background = extract_slide_background(content, template);
  OutputState {
    background_source: background.as_ref().map(|_| BackgroundSource::Slide),
    background,
    content: content.clone(),
    template: template.clone(),
    ..create_initial_output_state(BackgroundPriority::Slide, None, None, None, safe_area_pct)
  }
}

/// Answer the grid and the filmstrip when they want to show a card.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  let bridge = window.global::<SlidesBridge>();
  // The third argument only makes Slint ask again when it changes.
  bridge.on_card_picture(move |index, width, _revision| {
    let (Some(window), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else {
      return Image::default();
    };
    let width = (width * window.window().scale_factor()).round() as u32;
    st.card_picture(index, width)
  });

  let st = Rc::clone(studio);
  let weak = window.as_weak();
  let bridge = window.global::<EditBridge>();
  bridge.on_thumb_picture(move |index, width, _revision| {
    let (Some(window), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else {
      return Image::default();
    };
    let width = (width * window.window().scale_factor()).round() as u32;
    st.thumb_picture(index, width)
  });
}

/// Make the cards on screen ask for their picture again.
pub(super) fn show_again(window: &ControlWindow) {
  let bridge = window.global::<SlidesBridge>();
  bridge.set_card_revision(bridge.get_card_revision().wrapping_add(1));
}

/// Make the filmstrip ask for its pictures again.
pub(super) fn show_strip_again(window: &ControlWindow) {
  let bridge = window.global::<EditBridge>();
  bridge.set_thumb_revision(bridge.get_thumb_revision().wrapping_add(1));
}
