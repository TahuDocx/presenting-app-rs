//! ui::bind::inspector -- Inspector panel on `ControlState` (React `InspectorPanel.tsx`, `ArrangementEditor.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the arrangement shown is the one the next button acts on; a read-only library changes nothing.

use std::rc::Rc;

use presenting_core::content::Section;
use presenting_core::ports::Backend;
use presenting_core::service_plan::reorder_list;
use presenting_core::settings::{EndOfDeckAction, SongEmptySlideMode};
use presenting_core::timers::format_timer_clock;
use presenting_core::types::{TickerMode, TimerKind};
use presenting_core::workspace::InspectorTabId;
use serde_json::json;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::service::row_number;
use super::slides::section_tint;
use super::{Studio, sync_rows};
use crate::generated::{ArrangementChipData, SectionGroupRowData};
use crate::state::control::ControlState;
use crate::state::output::ClearLayerTarget;
use crate::{ControlWindow, InspectorBridge};

/// Connect the panel's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<InspectorBridge>();
  let st = Rc::clone(studio);
  bridge.on_tab_selected(move |tab| {
    let tab = match tab {
      1 => InspectorTabId::Arrangement,
      2 => InspectorTabId::Metadata,
      3 => InspectorTabId::Overlays,
      _ => InspectorTabId::Groups,
    };
    st.dispatch(move |state, _| state.set_inspector_tab(tab));
  });
  let st = Rc::clone(studio);
  bridge.on_type_selected(move |row, option| {
    st.dispatch(move |state, be| {
      let picked = usize::try_from(option)
        .ok()
        .and_then(|at| state.section_types.get(at))
        .map(|kind| kind.id.clone());
      let section = usize::try_from(row)
        .ok()
        .and_then(|at| groups(state).nth(at))
        .map(|section| section.id.clone());
      if let (Some(section), Some(picked)) = (section, picked) {
        state.set_section_type(be, &section, &picked);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_move_section(move |from, to| {
    st.dispatch(move |state, be| {
      let order = current_order(state);
      let (Ok(from), Ok(to)) = (isize::try_from(from), isize::try_from(to)) else {
        return;
      };
      if usize::try_from(to).is_ok_and(|to| to < order.len()) {
        commit(state, be, reorder_list(&order, from, to));
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_remove_section(move |row| {
    st.dispatch(move |state, be| {
      let mut order = current_order(state);
      let at = usize::try_from(row).ok().filter(|&at| at < order.len());
      if let Some(at) = at.filter(|_| order.len() > 1) {
        order.remove(at);
        commit(state, be, order);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_add_section(move |label| {
    st.dispatch(move |state, be| {
      let mut order = current_order(state);
      order.push(label.to_string());
      commit(state, be, order);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_reset_arrangement(move || {
    st.dispatch(|state, be| {
      let slug = state.active_song.as_ref().map(|song| song.slug.clone());
      if let Some(slug) = slug.filter(|_| !state.library_lock.read_only) {
        state.set_song_arrangement(be, &slug, None);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_edit_properties(move || {
    st.dispatch(|state, be| {
      let slug = state.active_song.as_ref().map(|song| song.slug.clone());
      if let Some(slug) = slug {
        state.open_song_properties_modal(be, &slug);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_end_of_deck_selected(move |option| {
    let action = match option {
      1 => EndOfDeckAction::Clear,
      2 => EndOfDeckAction::Advance,
      _ => EndOfDeckAction::Stop,
    };
    st.dispatch(move |state, be| {
      let patch = json!({ "endOfDeckAction": action });
      if let Err(err) = state.settings.update_library_settings(be, &patch) {
        let message = Some("Failed to save end of deck setting");
        state
          .toasts
          .report_app_error(be, &err, message, state.now_ms);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_empty_slide_selected(move |option| {
    let mode = match option {
      1 => SongEmptySlideMode::Start,
      2 => SongEmptySlideMode::End,
      3 => SongEmptySlideMode::Both,
      _ => SongEmptySlideMode::None,
    };
    st.dispatch(move |state, be| state.set_default_song_empty_slide(be, mode));
  });
  let st = Rc::clone(studio);
  bridge.on_clear_layer(move |layer| {
    let target = match layer.as_str() {
      "content" => ClearLayerTarget::Content,
      "bg" => ClearLayerTarget::Bg,
      "message" => ClearLayerTarget::Message,
      "overlay" => ClearLayerTarget::Overlay,
      _ => return,
    };
    st.dispatch(move |state, be| state.output.clear_layer(be, target));
  });
}

/// Sections the Groups tab lists: React hides the blank slides' sections.
fn groups(state: &ControlState) -> impl Iterator<Item = &Section> {
  let deck = state.active_deck.iter();
  deck
    .flat_map(|deck| &deck.sections)
    .filter(|section| !section.id.starts_with("sec-blank-"))
}

/// The arrangement of the open song, or its sections in file order.
pub(super) fn current_order(state: &ControlState) -> Vec<String> {
  let Some(song) = &state.active_song else {
    return Vec::new();
  };
  match song.arrangement.as_deref() {
    Some(custom) if !custom.is_empty() => custom.to_vec(),
    _ => song.sections.iter().map(|s| s.label.clone()).collect(),
  }
}

/// React `commitOrder`: an empty order clears the arrangement; nothing happens read-only.
fn commit(state: &mut ControlState, be: &dyn Backend, order: Vec<String>) {
  let slug = state.active_song.as_ref().map(|song| song.slug.clone());
  let Some(slug) = slug.filter(|_| !state.library_lock.read_only) else {
    return;
  };
  let next = (!order.is_empty()).then_some(order.as_slice());
  state.set_song_arrangement(be, &slug, next);
}

/// Copy the state to the panel's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<InspectorBridge>();
  let tab = match state.inspector_tab {
    InspectorTabId::Groups => 0,
    InspectorTabId::Arrangement => 1,
    InspectorTabId::Metadata => 2,
    InspectorTabId::Overlays => 3,
  };
  bridge.set_active_tab(tab);

  let types = state.section_types.iter().map(|kind| kind.label.as_str());
  let options = types.map(SharedString::from).collect();
  if let Some(model) = sync_rows(&bridge.get_type_options(), options) {
    bridge.set_type_options(model);
  }
  let rows = groups(state).map(|section| SectionGroupRowData {
    section_id: section.id.as_str().into(),
    label: section.label.as_str().into(),
    section_type: section.section_type.as_str().into(),
    type_index: row_number(
      (state.section_types.iter()).position(|kind| kind.id == section.section_type),
    ),
  });
  if let Some(model) = sync_rows(&window.get_section_rows(), rows.collect()) {
    window.set_section_rows(model);
  }
  let tints = groups(state).map(|section| section_tint(window, state, &section.section_type));
  if let Some(model) = sync_rows(&bridge.get_group_colors(), tints.collect()) {
    bridge.set_group_colors(model);
  }

  refresh_arrangement(window, state);
  refresh_metadata(window, state);
  refresh_overlays(window, state);
}

fn refresh_arrangement(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<InspectorBridge>();
  let song = state.active_song.as_ref();
  bridge.set_has_song(song.is_some());
  bridge.set_read_only(state.library_lock.read_only);
  let custom = song.is_some_and(|s| s.arrangement.as_ref().is_some_and(|a| !a.is_empty()));
  bridge.set_custom_arrangement(custom);
  // React finds the type of a label case-insensitively among the song sections.
  let type_of = |label: &str| {
    let found = song.and_then(|s| {
      (s.sections.iter()).find(|section| section.label.to_lowercase() == label.to_lowercase())
    });
    found.map_or("other", |section| section.section_type.as_str())
  };
  let order = current_order(state);
  let chips = order.iter().map(|label| ArrangementChipData {
    label: label.as_str().into(),
    section_type: type_of(label).into(),
    ..ArrangementChipData::default()
  });
  if let Some(model) = sync_rows(&bridge.get_arrangement(), chips.collect()) {
    bridge.set_arrangement(model);
  }
  let tints = order
    .iter()
    .map(|label| section_tint(window, state, type_of(label)));
  if let Some(model) = sync_rows(&bridge.get_arrangement_colors(), tints.collect()) {
    bridge.set_arrangement_colors(model);
  }
  // The add buttons wrap after 4 labels.
  let labels: Vec<SharedString> = (song.iter())
    .flat_map(|s| &s.sections)
    .map(|section| SharedString::from(section.label.as_str()))
    .collect();
  let lines: Vec<Vec<SharedString>> = labels.chunks(4).map(<[_]>::to_vec).collect();
  // Rebuild only when a label changed, so a refresh does not redraw the buttons.
  let current = bridge.get_add_lines();
  let shown: Vec<Vec<SharedString>> = current.iter().map(|line| line.iter().collect()).collect();
  if shown != lines {
    let models = lines
      .into_iter()
      .map(|line| ModelRc::new(VecModel::from(line)));
    bridge.set_add_lines(ModelRc::new(VecModel::from(models.collect::<Vec<_>>())));
  }
}

fn refresh_metadata(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<InspectorBridge>();
  let deck = state.active_deck.as_ref();
  let text = |value: Option<&String>| value.map_or("--", String::as_str).to_string();
  bridge.set_meta_author(text(deck.and_then(|d| d.author.as_ref())).into());
  let key = deck.and_then(|d| d.key.as_ref()).filter(|k| !k.is_empty());
  bridge.set_meta_key(key.map_or("--".to_string(), |k| format!("Key: {k}")).into());
  bridge.set_meta_ccli(text(deck.and_then(|d| d.ccli.as_ref())).into());
  bridge.set_meta_copyright(text(deck.and_then(|d| d.copyright.as_ref())).into());
  let tags = state.active_song.iter().flat_map(|song| &song.tags);
  let tags = tags.map(|tag| SharedString::from(tag.as_str()));
  if let Some(model) = sync_rows(&bridge.get_meta_tags(), tags.collect()) {
    bridge.set_meta_tags(model);
  }
  let library = &state.settings.library;
  bridge.set_end_of_deck_index(match library.end_of_deck_action {
    EndOfDeckAction::Stop => 0,
    EndOfDeckAction::Clear => 1,
    EndOfDeckAction::Advance => 2,
  });
  bridge.set_empty_slide_index(match library.default_song_empty_slide {
    SongEmptySlideMode::None => 0,
    SongEmptySlideMode::Start => 1,
    SongEmptySlideMode::End => 2,
    SongEmptySlideMode::Both => 3,
  });
}

fn refresh_overlays(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<InspectorBridge>();
  let output = &state.output.output_state;
  let cleared = &output.cleared;
  let has_content = !output.content.lines.is_empty()
    || output
      .content
      .elements
      .as_ref()
      .is_some_and(|list| !list.is_empty());
  let content = match (!cleared.content && has_content, cleared.content) {
    (true, _) => "Live",
    (false, true) => "Cleared",
    (false, false) => "Empty",
  };
  bridge.set_content_badge(content.into());
  let background =
    output.background.is_some() || (!cleared.bg && output.empty_background.is_some());
  let bg = match (background, cleared.bg) {
    (true, _) => "Live",
    (false, true) => "Cleared",
    (false, false) => "None",
  };
  bridge.set_bg_badge(bg.into());
  let scrolling = output
    .message
    .as_ref()
    .is_some_and(|m| m.visible && m.mode == TickerMode::Scroll);
  bridge.set_ticker_live(!cleared.message && scrolling);
  tick(window, state, state.now_ms);
}

/// The Countdown row, which moves with the clock.
pub(super) fn tick(window: &ControlWindow, state: &ControlState, now_ms: i64) {
  let bridge = window.global::<InspectorBridge>();
  let is_live = state.timers.iter().any(|t| state.is_timer_on_output(t));
  bridge.set_countdown_live(is_live);
  bridge.set_countdown_display(countdown_text(state, now_ms).into());
}

/// What the first timer on the output reads now, else the first countdown (D38; React's text stands still).
fn countdown_text(state: &ControlState, now_ms: i64) -> String {
  let timers = &state.timers;
  let is_countdown = |kind| matches!(kind, TimerKind::Countdown | TimerKind::CountdownTo);
  let found = timers.iter().find(|t| state.is_timer_on_output(t));
  let found = found.or_else(|| timers.iter().find(|t| is_countdown(t.kind)));
  found.map_or_else(
    || "00:00".to_string(),
    |timer| format_timer_clock(timer, now_ms, state.utc_offset_minutes, state.clock_style).text,
  )
}
