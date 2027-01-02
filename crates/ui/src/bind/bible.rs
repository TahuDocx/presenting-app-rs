//! ui::bind::bible -- Bible tab: translation, book, chapter and verse pickers, reference lookup,
//! present, add to service and the verse menu (React `BibleTab.tsx`); text search and import (M16).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: what the tab shows is view state (React `useState`): it lives in `VIEW`, not in
//! `ControlState`, and every change goes through `Studio::dispatch` so the tab is redrawn.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::bible::{BibleBook, BibleSearchResult, BibleTranslationInfo, BibleVerse};
use presenting_core::error::{AppErrorCode, AppResult};
use presenting_core::js_text::js_trim;
use presenting_core::ports::Backend;
use presenting_core::scripture::{format_copy_passage_text, format_verse_range_ref};
use slint::{ComponentHandle, SharedString};

use super::service_menu::{icon, menu_item, menu_separator, submenu_radio, with_submenu};
use super::{RowMenu, Studio, sync_rows};
use crate::generated::{BibleVerseData, UiContextMenuItem};
use crate::state::control::{BibleDisplayPatch, ControlState};
use crate::state::toasts::ToastTone;
use crate::{BibleBridge, BibleHitData, ControlWindow};

thread_local! {
  /// Thread-local because a row menu only gets `ControlState`; the window lives on the UI thread.
  static VIEW: RefCell<View> = RefCell::default();
}

/// Answer of a text search, shown in place of the book, chapter and verse columns.
struct Found {
  query: String,
  result: BibleSearchResult,
  selected: usize,
}

/// React `useState` of `BibleTab`.
#[derive(Default)]
struct View {
  loaded: bool,
  translations: Vec<BibleTranslationInfo>,
  translation: String,
  books: Vec<BibleBook>,
  book_id: u32,
  chapter: u32,
  verses: Vec<BibleVerse>,
  anchor: Option<u32>,
  range: Option<(u32, u32)>,
  last_lookup: Option<String>,
  found: Option<Found>,
  /// New text for the reference field; the field is not written while this is `None`.
  input: Option<String>,
  /// Text waiting to go to the clipboard.
  copy: Option<String>,
}

impl View {
  /// The React component mounting: read the translations and show the first one.
  fn open(&mut self, state: &mut ControlState, be: &dyn Backend) {
    *self = Self {
      book_id: 1,
      chapter: 1,
      input: Some(String::new()),
      ..Self::default()
    };
    let result = be.list_bible_translations();
    self.loaded = true;
    match result {
      Ok(list) => self.translations = list,
      Err(err) => {
        let title = Some("Failed to load Bible translations");
        state.toasts.report_app_error(be, &err, title, state.now_ms);
      }
    }
    if let Some(first) = self.translations.first() {
      let id = first.id.clone();
      self.switch(state, be, &id);
    }
  }

  /// Show another translation, staying on the looked-up reference or on the same book and chapter.
  fn switch(&mut self, state: &mut ControlState, be: &dyn Backend, id: &str) {
    self.translation = id.to_string();
    match be.get_bible_books(id) {
      Ok(books) => self.books = books,
      Err(err) => {
        let title = Some("Failed to load Bible books");
        state.toasts.report_app_error(be, &err, title, state.now_ms);
        return;
      }
    }
    // An open search goes on in the new translation.
    if let Some(found) = self.found.take()
      && matches!(self.search(state, be, &found.query), Ok(true))
    {
      return;
    }
    if let Some(query) = self.last_lookup.clone()
      && let Ok(found) = be.lookup_bible_reference(id, &query)
    {
      self.book_id = found.reference.book_id;
      self.chapter = found.reference.chapter;
      let range = span(&found.verses, found.reference.verse_start);
      self.load(state, be, Some(range));
      return;
    }
    let Some(book) = self.book() else {
      self.verses.clear();
      return;
    };
    (self.book_id, self.chapter) = (book.id, self.chapter.min(book.chapter_count));
    self.load(state, be, None);
  }

  /// Read the chapter. With `keep` that range is selected and the field stays; without it the
  /// first verse is selected and the field names it.
  fn load(&mut self, state: &mut ControlState, be: &dyn Backend, keep: Option<(u32, u32)>) {
    match be.get_bible_chapter(&self.translation, self.book_id, self.chapter) {
      Ok(verses) => self.verses = verses,
      Err(err) => {
        let title = Some("Failed to load Bible chapter");
        state.toasts.report_app_error(be, &err, title, state.now_ms);
        return;
      }
    }
    let Some(first) = self.verses.first().map(|verse| verse.verse) else {
      (self.anchor, self.range) = (None, None);
      return;
    };
    let (start, end) = keep.unwrap_or((first, first));
    (self.anchor, self.range) = (Some(start), Some((start, end)));
    if keep.is_none() {
      self.input = Some(format_verse_range_ref(&self.selected(), None));
    }
  }

