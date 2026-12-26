//! ui::bind::media -- Media tab of the bottom bin on `ControlState` (React `MediaTab.tsx`):
//! cards, sidebar, filters, clicks, row menu and the header buttons.
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: card, chip and sidebar indexes refer to what `refresh` showed last.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use presenting_core::media::{MediaCodecStatus, MediaItem, MediaKind};
use presenting_core::ports::Backend;
use presenting_core::settings::MediaClickBehavior;
use presenting_core::types::{AudioStatus, resolve_media_loop};
use slint::{Color, ComponentHandle, SharedString};

use super::collections::{Choice, Target};
use super::service_menu::{icon, menu_item, menu_separator};
use super::{RowMenu, Studio, collections, sync_rows};
use crate::filters::{MediaKindFilter, filter_media_items, media_kind_chips};
use crate::generated::{MediaCardData, UiContextMenuItem};
use crate::state::control::{ControlState, DangerAction, DangerConfirmRequest};
use crate::state::output::PresentSlideOptions;
use crate::{ControlWindow, MediaBridge, MediaExtra, SideRow};

/// Sidebar names that are not collections (React `COLLECTION_ALL`, `COLLECTION_OUTSIDE`).
const ALL: &str = "All Media";
const OUTSIDE: &str = "Outside";

/// The tab's own state (React `useState`) and what it shows.
struct View {
  shown: Vec<MediaItem>,
  sidebar: Vec<String>,
  chips: Vec<MediaKindFilter>,
  kind: MediaKindFilter,
  search: String,
  studio: Weak<Studio>,
}

impl Default for View {
  fn default() -> Self {
    Self {
      shown: Vec::new(),
      sidebar: Vec::new(),
      chips: Vec::new(),
      kind: MediaKindFilter::All,
      search: String::new(),
      studio: Weak::new(),
    }
  }
}

thread_local! {
  /// One Control window per UI thread; `wire` resets it.
  static VIEW: RefCell<View> = RefCell::default();
}

pub(super) const MENU: RowMenu = RowMenu {
  kind: "media",
  items: menu_items,
  run: run_menu_item,
};

/// The item of a shown card.
fn row(index: i32) -> Option<MediaItem> {
  let index = usize::try_from(index).ok()?;
  VIEW.with_borrow(|view| view.shown.get(index).cloned())
}

/// Start the background transcode of `media_id` (it needs the `Studio`, not just the state).
pub(super) fn start_transcode(media_id: &str) {
  let studio = VIEW.with_borrow(|view| view.studio.upgrade());
  if let Some(studio) = studio {
    studio.transcode_media(media_id.to_string(), false);
  }
}

/// Where an import goes: the open collection, unless it is one of the two fixed lists.
pub(super) fn import_target(state: &ControlState) -> Option<String> {
  let active = &state.media_active_collection;
  (active != ALL && active != OUTSIDE).then(|| active.clone())
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  VIEW.take();
  VIEW.with_borrow_mut(|view| view.studio = Rc::downgrade(studio));
  let bridge = window.global::<MediaBridge>();
  let st = Rc::clone(studio);
  bridge.on_sidebar_clicked(move |index| {
    let name = usize::try_from(index)
      .ok()
      .and_then(|index| VIEW.with_borrow(|view| view.sidebar.get(index).cloned()));
    if let Some(name) = name {
      st.dispatch(move |state, _| state.set_media_active_collection(&name));
    }
  });
  let st = Rc::clone(studio);
  bridge.on_new_playlist_clicked(move || {
    st.dispatch(|_, _| collections::ask(Target::Media));
  });
  let st = Rc::clone(studio);
  bridge.on_kind_clicked(move |index| {
    VIEW.with_borrow_mut(|view| {
      let chip = usize::try_from(index).ok().and_then(|i| view.chips.get(i));
      view.kind = chip.copied().unwrap_or(MediaKindFilter::All);
    });
    st.dispatch(|_, _| {});
  });
  let st = Rc::clone(studio);
  bridge.on_search_edited(move |query| {
    VIEW.with_borrow_mut(|view| view.search = query.into());
    st.dispatch(|_, _| {});
  });
  for double in [false, true] {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    let click = move |index| {
      if let Some(item) = row(index) {
        st.dispatch(move |state, be| click_card(state, be, &item, double));
      }
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys();
      }
    };
    if double {
      bridge.on_card_double_clicked(click);
    } else {
      bridge.on_card_clicked(click);
    }
  }
  for import in [false, true] {
    let st = Rc::clone(studio);
    let run = move || {
      st.dispatch(|state, be| {
        let target = import_target(state);
        state.pick_and_import_media(be, target.as_deref());
      });
    };
    if import {
      bridge.on_import_clicked(run);
    } else {
      bridge.on_empty_clicked(run);
    }
  }
  let st = Rc::clone(studio);
  bridge.on_click_mode_clicked(move || {
    st.dispatch(|state, be| {
      let next = match state.settings.library.media_click_behavior {
        MediaClickBehavior::SinglePreviewDoubleShow => MediaClickBehavior::SingleClickShow,
        MediaClickBehavior::SingleClickShow => MediaClickBehavior::SinglePreviewDoubleShow,
      };
      state.set_media_click_behavior(be, next);
    });
  });
}

