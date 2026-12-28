//! ui::bind::edit_pictures -- Pictures of the Edit mode canvas and of the template cards (React `preview_output_state`,
//! `buildTemplatePreviewState`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a picture is drawn when it is shown, and again only when what it shows, its width or a media
//! file it waited for changed.

use std::rc::Rc;

use presenting_core::stage_host::StageRenderHost;
use presenting_core::types::{
  BackgroundPriority, BackgroundSource, LayoutElementType, OutputState, SlideContent, Template,
  TransitionKind, TransitionSpec, create_initial_output_state, extract_slide_background,
};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use slint::{ComponentHandle, Image};

use super::Studio;
use super::preview::to_image;
use crate::state::control::ControlState;
use crate::{ControlWindow, EditBridge, TemplatesBridge};

/// React `SAMPLE_SLIDE_LINES`, shown in the Template editor while no slide is on the output.
const CANVAS_LINES: [&str; 2] = [
  "I once was lost, but now am found",
  "Was blind, but now I see",
];
/// React `SAMPLE_PREVIEW_LINES` of the template cards.
const CARD_LINES: [&str; 2] = [
  "Amazing grace how sweet the sound",
  "That saved a wretch like me",
];

/// One picture and what it shows.
#[derive(Default)]
pub(super) struct Drawn {
  shows: Option<OutputState>,
  width: u32,
  /// The picture, and whether it is complete.
  image: Option<(Image, bool)>,
}

impl Drawn {
  /// Show `state` from now on; true when that is something else.
  pub(super) fn show(&mut self, state: Option<OutputState>) -> bool {
    if self.shows == state {
      return false;
    }
    self.shows = state;
    self.image = None;
    true
  }

  /// The picture, `width` pixels wide; empty when it shows nothing.
  pub(super) fn get(&mut self, host: &mut dyn StageRenderHost, width: u32) -> Image {
    let Some(state) = &self.shows else {
      return Image::default();
    };
    if width != self.width {
      self.image = None;
      self.width = width;
    }
    let (image, _) = self.image.get_or_insert_with(|| {
      let drawn = host.render_thumbnail(state, width);
      (to_image(&drawn.frame), drawn.is_complete)
    });
    image.clone()
  }

  /// Forget a picture that waited for a media file; true when there was one.
  pub(super) fn drop_incomplete(&mut self) -> bool {
    self
      .image
      .take_if(|(_, is_complete)| !*is_complete)
      .is_some()
  }
}

/// Which pictures have to be shown again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Changed {
  pub(super) canvas: bool,
  cards: bool,
}

/// The canvas and the template cards.
#[derive(Default)]
pub(super) struct EditPictures {
  canvas: Drawn,
  cards: Vec<Drawn>,
  /// Templates and title-safe share that `cards` show.
  cards_show: (Vec<Template>, f64),
}

impl EditPictures {
  /// Take over what `state` shows.
  pub(super) fn sync(&mut self, state: &ControlState) -> Changed {
    let safe_area_pct = state.settings.machine.safe_area_pct;
    let are_same = self.cards_show.0 == state.templates && self.cards_show.1 == safe_area_pct;
    if !are_same {
      self
        .cards
        .resize_with(state.templates.len(), Drawn::default);
      for (card, template) in self.cards.iter_mut().zip(&state.templates) {
        card.show(Some(card_state(template, safe_area_pct)));
      }
      self.cards_show = (state.templates.clone(), safe_area_pct);
    }
    Changed {
      canvas: self.canvas.show(canvas_state(state)),
      cards: !are_same,
    }
  }

  /// Forget the pictures that waited for a media file.
  pub(super) fn drop_incomplete(&mut self) -> Changed {
    let mut cards = false;
    for card in &mut self.cards {
      cards |= card.drop_incomplete();
    }
    Changed {
      canvas: self.canvas.drop_incomplete(),
      cards,
    }
  }

  /// The time of day changed: a canvas with a timer is drawn again.
  pub(super) fn tick(&mut self) -> Changed {
    let has_timer = self.canvas.shows.as_ref().is_some_and(|state| {
      let own = state.content.elements.as_ref();
      let mut layers = own.unwrap_or(&state.template.elements).iter();
      layers.any(|el| el.element_type == LayoutElementType::Timer)
    });
    Changed {
      canvas: has_timer && self.canvas.image.take().is_some(),
      cards: false,
    }
  }

  /// Forget every picture.
  pub(super) fn clear(&mut self) -> Changed {
    self.canvas.image = None;
    for card in &mut self.cards {
      card.image = None;
    }
    Changed {
      canvas: true,
      cards: true,
    }
  }

