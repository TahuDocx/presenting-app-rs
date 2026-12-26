//! ui::bind::slide_pictures -- Pictures of the slide cards (React `buildThumbnailOutputState`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a card is drawn when the grid shows it, and again only when its slide, the template,
//! the card width or a media file it waited for changed.

use std::collections::HashMap;
use std::rc::Rc;

use presenting_core::content::DeckItem;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::stage_host::StageRenderHost;
use presenting_core::types::{
  BackgroundPriority, BackgroundSource, OutputState, SlideContent, Template,
  create_initial_output_state, extract_slide_background,
};
use slint::{ComponentHandle, Image};

use super::Studio;
use super::preview::to_image;
use crate::state::control::ControlState;
use crate::{ControlWindow, SlidesBridge};

/// Drawn cards to keep; the grid itself holds the ones on screen.
const KEEP: usize = 300;

/// The slides of the grid and the cards drawn so far.
#[derive(Default)]
pub(super) struct SlidePictures {
  deck: Option<DeckItem>,
  template: Option<Template>,
  slides: Vec<SlideContent>,
  width: u32,
  /// Picture by slide index, and whether it is complete.
  drawn: HashMap<usize, (Image, bool)>,
}

impl SlidePictures {
  /// Take over deck and template of `state`; true when a card may look different now.
  pub(super) fn sync(&mut self, state: &ControlState) -> bool {
    let template = state.deck_template();
    let is_same_template = self.template.as_ref() == Some(template);
    if is_same_template && self.deck == state.active_deck {
      return false;
    }
    let flat = build_flat_deck_slides(state.active_deck.as_ref());
    let slides: Vec<_> = flat.into_iter().map(|at| at.content).collect();
    let old = std::mem::replace(&mut self.slides, slides);
    self
      .drawn
      .retain(|index, _| is_same_template && old.get(*index) == self.slides.get(*index));
    self.deck.clone_from(&state.active_deck);
    self.template = Some(template.clone());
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
    let card = host.render_thumbnail(&card_state(content, template), width);
    let image = to_image(&card.frame);
    self.drawn.insert(index, (image.clone(), card.is_complete));
    image
  }
}

/// The slide alone on the stage, with its own background.
fn card_state(content: &SlideContent, template: &Template) -> OutputState {
  let background = extract_slide_background(content, template);
  OutputState {
    background_source: background.as_ref().map(|_| BackgroundSource::Slide),
    background,
    content: content.clone(),
    template: template.clone(),
    ..create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0)
  }
}

/// Answer the grid when it wants to show a card.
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
}

/// Make the cards on screen ask for their picture again.
pub(super) fn show_again(window: &ControlWindow) {
  let bridge = window.global::<SlidesBridge>();
  bridge.set_card_revision(bridge.get_card_revision().wrapping_add(1));
}
