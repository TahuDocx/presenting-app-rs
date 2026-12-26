//! ui::bind::slides_menu -- the menu of a slide (React `SlidesGrid.tsx`, `SlidesPanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: entries are React's, in React's order; a stale index gives no entry and does nothing.

use presenting_core::content::DeckItemKind;
use presenting_core::group_colors::{FlatDeckSlide, build_flat_deck_slides};
use presenting_core::lyrics::slide_background_key;
use presenting_core::media::{MediaItem, MediaKind};
use presenting_core::ports::Backend;
use presenting_core::types::{BackgroundFit, BackgroundKind, BackgroundSpec, resolve_media_loop};

use super::RowMenu;
use super::service_menu::{icon, menu_item, menu_separator, submenu_item, with_submenu};
use crate::generated::{UiContextMenuItem, UiSubmenuItem};
use crate::state::control::{ControlState, DangerAction, DangerConfirmRequest};
use crate::state::output::PresentSlideOptions;

/// Submenu ids: one of these, then the section type or media id.
const SECTION_TYPE: &str = "slide-section-type:";
const SET_BG: &str = "slide-set-bg:";

/// Menu of a slide card or list row.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "slide",
  items,
  run,
};

fn slide_at(state: &ControlState, index: i32) -> Option<FlatDeckSlide> {
  let index = usize::try_from(index).ok()?;
  build_flat_deck_slides(state.active_deck.as_ref())
    .into_iter()
    .nth(index)
}

/// React `isSongDeck`: a saved song is open and the deck shows a song.
fn is_song_deck(state: &ControlState) -> bool {
  let song_kind = state
    .active_deck
    .as_ref()
    .is_some_and(|deck| deck.kind == DeckItemKind::Song);
  state.active_song.is_some() && song_kind
}

/// React `canAttachSongBg`: only a slide of a saved song has a background of its own.
fn has_own_background(state: &ControlState, at: &FlatDeckSlide) -> bool {
  is_song_deck(state) && !at.section_id.starts_with("sec-blank-")
}

/// An image or video that is still on disk.
fn is_visual(media: &MediaItem) -> bool {
  matches!(media.record.kind, MediaKind::Image | MediaKind::Video) && !media.missing_on_disk
}

/// Can `media` become the background of slide `index`?
pub(super) fn takes_background(state: &ControlState, index: i32, media: &MediaItem) -> bool {
  is_visual(media) && slide_at(state, index).is_some_and(|at| has_own_background(state, &at))
}

/// Put media `media_id` behind slide `index` of the open song.
///
/// # Side Effects
/// Saves the song; reports a failed save.
pub(super) fn assign_background(
  state: &mut ControlState,
  be: &dyn Backend,
  index: i32,
  media_id: &str,
) {
  if let Some(at) = slide_at(state, index) {
    set_background(state, be, &at, media_id);
  }
}

/// Images and videos that are still on disk, as background choices.
fn background_rows(state: &ControlState) -> Vec<UiSubmenuItem> {
  let visual = state.media_items.iter().filter(|media| is_visual(media));
  let rows: Vec<_> = visual
    .map(|media| submenu_item(format!("{SET_BG}{}", media.record.id), &media.record.name))
    .collect();
  if rows.is_empty() {
    return vec![UiSubmenuItem {
      disabled: true,
      ..submenu_item(String::new(), "Import media in Media Bin first")
    }];
  }
  rows
}