/// React `handleCardClick` and `handleCardDoubleClick`.
fn click_card(state: &mut ControlState, be: &dyn Backend, item: &MediaItem, double: bool) {
  state.set_preview_media_id(Some(item.record.id.clone()));
  let show_at_once =
    state.settings.library.media_click_behavior == MediaClickBehavior::SingleClickShow;
  if double && show_at_once && item.record.kind == MediaKind::Audio {
    return;
  }
  if double || show_at_once {
    state.present_media_background(be, item, &PresentSlideOptions::default());
  }
}

/// Whether `media` is the live audio, playing now.
fn audio_playing(state: &ControlState, media: &MediaItem) -> bool {
  let audio = &state.output.output_state.audio;
  audio.src.as_deref() == Some(media.media_url.as_str()) && audio.status == AudioStatus::Playing
}

/// Create the media collection `name` and open it.
pub(super) fn create_collection(state: &mut ControlState, be: &dyn Backend, name: &str) {
  state.create_media_collection(be, name);
  state.set_media_active_collection(name);
}

fn menu_items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(media) = row(index) else {
    return Vec::new();
  };
  let kind = media.record.kind;
  let mut items = Vec::new();
  if kind == MediaKind::Audio {
    let label = if audio_playing(state, &media) {
      "Pause Audio"
    } else {
      "Play Audio"
    };
    items.push(menu_item("audio", label, icon!("player-play")));
  } else {
    items.push(menu_item(
      "background",
      "Set as Background",
      icon!("player-play"),
    ));
  }
  items.push(menu_item("service", "Add to Service", icon!("plus")));
  if kind != MediaKind::Audio {
    items.push(menu_item("logo", "Set as Logo", icon!("photo")));
  }
  if kind != MediaKind::Image {
    let on = resolve_media_loop(kind, media.record.loop_playback);
    items.push(UiContextMenuItem {
      shortcut: if on {
        "\u{2713}".into()
      } else {
        SharedString::new()
      },
      ..menu_item("loop", "Loop Playback", &[])
    });
  }
  if media.is_outside_media_folder {
    items.push(menu_item("copy", "Copy into Media Folder", icon!("copy")));
  }
  if kind != MediaKind::Image {
    if state.transcode_jobs.contains_key(&media.record.id) {
      items.push(menu_item("cancel", "Cancel Transcode", icon!("x")));
    } else {
      // React's icon (tabler `transform`) is not in resources/icons: no icon for now.
      items.push(menu_item("transcode", "Transcode to MP4\u{2026}", &[]));
    }
  }
  if !state.media_collections.is_empty() {
    items.push(collections::submenu(
      menu_item("collections", "Collections", &[]),
      state.media_collections.iter().map(String::as_str),
      |name| media.record.collections.iter().any(|item| item == name),
      false,
    ));
  }
  items.push(menu_item(
    "reveal",
    "Reveal in File Manager",
    icon!("folder"),
  ));
  items.push(menu_separator());
  items.push(UiContextMenuItem {
    danger: true,
    ..menu_item("remove", "Remove", icon!("trash"))
  });
  items
}

