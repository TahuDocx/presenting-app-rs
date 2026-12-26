//! ui::bind::slides -- Slides panel on `ControlState` (React `SlidesPanel.tsx`, `SlidesGrid.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a slide index means a place in the flat deck in arrangement order.

use std::rc::Rc;

use presenting_core::content::DeckItemKind;
use presenting_core::group_colors::{
  FlatDeckSlide, SectionColor, build_flat_deck_slides, resolve_ordered_sections, section_color,
};
use slint::{Color, ComponentHandle, SharedString};

use super::service::row_number;
use super::{Studio, sync_rows};
use crate::generated::{ArrangementChipData, SlideCardData};
use crate::state::control::{ControlState, ViewMode};
use crate::state::output::PresentSlideOptions;
use crate::{ControlWindow, SlideGroupData, SlideRowData, SlidesBridge, Tokens};

/// React's footer hint, shown while the status line says "Ready".
const FOOTER_HINT: &str = "Right-click any slide for actions · Space / → Next";

/// Connect the panel's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<SlidesBridge>();
  let present = |release_clear: bool| {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move |index: i32| {
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys();
      }
      let Ok(index) = usize::try_from(index) else {
        return;
      };
      let options = PresentSlideOptions {
        release_clear,
        ..PresentSlideOptions::default()
      };
      st.dispatch(move |state, be| state.present_slide_at(be, index, &options));
    }
  };
  window.on_slide_selected(present(false));
  bridge.on_slide_double_clicked(present(true));
  let st = Rc::clone(studio);
  bridge.on_chip_clicked(move |occurrence| {
    st.dispatch(move |state, be| {
      let start = usize::try_from(occurrence)
        .ok()
        .and_then(|at| occurrence_ranges(state).get(at).map(|range| range.0));
      if let Some(start) = start {
        state.present_slide_at(be, start, &PresentSlideOptions::default());
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_view_selected(move |tab| {
    let mode = if tab == 1 {
      ViewMode::List
    } else {
      ViewMode::Grid
    };
    st.dispatch(move |state, _| state.set_view_mode(mode));
  });
  let st = Rc::clone(studio);
  bridge.on_quick_slide_clicked(move || st.dispatch(|state, _| state.open_quick_slide_modal()));
  let st = Rc::clone(studio);
  bridge.on_quick_edit_clicked(move || {
    st.dispatch(|state, be| {
      if let Some(slug) = state.active_song.as_ref().map(|song| song.slug.clone()) {
        state.open_quick_edit_modal(be, &slug);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_edit_slide_clicked(move || {
    st.dispatch(|state, be| {
      let Some(slug) = state.active_presentation.as_ref().map(|p| p.slug.clone()) else {
        return;
      };
      let flat = build_flat_deck_slides(state.active_deck.as_ref());
      let chosen = state.selected_slide_index.and_then(|at| flat.get(at));
      let id = chosen
        .or_else(|| flat.first())
        .map(|at| at.slide.id.clone());
      state.open_slide_editor(be, Some(&slug), id.as_deref());
    });
  });
}

/// Copy the state to the panel's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<SlidesBridge>();
  let deck = state.active_deck.as_ref();
  let flat = build_flat_deck_slides(deck);
  let active = state.active_slide_index;
  window.set_active_deck_title(deck.map_or("No item selected", |d| &d.title).into());
  window.set_active_slide_index(row_number(active));
  window.set_slides_view_mode(i32::from(state.view_mode == ViewMode::List));
  bridge.set_has_song(state.active_song.is_some());
  let is_presentation = deck.is_some_and(|d| d.kind == DeckItemKind::Presentation);
  bridge.set_can_edit_slide(state.active_presentation.is_some() && is_presentation);
  let status = state.status_message.as_str();
  let hint = if status == "Ready" {
    FOOTER_HINT
  } else {
    status
  };
  bridge.set_footer_hint(hint.into());

  let cards = flat.iter().map(|at| card(state, at));
  if let Some(model) = sync_rows(&window.get_slides(), cards.collect()) {
    window.set_slides(model);
  }
  let rows = flat.iter().map(|at| {
    let lines = at.slide.lines.len();
    let summary = if lines == 0 {
      "(Empty slide)".to_string()
    } else {
      at.slide.lines.join(" · ")
    };
    SlideRowData {
      summary: summary.into(),
      lines_label: counted(lines, "line").into(),
    }
  });
  if let Some(model) = sync_rows(&bridge.get_rows(), rows.collect()) {
    bridge.set_rows(model);
  }
  let tints = flat
    .iter()
    .map(|at| section_tint(window, state, &at.section_type));
  if let Some(model) = sync_rows(&bridge.get_slide_colors(), tints.collect()) {
    bridge.set_slide_colors(model);
  }

  // Arrangement chips: one per occurrence of a section in the arrangement.
  let sections = deck.map(resolve_ordered_sections).unwrap_or_default();
  let ranges = occurrence_ranges(state);
  let chips = sections
    .iter()
    .zip(&ranges)
    .map(|(section, &(start, len))| ArrangementChipData {
      section_id: section.id.as_str().into(),
      label: section.label.as_str().into(),
      section_type: section.section_type.as_str().into(),
      slide_index: row_number(Some(start)),
      is_active: active.is_some_and(|at| (start..start + len).contains(&at)),
    });
  if let Some(model) = sync_rows(&window.get_arrangement_chips(), chips.collect()) {
    window.set_arrangement_chips(model);
  }
  let tints = sections
    .iter()
    .map(|section| section_tint(window, state, &section.section_type));
  if let Some(model) = sync_rows(&bridge.get_chip_colors(), tints.collect()) {
    bridge.set_chip_colors(model);
  }

  // List mode groups: React merges neighbouring slides of the same section.
  let groups: Vec<&[FlatDeckSlide]> = flat.chunk_by(|a, b| a.section_id == b.section_id).collect();
  let rows = groups.iter().map(|group| SlideGroupData {
    label: group[0].section_label.as_str().into(),
    section_type: group[0].section_type.as_str().into(),
    first: row_number(Some(group[0].flat_index)),
    count: row_number(Some(group.len())),
    count_label: counted(group.len(), "slide").into(),
  });
  if let Some(model) = sync_rows(&bridge.get_groups(), rows.collect()) {
    bridge.set_groups(model);
  }
  let tints = groups
    .iter()
    .map(|group| section_tint(window, state, &group[0].section_type));
  if let Some(model) = sync_rows(&bridge.get_group_colors(), tints.collect()) {
    bridge.set_group_colors(model);
  }
}

/// `(first flat index, slide count)` of every section occurrence of the deck.
fn occurrence_ranges(state: &ControlState) -> Vec<(usize, usize)> {
  let deck = state.active_deck.as_ref();
  let sections = deck.map(resolve_ordered_sections).unwrap_or_default();
  let mut start = 0;
  let ranges = sections.iter().map(|section| {
    let range = (start, section.slides.len());
    start += range.1;
    range
  });
  ranges.collect()
}

fn card(state: &ControlState, at: &FlatDeckSlide) -> SlideCardData {
  let lines = &at.slide.lines;
  SlideCardData {
    id: at.slide.id.as_str().into(),
    flat_index: row_number(Some(at.flat_index)),
    number_label: SharedString::from(format!("{:02}", at.flat_index + 1)),
    section_id: at.section_id.as_str().into(),
    section_label: at.section_label.as_str().into(),
    section_type: at.section_type.as_str().into(),
    show_section_label: at.is_section_start,
    line_1: lines.first().map_or("", String::as_str).into(),
    line_2: lines.get(1..).unwrap_or_default().join("\n").into(),
    is_live: state.active_slide_index == Some(at.flat_index),
    is_selected: state.selected_slide_index == Some(at.flat_index),
    // The card has no picture yet: a slide with a background shows the placeholder gradient.
    has_bg: at.slide.background.is_some(),
    bg_color_a: Color::from_rgb_u8(20, 31, 56),
    bg_color_b: Color::from_rgb_u8(8, 12, 24),
  }
}

/// `1 line`, `2 lines`.
fn counted(count: usize, noun: &str) -> String {
  format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

/// Colour of a section type: the user's `#rrggbb`, else the colour of its token.
pub(super) fn section_tint(window: &ControlWindow, state: &ControlState, type_id: &str) -> Color {
  let name = match section_color(type_id, &state.section_types) {
    SectionColor::Custom(css) => match hex_color(&css) {
      Some(color) => return color,
      None => type_id.to_string(),
    },
    SectionColor::Token(token) => token.trim_start_matches("--section-").to_string(),
  };
  window.global::<Tokens>().invoke_section_color(name.into())
}

fn hex_color(css: &str) -> Option<Color> {
  let hex = css.strip_prefix('#').filter(|hex| hex.len() == 6)?;
  let value = u32::from_str_radix(hex, 16).ok()?;
  let [_, red, green, blue] = value.to_be_bytes();
  Some(Color::from_rgb_u8(red, green, blue))
}
