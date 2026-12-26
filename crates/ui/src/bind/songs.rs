//! ui::bind::songs -- Songs tab of the bottom bin on `ControlState` (React `SongsTab.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: row, tag and sidebar indexes refer to what `refresh` showed last.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::content::SongSummary;
use presenting_core::lock::parse_iso_millis;
use presenting_core::ports::Backend;
use presenting_core::search::SearchItemKind;
use slint::{ComponentHandle, SharedString};

use super::collections::{Choice, Target};
use super::service_menu::{icon, menu_item, menu_separator};
use super::{RowMenu, Studio, collections, sync_rows};
use crate::filters::{
  LibrarySmartFilter, SongFilterOptions, collect_song_collections, collect_song_tags, filter_songs,
  format_last_used,
};
use crate::generated::{SongRowData, UiContextMenuItem};
use crate::state::control::ControlState;
use crate::{ControlWindow, SideRow, SongsBridge};

/// What one sidebar row filters by.
#[derive(Clone)]
enum Side {
  All,
  Collection(String),
  Smart(LibrarySmartFilter),
}

/// The tab's own state (React `useState`) and what it shows.
#[derive(Default)]
struct View {
  shown: Vec<SongSummary>,
  sidebar: Vec<Side>,
  tags: Vec<String>,
  matched: Option<Vec<String>>,
  delete: Option<SongSummary>,
}

thread_local! {
  /// One Control window per UI thread; `wire` resets it.
  static VIEW: RefCell<View> = RefCell::default();
}

pub(super) const MENU: RowMenu = RowMenu {
  kind: "song",
  items: menu_items,
  run: run_menu_item,
};

/// The song of a shown row.
fn row(index: i32) -> Option<SongSummary> {
  let index = usize::try_from(index).ok()?;
  VIEW.with_borrow(|view| view.shown.get(index).cloned())
}