  fn choose_book(&mut self, state: &mut ControlState, be: &dyn Backend, index: usize) {
    if let Some(id) = self.books.get(index).map(|book| book.id) {
      (self.found, self.last_lookup) = (None, None);
      (self.book_id, self.chapter) = (id, 1);
      self.load(state, be, None);
    }
  }

  fn choose_chapter(&mut self, state: &mut ControlState, be: &dyn Backend, chapter: u32) {
    (self.found, self.last_lookup) = (None, None);
    self.chapter = chapter;
    self.load(state, be, None);
  }

  /// Click selects one verse; Shift+click selects from the anchor to it.
  fn choose_verse(&mut self, index: usize, shift: bool) {
    let Some(verse) = self.verses.get(index).map(|verse| verse.verse) else {
      return;
    };
    self.last_lookup = None;
    match self.anchor {
      Some(anchor) if shift => self.range = Some((anchor.min(verse), anchor.max(verse))),
      _ => (self.anchor, self.range) = (Some(verse), Some((verse, verse))),
    }
    self.input = Some(format_verse_range_ref(&self.selected(), None));
  }

  /// Show the verses with the words of `query` and select the closest one; `false` when there are none.
  fn search(&mut self, state: &mut ControlState, be: &dyn Backend, query: &str) -> AppResult<bool> {
    let result = be.search_bible(&self.translation, query)?;
    if result.verses.is_empty() {
      return Ok(false);
    }
    self.found = Some(Found {
      query: query.to_string(),
      result,
      selected: 0,
    });
    self.choose_result(state, be, 0);
    Ok(true)
  }

  /// Select a found verse; its chapter is there when the search is closed.
  fn choose_result(&mut self, state: &mut ControlState, be: &dyn Backend, index: usize) {
    let Some(found) = &mut self.found else {
      return;
    };
    let Some(verse) = found.result.verses.get(index) else {
      return;
    };
    found.selected = index;
    self.last_lookup = Some(format_verse_range_ref(std::slice::from_ref(verse), None));
    (self.book_id, self.chapter) = (verse.book_id, verse.chapter);
    let range = (verse.verse, verse.verse);
    self.load(state, be, Some(range));
  }

  fn close_search(&mut self) {
    if self.found.take().is_some() {
      self.input = Some(format_verse_range_ref(&self.selected(), None));
    }
  }

  /// Read the translations again and show the new one.
  fn show_imported(&mut self, state: &mut ControlState, be: &dyn Backend, id: &str) {
    match be.list_bible_translations() {
      Ok(list) => self.translations = list,
      Err(err) => {
        let title = Some("Failed to load Bible translations");
        state.toasts.report_app_error(be, &err, title, state.now_ms);
        return;
      }
    }
    self.switch(state, be, id);
  }

  /// Enter in the reference field: go to the reference, or search when it is none.
  fn lookup(&mut self, state: &mut ControlState, be: &dyn Backend, typed: &str) {
    let query = js_trim(typed);
    if query.is_empty() || self.translation.is_empty() {
      return;
    }
    match be.lookup_bible_reference(&self.translation, query) {
      Ok(found) => {
        let reference = found.reference;
        self.found = None;
        self.last_lookup = Some(reference.normalized_ref.clone());
        self.input = Some(reference.normalized_ref);
        (self.book_id, self.chapter) = (reference.book_id, reference.chapter);
        let range = span(&found.verses, reference.verse_start);
        self.load(state, be, Some(range));
      }
      Err(err) => {
        let is_found = if err.code == AppErrorCode::NotFound {
          self.search(state, be, query)
        } else {
          Ok(false)
        };
        let detail = match is_found {
          Ok(true) => return,
          Ok(false) if err.code == AppErrorCode::NotFound => {
            format!("{} No verse has these words.", err.message)
          }
          Ok(false) => err.message,
          Err(err) => err.message,
        };
        let toasts = &mut state.toasts;
        toasts.push_toast(ToastTone::Warning, "Scripture lookup failed", Some(&detail));
      }
    }
  }

