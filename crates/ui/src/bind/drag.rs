//! ui::bind::drag -- drags inside the window: into and within the Service Plan, media onto a slide, sections
//! within the arrangement (React `ServicePanel.tsx` `applyServiceDrop`, `SlidesGrid.tsx` `handleSlideDrop`,
//! `ArrangementEditor.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a drag carries the item's name, not the item; the item is looked up when it is dropped,
//! so one that is gone by then does nothing.

use std::rc::Rc;

use presenting_core::content::{PresentationSummary, SongSummary};
use presenting_core::drag::{insert_index, moved_to};
use presenting_core::media::MediaItem;
use presenting_core::ports::Backend;
use slint::{ComponentHandle, DataTransfer, SharedString};

use super::{Studio, bible, inspector, service, slides_menu};
use crate::state::control::ControlState;
use crate::{ControlWindow, DragBridge};

/// Start of the text a drag carries, so text from elsewhere is not taken for an item.
const PREFIX: &str = "presenting-app:";

/// Answers of `service-gap` that are no gap.
const STAYS: i32 = -1;
const REFUSED: i32 = -2;

/// An item being dragged.
enum Dragged {
  Song(SongSummary),
  Deck(PresentationSummary),
  Media(MediaItem),
  /// Row of the verse list.
  Verse(i32),
  /// Row of the Service Plan.
  Row(usize),
  /// Row of the open song's arrangement.
  Section(usize),
}

fn payload(kind: &str, key: &str) -> DataTransfer {
  DataTransfer::from(SharedString::from(format!("{PREFIX}{kind}:{key}")))
}

/// The item `data` names; `None` when it cannot be used (any more).
fn dragged(state: &ControlState, data: &DataTransfer) -> Option<Dragged> {
  let text = data.plain_text().ok()?;
  let (kind, key) = text.strip_prefix(PREFIX)?.split_once(':')?;
  match kind {
    "song" => {
      let song = state.songs.iter().find(|song| song.slug == key)?;
      (song.corrupt != Some(true)).then(|| Dragged::Song(song.clone()))
    }
    "deck" => {
      let deck = state.presentations.iter().find(|deck| deck.slug == key)?;
      (deck.corrupt != Some(true)).then(|| Dragged::Deck(deck.clone()))
    }
    "media" => {
      let media = state.media_items.iter().find(|item| item.record.id == key);
      media.cloned().map(Dragged::Media)
    }
    "verse" => key.parse().ok().map(Dragged::Verse),
    "section" => {
      let row = key.parse().ok()?;
      let count = inspector::current_order(state).len();
      (row < count && !state.library_lock.read_only).then_some(Dragged::Section(row))
    }
    "service" => {
      let items = &state.active_playlist.as_ref()?.items;
      let row = items.iter().position(|item| item.id == key);
      row.map(Dragged::Row)
    }
    _ => None,
  }
}

fn plan_len(state: &ControlState) -> usize {
  let playlist = state.active_playlist.as_ref();
  playlist.map_or(0, |playlist| playlist.items.len())
}

fn service_gap(state: &ControlState, data: &DataTransfer, row: i32, after: bool) -> i32 {
  let insert = insert_index(usize::try_from(row).ok(), after);
  let len = plan_len(state);
  match dragged(state, data) {
    None | Some(Dragged::Section(_)) => REFUSED,
    Some(Dragged::Row(from)) if moved_to(from, insert, len) == from => STAYS,
    Some(_) => i32::try_from(insert.unwrap_or(len)).unwrap_or(STAYS),
  }
}

fn drop_on_service(
  state: &mut ControlState,
  be: &dyn Backend,
  data: &DataTransfer,
  insert: Option<usize>,
) {
  match dragged(state, data) {
    None | Some(Dragged::Section(_)) => {}
    Some(Dragged::Song(song)) => state.add_song_to_service(be, &song, insert),
    Some(Dragged::Deck(deck)) => state.add_presentation_to_service(be, &deck, insert),
    Some(Dragged::Media(media)) => state.add_media_to_service(be, &media, insert),
    Some(Dragged::Verse(row)) => bible::add_row_to_service(state, be, row, insert),
    Some(Dragged::Row(from)) => {
      let to = moved_to(from, insert, plan_len(state));
      if let (Ok(from), Ok(to)) = (isize::try_from(from), isize::try_from(to)) {
        state.reorder_service_item(be, from, to);
      }
    }
  }
}

/// The media item that would become the background of slide `index`.
fn slide_media(state: &ControlState, data: &DataTransfer, index: i32) -> Option<String> {
  match dragged(state, data)? {
    Dragged::Media(media) if slides_menu::takes_background(state, index, &media) => {
      Some(media.record.id)
    }
    _ => None,
  }
}

/// Connect the drag callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<DragBridge>();
  bridge.on_payload(|kind, key| payload(&kind, &key));
  let st = Rc::clone(studio);
  bridge.on_service_gap(move |data, row, after| service_gap(&st.state(), &data, row, after));
  let st = Rc::clone(studio);
  bridge.on_service_row(move |data| {
    let row = match dragged(&st.state(), &data) {
      Some(Dragged::Row(row)) => Some(row),
      _ => None,
    };
    service::row_number(row)
  });
  let st = Rc::clone(studio);
  bridge.on_section_row(move |data| {
    let row = match dragged(&st.state(), &data) {
      Some(Dragged::Section(row)) => Some(row),
      _ => None,
    };
    service::row_number(row)
  });
  let st = Rc::clone(studio);
  bridge.on_dropped_on_service(move |data, row, after| {
    let insert = insert_index(usize::try_from(row).ok(), after);
    st.dispatch(move |state, be| drop_on_service(state, be, &data, insert));
  });
  let st = Rc::clone(studio);
  bridge.on_slide_accepts(move |data, index| slide_media(&st.state(), &data, index).is_some());
  let st = Rc::clone(studio);
  bridge.on_dropped_on_slide(move |data, index| {
    st.dispatch(move |state, be| {
      if let Some(media_id) = slide_media(state, &data, index) {
        slides_menu::assign_background(state, be, index, &media_id);
      }
    });
  });
}
