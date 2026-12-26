//! ui::bind::collections -- the Collections submenu and the dialog that names a collection or a
//! service plan (React `SongsTab.tsx`, `PresentationsTab.tsx`, `MediaTab.tsx`, `ServicePanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the dialog is open while `ASKED` holds what the name is for.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::content::{PresentationSummary, SongSummary};
use presenting_core::js_text::js_trim;
use presenting_core::ports::Backend;
use slint::{ComponentHandle, SharedString};

use super::service_menu::{submenu_check, submenu_item, with_submenu};
use super::{Studio, media, presentations, songs};
use crate::generated::{UiContextMenuItem, UiSubmenuItem};
use crate::state::control::ControlState;
use crate::{ControlWindow, NameDialog};

/// Submenu ids: this and the collection's name, or `NEW`.
const TOGGLE: &str = "collection:";
const NEW: &str = "collection-new";

/// What a name is for.
pub(super) enum Target {
  /// Add this song to it.
  Song(SongSummary),
  /// Add this deck to it.
  Deck(PresentationSummary),
  /// Show it, still empty, in the Presentations sidebar.
  DeckSidebar,
  /// Create it in the media library.
  Media,
  /// Create a service plan.
  NewPlan,
  /// Rename the open service plan, which has this name.
  RenamePlan(String),
}

/// What a click in the submenu asks for.
pub(super) enum Choice<'a> {
  Toggle(&'a str),
  New,
}

thread_local! {
  /// One Control window per UI thread; `wire` resets it.
  static ASKED: RefCell<Option<Target>> = const { RefCell::new(None) };
}

/// `item` with one tick row per collection and, `with_new`, a last row that creates one.
pub(super) fn submenu<'a>(
  item: UiContextMenuItem,
  names: impl Iterator<Item = &'a str>,
  is_in: impl Fn(&str) -> bool,
  with_new: bool,
) -> UiContextMenuItem {
  let mut rows: Vec<UiSubmenuItem> = names
    .map(|name| submenu_check(format!("{TOGGLE}{name}"), name, is_in(name)))
    .collect();
  if with_new {
    rows.push(UiSubmenuItem {
      separator_above: !rows.is_empty(),
      ..submenu_item(NEW.to_string(), "New Collection\u{2026}")
    });
  }
  with_submenu(item, rows)
}

/// The submenu row behind menu id `id`, if it is one.
pub(super) fn choice(id: &str) -> Option<Choice<'_>> {
  if id == NEW {
    return Some(Choice::New);
  }
  id.strip_prefix(TOGGLE).map(Choice::Toggle)
}

/// Whether `names` holds `name`, ignoring case.
pub(super) fn has(names: &[String], name: &str) -> bool {
  let key = name.to_lowercase();
  names.iter().any(|item| item.to_lowercase() == key)
}

/// `names` without `name`, ignoring case.
pub(super) fn without(names: &[String], name: &str) -> Vec<String> {
  let key = name.to_lowercase();
  let kept = names.iter().filter(|item| item.to_lowercase() != key);
  kept.cloned().collect()
}

/// `names` and `name`, once.
pub(super) fn with(names: &[String], name: &str) -> Vec<String> {
  let mut next = names.to_vec();
  if !next.iter().any(|item| item == name) {
    next.push(name.to_string());
  }
  next
}

/// Open the dialog at the next redraw.
pub(super) fn ask(target: Target) {
  ASKED.set(Some(target));
}

fn create(state: &mut ControlState, be: &dyn Backend, target: Target, name: &str) {
  match target {
    Target::Song(song) => songs::set_in_collection(state, be, &song, name, true),
    Target::Deck(deck) => presentations::set_in_collection(state, be, &deck, name, true),
    Target::DeckSidebar => presentations::add_sidebar_collection(name),
    Target::Media => media::create_collection(state, be, name),
    Target::NewPlan => {
      state.create_playlist(be, name, &[]);
    }
    Target::RenamePlan(_) => state.rename_playlist(be, name),
  }
}

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  ASKED.take();
  let dialog = window.global::<NameDialog>();
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_confirmed(move |name| {
    let name = js_trim(&name).to_string();
    if name.is_empty() {
      return;
    }
    st.dispatch(move |state, be| {
      if let Some(target) = ASKED.take() {
        create(state, be, target, &name);
      }
    });
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys();
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_cancelled(move || {
    ASKED.take();
    st.dispatch(|_, _| {});
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys();
    }
  });
}

/// Title, description, field label, placeholder and button of the dialog.
fn texts(target: &Target) -> [String; 5] {
  match target {
    Target::Song(song) => [
      "New Collection".to_string(),
      format!("Add \"{}\" to a new collection.", song.title),
      String::new(),
      "Collection name".to_string(),
      "Create".to_string(),
    ],
    Target::Deck(_) | Target::DeckSidebar => [
      "New Presentation Collection",
      "",
      "Collection Name",
      "e.g. Sermons, Announcements",
      "Add Collection",
    ]
    .map(str::to_string),
    Target::Media => [
      "New Media Playlist",
      "Group media items without copying files on disk.",
      "Playlist Name",
      "e.g. Easter Loops",
      "Create",
    ]
    .map(str::to_string),
    Target::NewPlan => [
      "New Service Plan",
      "Saved as a portable playlist file under playlists/.",
      "Service Title",
      "Sunday Morning Service",
      "Create Service",
    ]
    .map(str::to_string),
    Target::RenamePlan(_) => [
      "Rename Service Plan",
      "Rename is saved cleanly and can be undone with Ctrl+Z.",
      "Service Name",
      "",
      "Rename",
    ]
    .map(str::to_string),
  }
}

/// Show or hide the dialog.
pub(super) fn refresh(window: &ControlWindow) {
  let dialog = window.global::<NameDialog>();
  ASKED.with_borrow(|asked| {
    if let Some(target) = asked.as_ref().filter(|_| !dialog.get_open()) {
      let [title, description, label, placeholder, confirm] = texts(target);
      dialog.set_title(title.into());
      dialog.set_description(description.into());
      dialog.set_label(label.into());
      dialog.set_placeholder(placeholder.into());
      dialog.set_confirm_label(confirm.into());
      dialog.set_text(match target {
        Target::NewPlan => "Sunday Morning Service".into(),
        Target::RenamePlan(name) => name.into(),
        _ => SharedString::new(),
      });
    }
    dialog.set_open(asked.is_some());
  });
}
