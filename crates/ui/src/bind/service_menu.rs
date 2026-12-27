//! ui::bind::service_menu -- the row menu of the Service Plan panel (React `ServicePanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: entries are React's, in React's order; a stale row gives no entry and does nothing.
//! One difference: the row whose sound plays offers "Pause Audio" (React says "Present" and pauses).

use presenting_core::media::{MediaItem, MediaKind};
use presenting_core::ports::Backend;
use presenting_core::service::{ServiceItem, ServiceItemKind};
use presenting_core::service_plan::MoveDirection;
use presenting_core::types::{AudioStatus, resolve_media_loop};
use slint::{Image, ModelRc, VecModel};

use super::RowMenu;
use super::service::{item_at, row_number};
use super::service_dialogs::{self, Note};
use crate::generated::{UiContextMenuItem, UiMenuMark, UiSubmenuItem};
use crate::state::control::ControlState;

/// Menu of a service row.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "service",
  items,
  run,
};

/// The bytes of a tabler icon in `resources/icons`, for a menu entry of any panel.
macro_rules! icon {
  ($name:literal) => {
    include_bytes!(concat!(
      "../../../../resources/icons/tabler/",
      $name,
      ".svg"
    ))
  };
}
#[allow(unused_imports)] // the slides and preview menus import it
pub(super) use icon;

/// One context menu entry; empty `icon` bytes give no icon.
pub(super) fn menu_item(id: &str, label: &str, icon: &[u8]) -> UiContextMenuItem {
  UiContextMenuItem {
    id: id.into(),
    label: label.into(),
    icon: Image::load_from_svg_data(icon).unwrap_or_default(),
    ..UiContextMenuItem::default()
  }
}

/// A separator line.
pub(super) fn menu_separator() -> UiContextMenuItem {
  UiContextMenuItem {
    is_separator: true,
    ..UiContextMenuItem::default()
  }
}

/// `item` with a submenu of `rows`; only the last row may have `separator_above`.
pub(super) fn with_submenu(item: UiContextMenuItem, rows: Vec<UiSubmenuItem>) -> UiContextMenuItem {
  let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
  UiContextMenuItem {
    has_submenu: true,
    submenu_labels: labels.join("\n").into(),
    submenu: ModelRc::new(VecModel::from(rows)),
    ..item
  }
}

/// One submenu row without a mark.
pub(super) fn submenu_item(id: String, label: &str) -> UiSubmenuItem {
  UiSubmenuItem {
    id: id.into(),
    label: label.into(),
    ..UiSubmenuItem::default()
  }
}

/// One of several choices; the current one has the dot (React `radio-group`).
pub(super) fn submenu_radio(id: String, label: &str, chosen: bool) -> UiSubmenuItem {
  UiSubmenuItem {
    mark: if chosen {
      UiMenuMark::Dot
    } else {
      UiMenuMark::Off
    },
    ..submenu_item(id, label)
  }
}

/// One row that can be ticked (React `checkbox`).
pub(super) fn submenu_check(id: String, label: &str, checked: bool) -> UiSubmenuItem {
  UiSubmenuItem {
    mark: if checked {
      UiMenuMark::Check
    } else {
      UiMenuMark::Off
    },
    ..submenu_item(id, label)
  }
}

/// The library audio behind a row; only audio offers the saved loop.
fn audio_of<'a>(state: &'a ControlState, item: &ServiceItem) -> Option<&'a MediaItem> {
  if !matches!(item.kind, ServiceItemKind::Media | ServiceItemKind::Audio) {
    return None;
  }
  let matched = state.media_items.iter().find(|media| {
    item.media_id.as_ref() == Some(&media.record.id)
      || item.media_src.as_ref() == Some(&media.media_url)
  })?;
  (matched.record.kind == MediaKind::Audio).then_some(matched)
}

/// Whether the sound of `item` is the live audio, playing now.
fn is_playing(state: &ControlState, item: &ServiceItem) -> bool {
  let audio = &state.output.output_state.audio;
  let src = match audio_of(state, item) {
    Some(media) => Some(&media.media_url),
    None => item.media_src.as_ref(),
  };
  audio.status == AudioStatus::Playing && src.is_some() && audio.src.as_ref() == src
}

fn is_looping(media: &MediaItem) -> bool {
  resolve_media_loop(media.record.kind, media.record.loop_playback)
}

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(item) = item_at(state, index) else {
    return Vec::new();
  };
  let count = state.active_playlist.as_ref().map(|list| list.items.len());
  let mut entries = vec![if is_playing(state, item) {
    menu_item("svc-pause", "Pause Audio", icon!("player-pause"))
  } else {
    UiContextMenuItem {
      disabled: item.kind == ServiceItemKind::Note,
      ..menu_item("svc-present", "Present", icon!("player-play"))
    }
  }];
  if let Some(media) = audio_of(state, item) {
    // React shows a check box: here the icon is the check.
    let mark: &[u8] = if is_looping(media) {
      icon!("check")
    } else {
      b""
    };
    entries.push(menu_item("svc-loop", "Loop Playback", mark));
  }
  entries.extend([
    menu_item("svc-note", "Edit Note…", icon!("edit")),
    UiContextMenuItem {
      disabled: index == 0,
      ..menu_item("svc-up", "Move Up", icon!("arrow-up"))
    },
    UiContextMenuItem {
      disabled: index >= row_number(count) - 1,
      ..menu_item("svc-down", "Move Down", icon!("arrow-down"))
    },
    menu_item("svc-dup", "Duplicate Item", icon!("copy")),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      ..menu_item("svc-remove", "Remove from Service", icon!("trash"))
    },
  ]);
  entries
}

fn run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(item) = item_at(state, index).cloned() else {
    return;
  };
  match id {
    "svc-present" => state.select_service_item(be, &item.id, true),
    // Presenting the sound that plays pauses it; one that ended meanwhile must not start again.
    "svc-pause" if is_playing(state, &item) => state.select_service_item(be, &item.id, true),
    "svc-loop" => {
      let found = audio_of(state, &item).map(|media| (media.record.id.clone(), is_looping(media)));
      if let Some((media_id, looping)) = found {
        state.set_media_item_loop(be, &media_id, !looping);
      }
    }
    "svc-note" => service_dialogs::ask(Note::Of {
      id: item.id,
      title: item.title,
      note: item.note.unwrap_or_default(),
    }),
    "svc-up" => state.move_service_item(be, &item.id, MoveDirection::Up),
    "svc-down" => state.move_service_item(be, &item.id, MoveDirection::Down),
    "svc-dup" => state.duplicate_service_item(be, &item.id),
    "svc-remove" => state.remove_service_item(be, &item.id),
    _ => {}
  }
}
