//! ui::bind::presentations -- Presentations tab of the bottom bin on `ControlState` (React
//! `PresentationsTab.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: card, tag and sidebar indexes refer to what `refresh` showed last.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::content::PresentationSummary;
use presenting_core::lock::parse_iso_millis;
use presenting_core::ports::Backend;
use presenting_core::presentations::{
  PresentationFilterInput, collect_presentation_collections, collect_presentation_tags,
  filter_presentations,
};
use presenting_core::search::SearchItemKind;
use slint::{Color, ComponentHandle, SharedString};

use super::collections::{Choice, Target};
use super::service_menu::{icon, menu_item, menu_separator};
use super::{RowMenu, Studio, collections, sync_rows};
use crate::filters::format_last_used;
use crate::generated::{DeckCardData, UiContextMenuItem};
use crate::state::control::ControlState;
use crate::{ControlWindow, DeckExtra, PresBridge, SideRow};

/// Thumbnail gradients (React `CARD_GRADIENTS`) as `0xRRGGBB` pairs.
const GRADIENTS: [(u32, u32); 5] = [
  (0x17274D, 0x0E172E),
  (0x4B3314, 0x1F150B),
  (0x4A192D, 0x1F0B14),
  (0x133B34, 0x0A1D1B),
  (0x321C4A, 0x160D24),
];

/// The tab's own state (React `useState`) and what it shows.
#[derive(Default)]
struct View {
  collection: Option<String>,
  tag: Option<String>,
  search: String,
  matched: Option<Vec<String>>,
  collections: Vec<String>,
  added: Vec<String>, // collections made with "+ Collection"
  tags: Vec<String>,
  shown: Vec<PresentationSummary>,
  delete: Option<PresentationSummary>,
}

thread_local! {
  /// One Control window per UI thread; `wire` resets it.
  static VIEW: RefCell<View> = RefCell::default();
}

pub(super) const MENU: RowMenu = RowMenu {
  kind: "presentation",
  items: menu_items,
  run: run_menu_item,
};

/// The deck of a shown card.
fn row(index: i32) -> Option<PresentationSummary> {
  let index = usize::try_from(index).ok()?;
  VIEW.with_borrow(|view| view.shown.get(index).cloned())
}

fn corrupt(deck: &PresentationSummary) -> bool {
  deck.corrupt == Some(true)
}