  fn book(&self) -> Option<&BibleBook> {
    let found = self.books.iter().find(|book| book.id == self.book_id);
    found.or_else(|| self.books.first())
  }

  fn abbreviation(&self) -> String {
    let found = self.translations.iter().find(|t| t.id == self.translation);
    found.or_else(|| self.translations.first()).map_or_else(
      || self.translation.to_uppercase(),
      |t| t.abbreviation.clone(),
    )
  }

  /// The translations offered as chips.
  fn others(&self) -> impl Iterator<Item = &BibleTranslationInfo> {
    self
      .translations
      .iter()
      .filter(|t| t.id != self.translation)
  }

  fn is_selected(&self, verse: u32) -> bool {
    self
      .range
      .is_some_and(|(low, high)| (low..=high).contains(&verse))
  }

  fn selected(&self) -> Vec<BibleVerse> {
    let chosen = self.verses.iter().filter(|v| self.is_selected(v.verse));
    chosen.cloned().collect()
  }

  /// The verses a menu or double click on row `index` acts on (-1: the preview).
  fn targets(&self, index: i32) -> Vec<BibleVerse> {
    let row = usize::try_from(index).ok().and_then(|i| self.verses.get(i));
    match row {
      Some(verse) if !self.is_selected(verse.verse) => vec![verse.clone()],
      _ => self.selected(),
    }
  }

  fn present(&self, state: &mut ControlState, be: &dyn Backend, verses: &[BibleVerse]) {
    state.present_bible_verses(be, verses, &self.translation, &self.abbreviation(), true);
  }
}

/// First and last verse of a lookup answer, or `start` when it has none.
fn span(verses: &[BibleVerse], start: u32) -> (u32, u32) {
  let first = verses.first().map_or(start, |verse| verse.verse);
  let last = verses.last().map_or(start, |verse| verse.verse);
  (first, last)
}

/// One action on the view, then a redraw.
fn act(studio: &Studio, action: impl FnOnce(&mut View, &mut ControlState, &dyn Backend) + 'static) {
  studio.dispatch(move |state, be| VIEW.with_borrow_mut(|view| action(view, state, be)));
}

fn row(index: i32) -> usize {
  usize::try_from(index).unwrap_or(usize::MAX)
}

