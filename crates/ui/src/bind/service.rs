//! ui::bind::service -- Service Plan panel on `ControlState` (React `ServicePanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a row index means a row of the active playlist; a stale index does nothing.

use std::rc::Rc;
use std::time::Duration;

use presenting_core::media::MediaKind;
use presenting_core::ports::Backend;
use presenting_core::service::{ServiceItem, ServiceItemKind, ServicePlaylistSummary};
use presenting_core::service_plan::MoveDirection;
use slint::{ComponentHandle, SharedString};

use super::{Studio, collections, service_dialogs, sync_rows};
use crate::generated::ServiceItemData;
use crate::state::control::{ControlState, DangerAction, DangerConfirmRequest};
use crate::{ControlWindow, ServiceBridge};

/// By then the second click of a double click is over: Slint allows 500 ms between two presses.
pub(super) const SECOND_CLICK: Duration = Duration::from_millis(600);

/// Connect the panel's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<ServiceBridge>();
  let st = Rc::clone(studio);
  bridge.on_playlist_selected(move |index| {
    st.dispatch(move |state, be| {
      let id = valid_playlists(state)
        .nth(usize::try_from(index).unwrap_or(usize::MAX))
        .map(|playlist| playlist.id.clone());
      if let Some(id) = id {
        state.open_playlist(be, &id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_delete_playlist_clicked(move || st.dispatch(ask_delete_playlist));
  let st = Rc::clone(studio);
  bridge.on_new_playlist_clicked(move || {
    collections::ask(collections::Target::NewPlan);
    st.dispatch(|_, _| {});
  });
  let st = Rc::clone(studio);
  bridge.on_rename_playlist_clicked(move || {
    st.dispatch(|state, _| {
      if let Some(playlist) = &state.active_playlist {
        collections::ask(collections::Target::RenamePlan(playlist.name.clone()));
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_add_note_clicked(move || {
    service_dialogs::ask(service_dialogs::Note::New);
    st.dispatch(|_, _| {});
  });
  let st = Rc::clone(studio);
  bridge.on_item_moved(move |row, direction| {
    st.dispatch(move |state, be| {
      let direction = if direction < 0 {
        MoveDirection::Up
      } else {
        MoveDirection::Down
      };
      if let Some(id) = item_at(state, row).map(|item| item.id.clone()) {
        state.move_service_item(be, &id, direction);
      }
    });
  });
  let select = |present: bool| {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move |index: i32| {
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys();
      }
      st.dispatch(move |state, be| {
        if let Some(id) = item_at(state, index).map(|item| item.id.clone()) {
          state.select_service_item(be, &id, present);
        }
      });
      st.open_bin_later();
    }
  };
  bridge.on_item_clicked(select(false));
  bridge.on_item_double_clicked(select(true));
}

/// Copy the state to the panel's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<ServiceBridge>();
  let names = valid_playlists(state).map(|playlist| SharedString::from(&playlist.name));
  if let Some(model) = sync_rows(&bridge.get_playlists(), names.collect()) {
    bridge.set_playlists(model);
  }
  let active = state.active_playlist.as_ref();
  let selected = active.and_then(|open| valid_playlists(state).position(|p| p.id == open.id));
  bridge.set_selected_playlist_index(row_number(selected));
  bridge.set_has_playlist(active.is_some());
  bridge.set_save_status(state.playlist_save_status.as_str().into());

  let (title, text, action) = match active {
    None => (
      "No service plan selected".to_string(),
      "Create a service playlist or add items from Songs, Bible, or Media.",
      "+ New Service Plan",
    ),
    Some(playlist) if playlist.items.is_empty() => (
      format!("{} is empty", playlist.name),
      "Right-click any Song, Bible verse, or Media card to Add to Service.",
      "",
    ),
    Some(_) => (String::new(), "", ""),
  };
  bridge.set_empty_title(title.into());
  bridge.set_empty_text(text.into());
  bridge.set_empty_action(action.into());

  let items = active.map_or(&[][..], |playlist| &playlist.items);
  let live = items
    .iter()
    .position(|item| state.active_service_item_id.as_ref() == Some(&item.id));
  bridge.set_active_item_index(row_number(live));
  let rows = items.iter().map(|item| ServiceItemData {
    id: item.id.as_str().into(),
    kind: kind_name(item.kind).into(),
    kind_badge: kind_badge(item).into(),
    title: item.title.as_str().into(),
    subtitle: item.subtitle.as_deref().unwrap_or_default().into(),
    note: one_line(item.note.as_deref().unwrap_or_default()).into(),
    ..ServiceItemData::default()
  });
  if let Some(model) = sync_rows(&window.get_service_items(), rows.collect()) {
    window.set_service_items(model);
  }
}

/// `text` as HTML shows it on one line: line breaks and repeated spaces become one space.
fn one_line(text: &str) -> String {
  text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Row number for Slint; -1 is "none".
pub(super) fn row_number(position: Option<usize>) -> i32 {
  position
    .and_then(|index| i32::try_from(index).ok())
    .unwrap_or(-1)
}

/// The service item shown in row `index`.
pub(super) fn item_at(state: &ControlState, index: i32) -> Option<&ServiceItem> {
  let index = usize::try_from(index).ok()?;
  state.active_playlist.as_ref()?.items.get(index)
}

fn valid_playlists(state: &ControlState) -> impl Iterator<Item = &ServicePlaylistSummary> {
  state.playlists.iter().filter(|p| p.corrupt != Some(true))
}

fn kind_name(kind: ServiceItemKind) -> &'static str {
  match kind {
    ServiceItemKind::Song => "song",
    ServiceItemKind::Presentation => "presentation",
    ServiceItemKind::Verse => "verse",
    ServiceItemKind::Media => "media",
    ServiceItemKind::Audio => "audio",
    ServiceItemKind::Countdown => "countdown",
    ServiceItemKind::Note => "note",
  }
}

fn kind_badge(item: &ServiceItem) -> &'static str {
  match item.kind {
    ServiceItemKind::Song => "SONG",
    ServiceItemKind::Presentation => "DECK",
    ServiceItemKind::Verse => "BIBLE",
    ServiceItemKind::Media if item.media_kind == Some(MediaKind::Image) => "IMG",
    ServiceItemKind::Media => "VID",
    ServiceItemKind::Audio => "AUD",
    ServiceItemKind::Countdown => "TIME",
    ServiceItemKind::Note => "NOTE",
  }
}

fn ask_delete_playlist(state: &mut ControlState, be: &dyn Backend) {
  let Some(playlist) = &state.active_playlist else {
    return;
  };
  let request = DangerConfirmRequest {
    title: "Delete Service Plan".to_string(),
    description: format!(
      "Do you really want to permanently delete \"{}\"?",
      playlist.name
    ),
    detail: Some(
      "This permanently deletes the playlist file from playlists/. Songs, presentations, and \
       media in your library are kept."
        .to_string(),
    ),
    confirm_label: "Delete Service Plan".to_string(),
    cancel_label: None,
    always_prompt: false,
    action: DangerAction::DeletePlaylist {
      id: playlist.id.clone(),
    },
  };
  state.request_danger_confirm_and_run(be, request);
}