/// The name a sidebar or tag row toggles; row 0 is "All".
fn name_at(names: &[String], index: i32, current: Option<&String>) -> Option<String> {
  let index = usize::try_from(index - 1).ok()?;
  names
    .get(index)
    .filter(|name| Some(*name) != current)
    .cloned()
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  VIEW.take();
  let bridge = window.global::<PresBridge>();
  let st = Rc::clone(studio);
  bridge.on_sidebar_clicked(move |index| {
    VIEW.with_borrow_mut(|view| {
      view.collection = name_at(&view.collections, index, view.collection.as_ref());
    });
    st.dispatch(|_, _| {});
  });
  let st = Rc::clone(studio);
  bridge.on_new_collection_clicked(move || {
    st.dispatch(|_, _| collections::ask(Target::DeckSidebar));
  });
  let st = Rc::clone(studio);
  bridge.on_tag_clicked(move |index| {
    VIEW.with_borrow_mut(|view| view.tag = name_at(&view.tags, index, view.tag.as_ref()));
    st.dispatch(|_, _| {});
  });
  let st = Rc::clone(studio);
  bridge.on_search_edited(move |query| {
    st.dispatch(move |_, be| search(be, query.into()));
  });
  for double in [false, true] {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    let click = move |index| {
      if let Some(deck) = row(index).filter(|deck| !corrupt(deck)) {
        st.dispatch(move |state, be| state.select_presentation(be, &deck.slug, double));
      }
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys();
      }
    };
    if double {
      bridge.on_deck_double_clicked(click);
    } else {
      bridge.on_deck_clicked(click);
    }
  }
  let st = Rc::clone(studio);
  bridge.on_add_clicked(move |index| {
    if let Some(deck) = row(index).filter(|deck| !corrupt(deck)) {
      st.dispatch(move |state, be| {
        state.add_presentation_to_service(be, &deck, None);
      });
    }
  });
  let st = Rc::clone(studio);
  bridge.on_empty_clicked(move || st.dispatch(|state, _| state.open_new_presentation_modal()));
  let st = Rc::clone(studio);
  bridge.on_new_clicked(move || st.dispatch(|state, _| state.open_new_presentation_modal()));
  let st = Rc::clone(studio);
  bridge.on_quick_slide_clicked(move || st.dispatch(|state, _| state.open_quick_slide_modal()));
  let st = Rc::clone(studio);
  bridge.on_delete_confirmed(move || {
    st.dispatch(|state, be| {
      if let Some(deck) = VIEW.with_borrow_mut(|view| view.delete.take()) {
        state.delete_presentation(be, &deck.slug);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_delete_cancelled(move || {
    VIEW.with_borrow_mut(|view| view.delete = None);
    st.dispatch(|_, _| {});
  });
}

fn search(be: &dyn Backend, query: String) {
  let trimmed = query.trim();
  let matched = (!trimmed.is_empty())
    .then(|| {
      be.search_library(trimmed, Some(SearchItemKind::Presentation))
        .ok()
    })
    .flatten()
    .map(|found| found.presentation_slugs);
  VIEW.with_borrow_mut(|view| {
    view.matched = matched;
    view.search = query;
  });
}

/// Put `deck` in or out of `collection`.
pub(super) fn set_in_collection(
  state: &mut ControlState,
  be: &dyn Backend,
  deck: &PresentationSummary,
  collection: &str,
  is_in: bool,
) {
  let next = if is_in {
    collections::with(&deck.collections, collection)
  } else {
    collections::without(&deck.collections, collection)
  };
  state.set_presentation_collections(be, &deck.slug, &next);
}

/// Show the still empty collection `name` in the sidebar and open it. It is saved with its first deck.
pub(super) fn add_sidebar_collection(name: &str) {
  VIEW.with_borrow_mut(|view| {
    if !collections::has(&view.added, name) {
      view.added.push(name.to_string());
    }
    view.collection = Some(name.to_string());
  });
}

fn menu_items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(deck) = row(index) else {
    return Vec::new();
  };
  let off = corrupt(&deck);
  let read_only = state.library_lock.read_only;
  let names = VIEW.with_borrow(|view| view.collections.clone());
  let entry = |id, label, icon: &[u8], disabled| UiContextMenuItem {
    disabled,
    ..menu_item(id, label, icon)
  };
  vec![
    entry("present", "Present", icon!("player-play"), off),
    entry("service", "Add to Service", icon!("plus"), off),
    entry("editor", "Open in Slide Editor", icon!("edit"), off),
    collections::submenu(
      entry(
        "collections",
        "Collections",
        icon!("folder"),
        off || read_only,
      ),
      names.iter().map(String::as_str),
      |name| collections::has(&deck.collections, name),
      true,
    ),
    entry("duplicate", "Duplicate", icon!("copy"), off || read_only),
    menu_item("reveal", "Reveal in File Manager", icon!("folder")),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      disabled: read_only,
      ..menu_item("delete", "Delete\u{2026}", icon!("trash"))
    },
  ]
}

fn run_menu_item(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(deck) = row(index) else {
    return;
  };
  match collections::choice(id) {
    Some(Choice::New) => return collections::ask(Target::Deck(deck)),
    Some(Choice::Toggle(name)) => {
      let is_in = collections::has(&deck.collections, name);
      return set_in_collection(state, be, &deck, name, !is_in);
    }
    None => {}
  }
  match id {
    "present" => state.select_presentation(be, &deck.slug, true),
    "service" => {
      state.add_presentation_to_service(be, &deck, None);
    }
    "editor" => state.open_slide_editor(be, Some(&deck.slug), None),
    "duplicate" => state.duplicate_presentation(be, &deck.slug),
    "reveal" => state.reveal_presentation(be, &deck.slug),
    "delete" if state.settings.library.confirm_on_delete => {
      VIEW.with_borrow_mut(|view| view.delete = Some(deck));
    }
    "delete" => state.delete_presentation(be, &deck.slug),
    _ => {}
  }
}

/// React `pickDeckGradient`: the same colours for the same slug.
fn gradient(slug: &str) -> (Color, Color) {
  let hash = slug.encode_utf16().fold(0_u32, |hash, unit| {
    hash.wrapping_mul(31).wrapping_add(u32::from(unit))
  });
  let (a, b) = GRADIENTS[hash as usize % GRADIENTS.len()];
  let color = |rgb: u32| Color::from_argb_encoded(0xFF00_0000 | rgb);
  (color(a), color(b))
}

fn or_dash(text: String) -> SharedString {
  if text.is_empty() {
    "\u{2014}".into()
  } else {
    text.into()
  }
}

fn line(deck: &PresentationSummary, index: usize) -> Option<&str> {
  let lines = deck.preview_lines.as_ref()?;
  lines.get(index).map(String::as_str)
}

fn card(state: &ControlState, deck: &PresentationSummary) -> (DeckCardData, DeckExtra) {
  let id = format!("presentation:{}", deck.slug);
  let updated = parse_iso_millis(&deck.updated_at);
  let slides = match deck.slide_count {
    _ if corrupt(deck) => "Corrupt".to_string(),
    1 => "1 slide".to_string(),
    count => format!("{count} slides"),
  };
  let footer: Vec<&str> = [deck.collections.first(), deck.tags.first()]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .filter(|part| !part.is_empty())
    .collect();
  let (bg_color_a, bg_color_b) = gradient(&deck.slug);
  let data = DeckCardData {
    slug: deck.slug.as_str().into(),
    title: deck.title.as_str().into(),
    collection: or_dash(deck.collections.join(", ")),
    tags: or_dash(deck.tags.join(" \u{b7} ")),
    slides_count: slides.into(),
    updated: format_last_used(updated, state.now_ms, state.utc_offset_minutes).into(),
    subtitle: line(deck, 1).unwrap_or("").into(),
    is_live: state.live_slide.as_ref().is_some_and(|l| l.deck_id == id),
    bg_color_a,
    bg_color_b,
  };
  let extra = DeckExtra {
    heading: line(deck, 0).unwrap_or(&deck.title).into(),
    footer: if footer.is_empty() {
      "Deck".into()
    } else {
      footer.join(" \u{b7} ").into()
    },
    count: if corrupt(deck) {
      SharedString::new()
    } else {
      deck.slide_count.to_string().into()
    },
  };
  (data, extra)
}

/// Sidebar, tag chips and the collection and tag names behind them.
fn refresh_filters(bridge: &PresBridge, state: &ControlState, view: &mut View) {
  let side = |label: &str, count: usize, selected: bool| SideRow {
    label: label.into(),
    count: count.to_string().into(),
    selected,
    warn: false,
  };
  let mut rows = vec![side(
    "All Decks",
    state.presentations.len(),
    view.collection.is_none(),
  )];
  view.collections.clear();
  for entry in collect_presentation_collections(&state.presentations) {
    let selected = view.collection.as_ref() == Some(&entry.name);
    rows.push(side(&entry.name, entry.count, selected));
    view.collections.push(entry.name);
  }
  for name in &view.added {
    if !collections::has(&view.collections, name) {
      rows.push(side(name, 0, view.collection.as_ref() == Some(name)));
      view.collections.push(name.clone());
    }
  }
  if let Some(model) = sync_rows(&bridge.get_sidebar(), rows) {
    bridge.set_sidebar(model);
  }
  view.tags = collect_presentation_tags(&state.presentations);
  let labels: Vec<SharedString> = std::iter::once("All")
    .chain(view.tags.iter().map(String::as_str))
    .map(Into::into)
    .collect();
  if let Some(model) = sync_rows(&bridge.get_tags(), labels) {
    bridge.set_tags(model);
  }
  let selected = view.tag.as_ref().map_or(Some(0), |tag| {
    let found = view.tags.iter().position(|name| name == tag);
    found.map(|index| index + 1)
  });
  bridge.set_selected_tag(selected.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
}

/// Copy the state to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<PresBridge>();
  VIEW.with_borrow_mut(|view| {
    refresh_filters(&bridge, state, view);
    bridge.set_total(i32::try_from(state.presentations.len()).unwrap_or(i32::MAX));
    bridge.set_read_only(state.library_lock.read_only);
    view.shown = filter_presentations(
      &state.presentations,
      &PresentationFilterInput {
        collection: view.collection.clone(),
        tag: view.tag.clone(),
        search: view.search.clone(),
        matched_slugs: view.matched.clone(),
      },
    );
    let (decks, extra): (Vec<_>, Vec<_>) = view.shown.iter().map(|deck| card(state, deck)).unzip();
    if let Some(model) = sync_rows(&window.get_decks(), decks) {
      window.set_decks(model);
    }
    if let Some(model) = sync_rows(&bridge.get_extra(), extra) {
      bridge.set_extra(model);
    }
    let active = state.active_presentation_slug.as_ref();
    let selected = view.shown.iter().position(|deck| {
      let id = format!("presentation:{}", deck.slug);
      Some(&deck.slug) == active && state.live_slide.as_ref().is_none_or(|l| l.deck_id != id)
    });
    bridge.set_selected(selected.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
    let (title, text, action) = if state.presentations.is_empty() {
      (
        "No presentations yet",
        "Create sermon, announcement, or liturgy decks, or fire an instant Quick Slide \
         (Ctrl+Shift+T).",
        if state.library_lock.read_only {
          ""
        } else {
          "+ New Presentation"
        },
      )
    } else {
      (
        "No presentations match this filter",
        "Try clearing the search query or selected collection/tag.",
        "",
      )
    };
    bridge.set_empty_title(title.into());
    bridge.set_empty_text(text.into());
    bridge.set_empty_action(action.into());
    let delete = view.delete.as_ref().map(|deck| {
      format!(
        "Permanently delete \"{}\" from the presentations folder?\n\n\
         This removes the deck folder from disk.",
        deck.title
      )
    });
    bridge.set_delete_text(delete.unwrap_or_default().into());
  });
}