/// Put verse row `index` in the service plan, or the whole selection when the row is part of it.
pub(super) fn add_row_to_service(
  state: &mut ControlState,
  be: &dyn Backend,
  index: i32,
  insert: Option<usize>,
) {
  VIEW.with_borrow(|view| {
    let translation = Some(view.translation.as_str()).filter(|id| !id.is_empty());
    let verses = view.targets(index);
    state.queue_bible_to_service(be, &verses, &view.abbreviation(), translation, insert);
  });
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  VIEW.take(); // a new window starts with an empty tab
  let bridge = window.global::<BibleBridge>();
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_opened(move || {
    // The tab is built before the window reports its new tab: save that first, or the redraw
    // below would go back to the old one.
    if let Some(window) = weak.upgrade() {
      window.invoke_layout_changed();
    }
    act(&st, View::open);
  });
  let st = Rc::clone(studio);
  bridge.on_translation_chosen(move |index| {
    act(&st, move |view, state, be| {
      if let Some(id) = view.translations.get(row(index)).map(|t| t.id.clone()) {
        view.switch(state, be, &id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_chip_clicked(move |index| {
    act(&st, move |view, state, be| {
      let id = view.others().nth(row(index)).map(|t| t.id.clone());
      if let Some(id) = id {
        view.switch(state, be, &id);
      }
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_lookup(move || {
    if let Some(window) = weak.upgrade() {
      let typed = window.global::<BibleBridge>().get_ref_input();
      act(&st, move |view, state, be| view.lookup(state, be, &typed));
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_book_clicked(move |index| {
    focus_keys(&weak);
    act(&st, move |view, state, be| {
      view.choose_book(state, be, row(index))
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_chapter_clicked(move |index| {
    focus_keys(&weak);
    let chapter = u32::try_from(index + 1).unwrap_or(1);
    act(&st, move |view, state, be| {
      view.choose_chapter(state, be, chapter)
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_verse_clicked(move |index, shift| {
    focus_keys(&weak);
    act(&st, move |view, _, _| view.choose_verse(row(index), shift));
  });
  let st = Rc::clone(studio);
  bridge.on_verse_double_clicked(move |index| {
    act(&st, move |view, state, be| {
      view.present(state, be, &view.targets(index))
    });
  });
  let st = Rc::clone(studio);
  bridge.on_present_clicked(move || {
    act(&st, |view, state, be| {
      view.present(state, be, &view.selected())
    });
  });
  let st = Rc::clone(studio);
  bridge.on_add_to_service_clicked(move || {
    act(&st, |view, state, be| {
      state.queue_bible_to_service(be, &view.selected(), &view.abbreviation(), None, None);
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_result_clicked(move |index| {
    focus_keys(&weak);
    act(&st, move |view, state, be| {
      view.choose_result(state, be, row(index))
    });
  });
  let st = Rc::clone(studio);
  bridge.on_result_double_clicked(move |index| {
    act(&st, move |view, state, be| {
      view.choose_result(state, be, row(index));
      view.present(state, be, &view.selected());
    });
  });
  let st = Rc::clone(studio);
  bridge.on_results_closed(move || act(&st, |view, _, _| view.close_search()));
  let st = Rc::clone(studio);
  bridge.on_import_clicked(move || import(&st));
  let st = Rc::clone(studio);
  bridge.on_per_slide_chosen(move |index| {
    let count = u32::try_from(index + 1).ok();
    st.dispatch(move |state, be| set_verses_per_slide(state, be, count));
  });
  let st = Rc::clone(studio);
  bridge.on_show_numbers_toggled(move |on| {
    let patch = BibleDisplayPatch {
      show_verse_numbers: Some(on),
      ..BibleDisplayPatch::default()
    };
    st.dispatch(move |state, be| state.set_bible_display_settings(be, &patch));
  });
}

/// Ask for a Bible file and install it on a worker thread.
fn import(studio: &Rc<Studio>) {
  let st = Rc::clone(studio);
  studio.dispatch(move |state, be| {
    if state.library_lock.read_only || state.bible_import.is_some() {
      return;
    }
    let file = match be.pick_bible_file() {
      Ok(Some(file)) => file,
      Ok(None) => return,
      Err(err) => {
        let title = Some("Failed to choose a Bible file");
        state.toasts.report_app_error(be, &err, title, state.now_ms);
        return;
      }
    };
    if !state.begin_bible_import() {
      return;
    }
    st.background(
      move |be| be.import_bible_xml(&file),
      |state, be, result| {
        if let Some(id) = state.finish_bible_import(be, result) {
          VIEW.with_borrow_mut(|view| view.show_imported(state, be, &id));
        }
      },
    );
  });
}

/// Give the keyboard back to the shortcuts.
fn focus_keys(window: &slint::Weak<ControlWindow>) {
  if let Some(window) = window.upgrade() {
    window.invoke_focus_keys();
  }
}

/// Copy the view and the display settings to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  VIEW.with_borrow_mut(|view| show(window, state, view));
}

fn show(window: &ControlWindow, state: &ControlState, view: &mut View) {
  let bridge = window.global::<BibleBridge>();
  let names = view.translations.iter().map(|t| &t.abbreviation);
  if let Some(model) = sync_rows(&bridge.get_translations(), texts(names)) {
    bridge.set_translations(model);
  }
  let chips = view.others().map(|t| &t.abbreviation);
  if let Some(model) = sync_rows(&bridge.get_chips(), texts(chips)) {
    bridge.set_chips(model);
  }
  let books = view.books.iter().map(|book| &book.name);
  if let Some(model) = sync_rows(&bridge.get_books(), texts(books)) {
    bridge.set_books(model);
  }
  let rows = view.verses.iter().map(|verse| BibleVerseData {
    verse_num: int(verse.verse as usize),
    text: verse.text.as_str().into(),
    is_selected: view.is_selected(verse.verse),
  });
  let current = window.get_bible_verses();
  if let Some(model) = sync_rows(&current, rows.collect()) {
    window.set_bible_verses(model);
  }

  let translation = view
    .translations
    .iter()
    .position(|t| t.id == view.translation);
  bridge.set_translation_index(translation.map_or(0, int));
  let book = view.books.iter().position(|book| book.id == view.book_id);
  bridge.set_book_index(book.map_or(-1, int));
  bridge.set_chapter_count(int(
    view.book().map_or(0, |book| book.chapter_count) as usize
  ));
  bridge.set_chapter_index(int(view.chapter as usize) - 1);
  let selected = view.selected();
  let first = view.verses.iter().position(|v| view.is_selected(v.verse));
  bridge.set_verse_first(first.map_or(-1, int));
  bridge.set_verse_count(int(selected.len()));
  let heading = format_verse_range_ref(&selected, Some(&view.abbreviation()));
  bridge.set_preview_ref(heading.into());
  bridge.set_can_present(!selected.is_empty());
  bridge.set_empty(view.loaded && view.translations.is_empty());

  show_found(&bridge, view.found.as_ref());
  bridge.set_read_only(state.library_lock.read_only);
  bridge.set_import_percent(state.bible_import.map_or(-1, i32::from));

  let library = &state.settings.library;
  bridge.set_per_slide_index(int(library.verses_per_slide as usize) - 1);
  bridge.set_show_numbers(library.show_verse_numbers);
  if let Some(input) = view.input.take() {
    bridge.set_ref_input(input.into());
  }
  if let Some(copy) = view.copy.take() {
    bridge.set_copy_text(copy.into());
    bridge.set_copy_count(bridge.get_copy_count() + 1);
  }
}

fn show_found(bridge: &BibleBridge, found: Option<&Found>) {
  bridge.set_searching(found.is_some());
  let verses = found.map_or(&[][..], |found| &found.result.verses);
  let rows = verses.iter().map(|verse| BibleHitData {
    reference: format_verse_range_ref(std::slice::from_ref(verse), None).into(),
    text: verse.text.as_str().into(),
  });
  if let Some(model) = sync_rows(&bridge.get_results(), rows.collect()) {
    bridge.set_results(model);
  }
  let Some(found) = found else {
    return;
  };
  let (total, shown) = (found.result.total, verses.len());
  let count = match total {
    1 => "1 verse".to_string(),
    _ if total as usize > shown => format!("Best {shown} of {total} verses"),
    _ => format!("{total} verses"),
  };
  bridge.set_result_heading(format!("{count} with \u{201c}{}\u{201d}", found.query).into());
  bridge.set_result_index(int(found.selected));
}

fn texts<'a>(names: impl Iterator<Item = &'a String>) -> Vec<SharedString> {
  names.map(SharedString::from).collect()
}

fn int(value: usize) -> i32 {
  i32::try_from(value).unwrap_or(i32::MAX)
}

/// Submenu ids: this, then the number of verses.
const PER_SLIDE: &str = "verses-per-slide:";

/// The menu of a verse row or of the preview (-1).
pub(super) const MENU: RowMenu = RowMenu {
  kind: "bible",
  items,
  run,
};

/// Save how many verses go on one slide.
fn set_verses_per_slide(state: &mut ControlState, be: &dyn Backend, count: Option<u32>) {
  let patch = BibleDisplayPatch {
    verses_per_slide: count,
    ..BibleDisplayPatch::default()
  };
  state.set_bible_display_settings(be, &patch);
}

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let per_slide = (1..=5).map(|count| {
    let noun = if count == 1 { "verse" } else { "verses" };
    let chosen = state.settings.library.verses_per_slide == count;
    submenu_radio(
      format!("{PER_SLIDE}{count}"),
      &format!("{count} {noun}"),
      chosen,
    )
  });
  let disabled = VIEW.with_borrow(|view| view.targets(index).is_empty());
  let item = |id: &str, label: &str, icon: &[u8]| UiContextMenuItem {
    disabled,
    ..menu_item(id, label, icon)
  };
  vec![
    item("present-verses", "Present Verse(s)", icon!("player-play")),
    item("add-service", "Add to Service", icon!("plus")),
    item("copy-ref", "Copy Reference & Text", icon!("copy")),
    menu_separator(),
    with_submenu(
      menu_item("verses-per-slide", "Verses per Slide", b""),
      per_slide.collect(),
    ),
  ]
}

fn run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  if let Some(count) = id.strip_prefix(PER_SLIDE) {
    set_verses_per_slide(state, be, count.parse().ok());
    return;
  }
  VIEW.with_borrow_mut(|view| {
    let verses = view.targets(index);
    if verses.is_empty() {
      return;
    }
    let abbreviation = view.abbreviation();
    match id {
      "present-verses" => view.present(state, be, &verses),
      "add-service" => {
        let translation = Some(view.translation.as_str());
        state.queue_bible_to_service(be, &verses, &abbreviation, translation, None);
      }
      "copy-ref" => {
        view.copy = Some(format_copy_passage_text(&verses, Some(&abbreviation)));
        let detail = format_verse_range_ref(&verses, Some(&abbreviation));
        state
          .toasts
          .push_toast(ToastTone::Info, "Copied scripture", Some(&detail));
      }
      _ => {}
    }
  });
}