  /// The canvas, `width` pixels wide; empty while no editor is open.
  pub(super) fn canvas(&mut self, host: &mut dyn StageRenderHost, width: u32) -> Image {
    self.canvas.get(host, width)
  }

  /// The card of template `index`; an empty picture when there is no such template.
  pub(super) fn card(&mut self, host: &mut dyn StageRenderHost, index: usize, width: u32) -> Image {
    let card = self.cards.get_mut(index);
    card.map_or_else(Image::default, |card| card.get(host, width))
  }
}

fn blank(safe_area_pct: f64) -> OutputState {
  create_initial_output_state(BackgroundPriority::Slide, None, None, None, safe_area_pct)
}

fn lines(of: [&str; 2]) -> Vec<String> {
  of.map(str::to_string).into()
}

fn card_state(template: &Template, safe_area_pct: f64) -> OutputState {
  OutputState {
    template: template.clone(),
    content: SlideContent {
      id: format!("preview-{}", template.id),
      lines: lines(CARD_LINES),
      copyright: Some("Public Domain".to_string()),
      ..SlideContent::default()
    },
    ..blank(safe_area_pct)
  }
}

/// What the open editor shows; `None` outside the Edit mode and without a slide.
fn canvas_state(state: &ControlState) -> Option<OutputState> {
  if state.mode != StudioMode::Edit {
    return None;
  }
  let live = &state.output.output_state;
  let blank = blank(state.settings.machine.safe_area_pct);
  let still = |template: &Template| Template {
    transition: TransitionSpec {
      transition_type: TransitionKind::None,
      duration_ms: 0.0,
    },
    ..template.clone()
  };
  match state.edit_mode_target {
    EditModeTarget::Template => {
      state.template_draft.source.as_ref()?;
      let words = if live.content.lines.is_empty() {
        lines(CANVAS_LINES)
      } else {
        live.content.lines.clone()
      };
      let copyright = live.content.copyright.clone();
      Some(OutputState {
        background: live.background.clone(),
        template: still(&state.template_draft.template),
        content: SlideContent {
          id: "edit-preview".to_string(),
          lines: words,
          copyright: copyright
            .or_else(|| Some("CCLI Song #22025 \u{b7} Public Domain".to_string())),
          reference: live.content.reference.clone(),
          ..SlideContent::default()
        },
        ..blank
      })
    }
    EditModeTarget::Slide => {
      let slide = state.slide_editor_slide()?.slide;
      let template = state.slide_deck_template();
      let draft = &state.slide_draft.snapshot;
      let content = SlideContent {
        id: slide.id,
        lines: draft.lines.clone(),
        elements: Some(draft.elements.clone()),
        background: slide.background,
        ..SlideContent::default()
      };
      let own = extract_slide_background(&content, &template);
      Some(OutputState {
        background_source: match own {
          Some(_) => Some(BackgroundSource::Slide),
          None => live.background_source,
        },
        background: own.or_else(|| live.background.clone()),
        empty_background: live.empty_background.clone(),
        template: still(&template),
        content,
        timers: live.timers.clone(),
        ..blank
      })
    }
  }
}

/// Answer the canvas and the cards when they want to show a picture.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let pixels = |weak: &slint::Weak<ControlWindow>, width: f32| {
    let window = weak.upgrade()?;
    Some((width * window.window().scale_factor()).round() as u32)
  };
  // The last argument of both only makes Slint ask again when it changes.
  let (st, weak) = (Rc::clone(studio), window.as_weak());
  let bridge = window.global::<EditBridge>();
  bridge.on_canvas_picture(move |width, _revision| {
    let picture = pixels(&weak, width).map_or_else(Image::default, |width| {
      st.edit_picture(|pictures, host| pictures.canvas(host, width))
    });
    st.canvas_drawn();
    picture
  });
  let (st, weak) = (Rc::clone(studio), window.as_weak());
  let bridge = window.global::<TemplatesBridge>();
  bridge.on_card_picture(move |index, width, _revision| {
    let (Some(width), Ok(index)) = (pixels(&weak, width), usize::try_from(index)) else {
      return Image::default();
    };
    st.edit_picture(|pictures, host| pictures.card(host, index, width))
  });
}

/// Make the window ask for the changed pictures again.
pub(super) fn show_again(window: &ControlWindow, changed: Changed) {
  if changed.canvas {
    let bridge = window.global::<EditBridge>();
    bridge.set_canvas_revision(bridge.get_canvas_revision().wrapping_add(1));
  }
  if changed.cards {
    let bridge = window.global::<TemplatesBridge>();
    bridge.set_picture_revision(bridge.get_picture_revision().wrapping_add(1));
  }
}