fn run_menu_item(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(media) = row(index) else {
    return;
  };
  let media_id = media.record.id.as_str();
  if let Some(Choice::Toggle(name)) = collections::choice(id) {
    let mut next = media.record.collections.clone();
    if next.iter().any(|item| item == name) {
      next.retain(|item| item != name);
    } else {
      next.push(name.to_string());
    }
    state.set_media_item_collections(be, media_id, &next);
    return;
  }
  match id {
    "audio" => state.play_media_audio(be, &media),
    "background" => state.present_media_background(be, &media, &PresentSlideOptions::default()),
    "service" => {
      state.add_media_to_service(be, &media, None);
    }
    "logo" => state.set_logo_media(be, Some(&media.media_url)),
    "loop" => {
      let on = resolve_media_loop(media.record.kind, media.record.loop_playback);
      state.set_media_item_loop(be, media_id, !on);
    }
    "copy" => state.copy_media_to_folder(be, media_id),
    "cancel" => state.cancel_media_transcode(be, media_id),
    "transcode" => start_transcode(media_id),
    "reveal" => state.reveal_media(be, media_id),
    "remove" => state.request_danger_confirm_and_run(
      be,
      DangerConfirmRequest {
        title: "Remove Media".to_string(),
        description: format!(
          "Do you really want to remove \"{}\" from the Media Library?",
          media.record.name
        ),
        detail: Some(
          "Only the library reference in media.json is removed; the original file on disk \
           stays untouched."
            .to_string(),
        ),
        confirm_label: "Remove Media".to_string(),
        cancel_label: None,
        always_prompt: false,
        action: DangerAction::RemoveMedia {
          media_id: media_id.to_string(),
        },
      },
    ),
    _ => {}
  }
}

/// React `formatMediaDuration`.
pub(super) fn format_duration(seconds: Option<f64>) -> String {
  match seconds {
    Some(seconds) if seconds.is_finite() && seconds >= 0.0 => {
      let rounded = seconds.round() as u64;
      format!("{}:{:02}", rounded / 60, rounded % 60)
    }
    _ => "--:--".to_string(),
  }
}

/// React `formatMediaResolution`.
pub(super) fn format_resolution(width: Option<u32>, height: Option<u32>) -> String {
  match (width, height) {
    (Some(width), Some(height)) if width > 0 && height > 0 => {
      if height >= 2160 {
        "4K".to_string()
      } else {
        format!("{height}p")
      }
    }
    _ => String::new(),
  }
}

/// Placeholder thumbnail colour of a kind (no thumbnails are decoded).
pub(super) fn thumb_color(kind: MediaKind) -> Color {
  match kind {
    MediaKind::Video => Color::from_rgb_u8(20, 48, 94),
    MediaKind::Image => Color::from_rgb_u8(87, 45, 57),
    MediaKind::Audio => Color::from_rgb_u8(12, 63, 55),
  }
}

pub(super) fn kind_name(kind: MediaKind) -> &'static str {
  match kind {
    MediaKind::Video => "video",
    MediaKind::Image => "image",
    MediaKind::Audio => "audio",
  }
}

/// React's type badge.
fn type_label(media: &MediaItem) -> String {
  let looping = resolve_media_loop(media.record.kind, media.record.loop_playback);
  match media.record.kind {
    MediaKind::Image => "IMG".to_string(),
    MediaKind::Audio if looping => "AUD \u{b7} LOOP".to_string(),
    MediaKind::Audio => "AUD".to_string(),
    MediaKind::Video if media.record.codec_status == MediaCodecStatus::NeedsTranscode => {
      let name = media.record.name.as_str();
      name.rsplit('.').next().unwrap_or("VID").to_uppercase()
    }
    MediaKind::Video if looping => "LOOP".to_string(),
    MediaKind::Video => "VID".to_string(),
  }
}