fn corrupt(song: &SongSummary) -> bool {
  song.corrupt == Some(true)
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  VIEW.take();
  let bridge = window.global::<SongsBridge>();
  let st = Rc::clone(studio);
  bridge.on_sidebar_clicked(move |index| st.dispatch(move |state, _| choose_side(state, index)));
  let st = Rc::clone(studio);
  bridge.on_tag_clicked(move |index| st.dispatch(move |state, _| choose_tag(state, index)));
  let st = Rc::clone(studio);
  bridge.on_search_edited(move |query| {
    st.dispatch(move |state, be| search(state, be, query.into()));
  });
  for double in [false, true] {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    let click = move |index| {
      if let Some(song) = row(index) {
        st.dispatch(move |state, be| state.select_song(be, &song.slug, double));
      }
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys();
      }
    };
    if double {
      bridge.on_row_double_clicked(click);
    } else {
      bridge.on_row_clicked(click);
    }
  }
  let st = Rc::clone(studio);
  bridge.on_add_clicked(move |index| {
    if let Some(song) = row(index).filter(|song| !corrupt(song)) {
      st.dispatch(move |state, be| {
        state.add_song_to_service(be, &song, None);
      });
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_empty_clicked(move || {
    let Some(window) = weak.upgrade() else {
      return;
    };
    let bridge = window.global::<SongsBridge>();
    let clear = bridge.get_empty_action() == "Clear Search";
    if clear {
      bridge.set_query(SharedString::new());
    }
    st.dispatch(move |state, be| {
      if state.songs.is_empty() {
        state.open_new_song_modal(None);
      } else if clear {
        search(state, be, String::new());
      } else {
        choose_side(state, 0);
        state.set_library_smart_filter(LibrarySmartFilter::All);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_new_clicked(move || st.dispatch(|state, _| state.open_new_song_modal(None)));
  let st = Rc::clone(studio);
  bridge.on_delete_confirmed(move || {
    st.dispatch(|state, be| {
      if let Some(song) = VIEW.with_borrow_mut(|view| view.delete.take()) {
        state.delete_song(be, &song.slug);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_delete_cancelled(move || {
    VIEW.with_borrow_mut(|view| view.delete = None);
    st.dispatch(|_, _| {});
  });
}

fn choose_side(state: &mut ControlState, index: i32) {
  let side = usize::try_from(index)
    .ok()
    .and_then(|index| VIEW.with_borrow(|view| view.sidebar.get(index).cloned()));
  match side {
    Some(Side::All) => {
      state.set_library_smart_filter(LibrarySmartFilter::All);
      state.set_library_collection(None);
    }
    Some(Side::Smart(filter)) => {
      state.set_library_collection(None);
      state.set_library_smart_filter(filter);
    }
    Some(Side::Collection(name)) => {
      let selected = state.library_collection.as_ref() == Some(&name);
      if matches!(
        state.library_smart_filter,
        LibrarySmartFilter::Recent | LibrarySmartFilter::Flagged
      ) {
        state.set_library_smart_filter(LibrarySmartFilter::All);
      }
      state.set_library_collection((!selected).then_some(name));
    }
    None => {}
  }
}

fn choose_tag(state: &mut ControlState, index: i32) {
  let tag = usize::try_from(index - 1)
    .ok()
    .and_then(|index| VIEW.with_borrow(|view| view.tags.get(index).cloned()));
  state.set_library_smart_filter(tag.map_or(LibrarySmartFilter::All, LibrarySmartFilter::Tag));
}

fn search(state: &mut ControlState, be: &dyn Backend, query: String) {
  let trimmed = query.trim();
  let matched = (!trimmed.is_empty())
    .then(|| be.search_library(trimmed, Some(SearchItemKind::Song)).ok())
    .flatten()
    .map(|found| found.song_slugs);
  VIEW.with_borrow_mut(|view| view.matched = matched);
  state.library_search = query;
}

fn request_delete(state: &mut ControlState, be: &dyn Backend, song: SongSummary) {
  if state.settings.library.confirm_on_delete {
    VIEW.with_borrow_mut(|view| view.delete = Some(song));
  } else {
    state.delete_song(be, &song.slug);
  }
}

/// Put `song` in or out of `collection`; a name that differs only in case is replaced.
pub(super) fn set_in_collection(
  state: &mut ControlState,
  be: &dyn Backend,
  song: &SongSummary,
  collection: &str,
  is_in: bool,
) {
  let mut next = collections::without(&song.collections, collection);
  if is_in {
    next.push(collection.to_string());
  }
  state.set_song_collections(be, &song.slug, &next);
}

fn menu_items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(song) = row(index) else {
    return Vec::new();
  };
  let names = collect_song_collections(&state.songs);
  let off = corrupt(&song);
  let entry = |id, label, icon: &[u8]| UiContextMenuItem {
    disabled: off,
    ..menu_item(id, label, icon)
  };
  vec![
    entry("present", "Present", icon!("player-play")),
    entry("service", "Add to Service", icon!("plus")),
    entry("quick-edit", "Quick Edit Lyrics\u{2026}", icon!("edit")),
    entry("properties", "Edit Properties\u{2026}", icon!("edit")),
    collections::submenu(
      entry("collections", "Collections", icon!("folder")),
      names.iter().map(|entry| entry.name.as_str()),
      |name| collections::has(&song.collections, name),
      true,
    ),
    entry("duplicate", "Duplicate", icon!("copy")),
    entry(
      "convert",
      "Convert to Presentation\u{2026}",
      icon!("presentation"),
    ),
    menu_item("reveal", "Reveal in File Manager", icon!("folder")),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      ..menu_item("delete", "Delete\u{2026}", icon!("trash"))
    },
  ]
}

fn run_menu_item(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(song) = row(index) else {
    return;
  };
  match collections::choice(id) {
    Some(Choice::New) => return collections::ask(Target::Song(song)),
    Some(Choice::Toggle(name)) => {
      let is_in = collections::has(&song.collections, name);
      return set_in_collection(state, be, &song, name, !is_in);
    }
    None => {}
  }
  match id {
    "present" => state.select_song(be, &song.slug, true),
    "service" => {
      state.add_song_to_service(be, &song, None);
    }
    "quick-edit" => state.open_quick_edit_modal(be, &song.slug),
    "properties" => state.open_song_properties_modal(be, &song.slug),
    "duplicate" => state.duplicate_song(be, &song.slug),
    "convert" => {
      state.convert_song_to_presentation(be, &song.slug);
    }
    "reveal" => state.reveal_song(be, &song.slug),
    "delete" => request_delete(state, be, song),
    _ => {}
  }
}

fn song_row(state: &ControlState, song: &SongSummary) -> SongRowData {
  let off = corrupt(song);
  let author = if off {
    "Corrupt song file"
  } else {
    song.author.as_deref().unwrap_or("Unknown author")
  };
  let presented = song.last_presented_at.as_deref().and_then(parse_iso_millis);
  SongRowData {
    slug: song.slug.as_str().into(),
    title: song.title.as_str().into(),
    author: author.into(),
    song_key: song.key.as_deref().unwrap_or("").into(),
    tags: song.tags.join(" \u{b7} ").into(),
    slides_count: if off {
      SharedString::new()
    } else {
      song.slide_count.to_string().into()
    },
    last_used: format_last_used(presented, state.now_ms, state.utc_offset_minutes).into(),
    is_selected: state.active_song_slug.as_ref() == Some(&song.slug),
    is_flagged: off,
  }
}

/// The sidebar rows and what each filters by.
fn sides(state: &ControlState) -> Vec<(Side, SideRow)> {
  let smart = &state.library_smart_filter;
  let tag_or_all = matches!(smart, LibrarySmartFilter::All | LibrarySmartFilter::Tag(_));
  let line = |label: &str, count: String, selected: bool| SideRow {
    label: label.into(),
    count: count.into(),
    selected,
    warn: false,
  };
  let all = state.library_collection.is_none() && tag_or_all;
  let mut sides = vec![(
    Side::All,
    line("All Songs", state.songs.len().to_string(), all),
  )];
  for entry in collect_song_collections(&state.songs) {
    let selected = state.library_collection.as_ref() == Some(&entry.name);
    let row = line(&entry.name, entry.count.to_string(), selected);
    sides.push((Side::Collection(entry.name), row));
  }
  let recent = *smart == LibrarySmartFilter::Recent;
  sides.push((
    Side::Smart(LibrarySmartFilter::Recent),
    line("Recent", String::new(), recent),
  ));
  let flagged = state.songs.iter().filter(|song| corrupt(song)).count();
  let count = if flagged > 0 {
    flagged.to_string()
  } else {
    String::new()
  };
  let row = SideRow {
    warn: flagged > 0,
    ..line("Flagged", count, *smart == LibrarySmartFilter::Flagged)
  };
  sides.push((Side::Smart(LibrarySmartFilter::Flagged), row));
  sides
}

/// Copy the state to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<SongsBridge>();
  VIEW.with_borrow_mut(|view| {
    let (kinds, rows): (Vec<Side>, Vec<SideRow>) = sides(state).into_iter().unzip();
    view.sidebar = kinds;
    if let Some(model) = sync_rows(&bridge.get_sidebar(), rows) {
      bridge.set_sidebar(model);
    }
    view.tags = collect_song_tags(&state.songs);
    let labels: Vec<SharedString> = std::iter::once("All")
      .chain(view.tags.iter().map(String::as_str))
      .map(Into::into)
      .collect();
    if let Some(model) = sync_rows(&bridge.get_tags(), labels) {
      bridge.set_tags(model);
    }
    let selected = match &state.library_smart_filter {
      LibrarySmartFilter::All => Some(0),
      LibrarySmartFilter::Tag(tag) => view
        .tags
        .iter()
        .position(|name| name.to_lowercase() == tag.to_lowercase())
        .map(|index| index + 1),
      _ => None,
    };
    bridge.set_selected_tag(selected.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
    bridge.set_total(i32::try_from(state.songs.len()).unwrap_or(i32::MAX));
    view.shown = filter_songs(
      &state.songs,
      &SongFilterOptions {
        smart: state.library_smart_filter.clone(),
        collection: state.library_collection.clone(),
        query: state.library_search.clone(),
        matched_slugs: view.matched.clone(),
      },
    );
    let rows = view
      .shown
      .iter()
      .map(|song| song_row(state, song))
      .collect();
    if let Some(model) = sync_rows(&window.get_songs(), rows) {
      window.set_songs(model);
    }
    let query = state.library_search.trim();
    let (title, text, action) = if state.songs.is_empty() {
      (
        "No songs yet".to_string(),
        "Create a new song, paste lyrics, or drop a .txt file here to build your worship library.",
        "New Song\u{2026}",
      )
    } else if query.is_empty() {
      (
        "No songs match this filter".to_string(),
        "Pick another filter or collection.",
        "Show All Songs",
      )
    } else {
      (
        format!("No search results for \"{query}\""),
        "Check spelling or clear the search query.",
        "Clear Search",
      )
    };
    bridge.set_empty_title(title.into());
    bridge.set_empty_text(text.into());
    bridge.set_empty_action(action.into());
    let delete = view.delete.as_ref().map(|song| {
      format!(
        "Permanently delete \"{}\" ({}) from the library folder?\n\n\
         This removes the canonical lyrics.txt and song.json files from disk.",
        song.title, song.slug
      )
    });
    bridge.set_delete_text(delete.unwrap_or_default().into());
  });
}