/// Put media `media_id` behind a slide of the open song.
fn set_background(state: &mut ControlState, be: &dyn Backend, at: &FlatDeckSlide, media_id: &str) {
  let Some(slug) = state.active_song.as_ref().map(|song| song.slug.clone()) else {
    return;
  };
  let mut media = state.media_items.iter();
  let Some(media) = media.find(|media| media.record.id == media_id) else {
    return;
  };
  let is_video = media.record.kind == MediaKind::Video;
  let background = BackgroundSpec {
    kind: if is_video {
      BackgroundKind::Video
    } else {
      BackgroundKind::Image
    },
    src: media.media_url.clone(),
    fit: Some(BackgroundFit::Cover),
    muted: is_video.then_some(true),
    loop_playback: is_video
      .then(|| resolve_media_loop(media.record.kind, media.record.loop_playback)),
  };
  let key = slide_background_key(&at.section_label, at.slide_index_in_section);
  state.set_song_slide_background(be, &slug, &key, Some(&background));
}

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(at) = slide_at(state, index) else {
    return Vec::new();
  };
  let types = state.section_types.iter();
  let types = types.map(|kind| submenu_item(format!("{SECTION_TYPE}{}", kind.id), &kind.label));
  let mut entries = vec![
    UiContextMenuItem {
      shortcut: "Enter".into(),
      ..menu_item("slide-present", "Present Live", icon!("player-play"))
    },
    UiContextMenuItem {
      shortcut: "Ctrl+D".into(),
      ..menu_item("slide-duplicate", "Duplicate Slide", icon!("copy"))
    },
    with_submenu(
      menu_item("slide-section-type", "Section Type", icon!("tag")),
      types.collect(),
    ),
  ];
  let song_deck = is_song_deck(state);
  if has_own_background(state, &at) {
    entries.push(with_submenu(
      menu_item("slide-set-bg", "Set Slide Background", icon!("photo")),
      background_rows(state),
    ));
    if at.slide.background.is_some() {
      let label = "Clear Slide Background";
      entries.push(menu_item("slide-clear-bg", label, icon!("photo-off")));
    }
  }
  if song_deck {
    entries.extend([
      menu_item("slide-quick-edit", "Quick Edit Lyrics…", icon!("edit")),
      menu_item(
        "slide-convert",
        "Convert to Presentation…",
        icon!("presentation"),
      ),
    ]);
  } else if state.active_presentation.is_some()
    && state
      .active_deck
      .as_ref()
      .is_some_and(|deck| deck.kind == DeckItemKind::Presentation)
  {
    let label = "Open in Slide Editor";
    entries.push(menu_item("slide-editor", label, icon!("edit")));
  }
  entries.extend([
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      ..menu_item("slide-delete", "Delete Slide", icon!("trash"))
    },
  ]);
  entries
}

fn run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(at) = slide_at(state, index) else {
    return;
  };
  if let Some(kind) = id.strip_prefix(SECTION_TYPE) {
    state.set_section_type(be, &at.section_id, kind);
    return;
  }
  if let Some(media_id) = id.strip_prefix(SET_BG) {
    set_background(state, be, &at, media_id);
    return;
  }
  let song = state.active_song.as_ref().map(|song| song.slug.clone());
  match id {
    "slide-present" => {
      state.present_slide_at(be, at.flat_index, &PresentSlideOptions::default());
    }
    "slide-duplicate" => state.duplicate_slide(&at.slide.id),
    "slide-clear-bg" => {
      if let Some(slug) = song {
        let key = slide_background_key(&at.section_label, at.slide_index_in_section);
        state.set_song_slide_background(be, &slug, &key, None);
      }
    }
    "slide-quick-edit" => {
      if let Some(slug) = song {
        state.open_quick_edit_modal(be, &slug);
      }
    }
    "slide-convert" => {
      let created = song.and_then(|slug| state.convert_song_to_presentation(be, &slug));
      if let Some(created) = created {
        state.open_slide_editor(be, Some(&created.slug), None);
      }
    }
    "slide-editor" => {
      if let Some(slug) = state.active_presentation.as_ref().map(|p| p.slug.clone()) {
        state.open_slide_editor(be, Some(&slug), Some(&at.slide.id));
      }
    }
    "slide-delete" => ask_delete_slide(state, be, &at),
    _ => {}
  }
}

fn ask_delete_slide(state: &mut ControlState, be: &dyn Backend, at: &FlatDeckSlide) {
  let number = at.flat_index + 1;
  let title = state.active_deck.as_ref().map(|deck| &deck.title);
  let request = DangerConfirmRequest {
    title: "Delete Slide".to_string(),
    description: format!(
      "Do you really want to delete Slide {number} ({})?",
      at.section_label
    ),
    detail: title.map(|title| format!("This removes the slide from \"{title}\".")),
    confirm_label: "Delete Slide".to_string(),
    cancel_label: None,
    always_prompt: false,
    action: DangerAction::DeleteSlide {
      slide_id: at.slide.id.clone(),
    },
  };
  state.request_danger_confirm_and_run(be, request);
}