fn card(state: &ControlState, media: &MediaItem) -> (MediaCardData, MediaExtra) {
  let record = &media.record;
  let live = if record.kind == MediaKind::Audio {
    audio_playing(state, media)
  } else {
    let background = state.output.output_state.background.as_ref();
    background.is_some_and(|spec| spec.src == media.media_url)
  };
  let job = state.transcode_jobs.get(&record.id);
  let image = record.kind == MediaKind::Image;
  let percent = job.map(|job| format!("{}%", job.percent));
  let color = thumb_color(record.kind);
  let data = MediaCardData {
    id: record.id.as_str().into(),
    name: record.name.as_str().into(),
    kind: kind_name(record.kind).into(),
    duration: match (&percent, image) {
      (Some(percent), _) => percent.as_str().into(),
      (None, true) => SharedString::new(),
      (None, false) => format_duration(record.duration_sec).into(),
    },
    resolution: if image {
      let text = format_resolution(record.width, record.height);
      if text.is_empty() {
        "IMG".into()
      } else {
        text.into()
      }
    } else {
      SharedString::new()
    },
    is_live: live,
    is_preview: state.preview_media_id.as_deref() == Some(record.id.as_str()) && !live,
    is_outside: media.is_outside_media_folder,
    transcode_pct: job.map_or(0, |job| job.percent.round() as i32),
    bg_color_a: color,
    bg_color_b: color,
  };
  let extra = MediaExtra {
    badge: type_label(media).into(),
    job: percent.unwrap_or_default().into(),
  };
  (data, extra)
}

/// Sidebar rows (name behind each) and their counts.
fn sides(state: &ControlState) -> (Vec<String>, Vec<SideRow>) {
  let outside = state
    .media_items
    .iter()
    .filter(|i| i.is_outside_media_folder)
    .count();
  let active = &state.media_active_collection;
  let line = |name: &str, count: String, warn: bool| SideRow {
    label: name.into(),
    count: count.into(),
    selected: active == name,
    warn,
  };
  let mut names = vec![ALL.to_string()];
  let mut rows = vec![line(ALL, state.media_items.len().to_string(), false)];
  for name in &state.media_collections {
    let count = state
      .media_items
      .iter()
      .filter(|i| i.record.collections.contains(name))
      .count();
    names.push(name.clone());
    rows.push(line(name, count.to_string(), false));
  }
  names.push(OUTSIDE.to_string());
  let count = if outside > 0 {
    format!("! {outside}")
  } else {
    "0".to_string()
  };
  rows.push(line(OUTSIDE, count, outside > 0));
  (names, rows)
}

/// Copy the state to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<MediaBridge>();
  VIEW.with_borrow_mut(|view| {
    let (names, rows) = sides(state);
    view.sidebar = names;
    if let Some(model) = sync_rows(&bridge.get_sidebar(), rows) {
      bridge.set_sidebar(model);
    }
    let chips = media_kind_chips(&state.media_items);
    view.chips = chips.iter().map(|chip| chip.value).collect();
    let labels = chips
      .iter()
      .map(|chip| SharedString::from(chip.label))
      .collect();
    if let Some(model) = sync_rows(&bridge.get_kinds(), labels) {
      bridge.set_kinds(model);
    }
    let selected = view.chips.iter().position(|value| *value == view.kind);
    bridge.set_kind(selected.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
    let active = state.media_active_collection.as_str();
    let in_list: Vec<MediaItem> = state
      .media_items
      .iter()
      .filter(|media| match active {
        ALL => true,
        OUTSIDE => media.is_outside_media_folder,
        name => media.record.collections.iter().any(|c| c == name),
      })
      .cloned()
      .collect();
    view.shown = filter_media_items(&in_list, &view.search, view.kind)
      .into_iter()
      .cloned()
      .collect();
    let (cards, extra): (Vec<_>, Vec<_>) = view.shown.iter().map(|m| card(state, m)).unzip();
    if let Some(model) = sync_rows(&window.get_media_items(), cards) {
      window.set_media_items(model);
    }
    if let Some(model) = sync_rows(&bridge.get_extra(), extra) {
      bridge.set_extra(model);
    }
    let filtering = !view.search.trim().is_empty() || view.kind != MediaKindFilter::All;
    let title = if state.media_items.is_empty() {
      "Drop videos, images, or audio here".to_string()
    } else if filtering {
      "No media match your search".to_string()
    } else {
      format!("No items in {active}")
    };
    bridge.set_empty_title(title.into());
    bridge.set_empty_text(
      "Import loops, stills, or audio tracks by reference without moving files.".into(),
    );
    bridge.set_empty_action("+ Import Media".into());
    let behavior = state.settings.library.media_click_behavior;
    bridge.set_double_show(behavior == MediaClickBehavior::SinglePreviewDoubleShow);
  });
}
