//! Bible tab on `ControlState`: translations, pickers, lookup, present, service and settings.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::{LibrarySettings, MachineSettings};
use presenting_ui::bind::Studio;
use presenting_ui::{BibleBridge, ControlWindow};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

fn translation(id: &str) -> Value {
  json!({"id": id, "name": id, "abbreviation": id.to_uppercase(), "language": "en",
    "bookCount": 2})
}

fn book(id: u32, name: &str, chapters: u32) -> Value {
  json!({"id": id, "name": name, "shortName": name, "aliases": [], "chapterCount": chapters})
}

fn verse(number: u32) -> Value {
  json!({"bookId": 43, "bookName": "John", "chapter": 3, "verse": number,
    "text": format!("text {number}")})
}

/// KJV and WEB, books Genesis and John, chapter verses 1 to 3.
fn scripted() -> Arc<FakeBackend> {
  let be = Arc::new(FakeBackend::new());
  be.ok(
    "listBibleTranslations",
    json!([translation("kjv"), translation("web")]),
  );
  be.ok(
    "getBibleBooks",
    json!([book(1, "Genesis", 50), book(43, "John", 21)]),
  );
  be.ok("getBibleChapter", json!([verse(1), verse(2), verse(3)]));
  be
}

fn open(backend: Arc<FakeBackend>) -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend);
  window.global::<BibleBridge>().invoke_opened();
  (window, studio)
}

fn strings(model: slint::ModelRc<SharedString>) -> Vec<String> {
  model.iter().map(Into::into).collect()
}

fn selected(window: &ControlWindow) -> Vec<i32> {
  let rows = window.get_bible_verses();
  let chosen = rows.iter().filter(|row| row.is_selected);
  chosen.map(|row| row.verse_num).collect()
}

fn last(be: &FakeBackend, method: &str) -> Value {
  be.calls_to(method).last().cloned().unwrap_or_default()
}

#[test]
fn bind_bible_open_shows_the_first_translation_and_verse() {
  let be = scripted();
  let (window, _studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  assert_eq!(strings(bridge.get_translations()), ["KJV", "WEB"]);
  assert_eq!(strings(bridge.get_chips()), ["WEB"]);
  assert_eq!(strings(bridge.get_books()), ["Genesis", "John"]);
  assert_eq!(bridge.get_book_index(), 0);
  assert_eq!(bridge.get_chapter_count(), 50);
  assert_eq!(bridge.get_chapter_index(), 0);
  assert_eq!(selected(&window), [1]);
  assert_eq!(bridge.get_ref_input(), "John 3:1");
  assert_eq!(bridge.get_preview_ref(), "John 3:1 (KJV)");
  assert!(bridge.get_can_present());
  assert!(!bridge.get_empty());
  assert_eq!(last(&be, "getBibleChapter"), json!(["kjv", 1, 1]));
}

#[test]
fn bind_bible_without_translations_says_so() {
  let be = Arc::new(FakeBackend::new());
  be.fail("listBibleTranslations", "IO_ERROR", "no folder");
  let (window, studio) = open(be);
  let bridge = window.global::<BibleBridge>();
  assert!(bridge.get_empty());
  assert!(!bridge.get_can_present());
  assert_eq!(strings(bridge.get_books()).len(), 0);
  assert_eq!(studio.state().toasts.toasts[0].title, "no folder");
}

#[test]
fn bind_bible_pickers_load_and_select() {
  let be = scripted();
  let (window, _studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.invoke_book_clicked(1);
  assert_eq!(last(&be, "getBibleChapter"), json!(["kjv", 43, 1]));
  bridge.invoke_chapter_clicked(2);
  assert_eq!(last(&be, "getBibleChapter"), json!(["kjv", 43, 3]));
  assert_eq!(bridge.get_chapter_index(), 2);
  bridge.invoke_verse_clicked(2, false);
  assert_eq!(selected(&window), [3]);
  bridge.invoke_verse_clicked(0, true);
  assert_eq!(selected(&window), [1, 2, 3]);
  assert_eq!(bridge.get_verse_first(), 0);
  assert_eq!(bridge.get_verse_count(), 3);
  assert_eq!(bridge.get_ref_input(), "John 3:1-3");
  bridge.invoke_chip_clicked(0); // WEB keeps the book and chapter
  assert_eq!(last(&be, "getBibleChapter"), json!(["web", 43, 3]));
  assert_eq!(bridge.get_translation_index(), 1);
  assert_eq!(strings(bridge.get_chips()), ["KJV"]);
  bridge.invoke_translation_chosen(0);
  assert_eq!(last(&be, "getBibleBooks"), json!(["kjv"]));
}

#[test]
fn bind_bible_lookup_selects_the_reference_and_follows_the_translation() {
  let be = scripted();
  let reference = json!({"bookId": 43, "bookName": "John", "chapter": 3, "verseStart": 2,
    "verseEnd": 3, "wholeChapter": false, "normalizedRef": "John 3:2-3"});
  be.ok(
    "lookupBibleReference",
    json!({"translationId": "kjv", "translationAbbreviation": "KJV",
      "reference": reference, "verses": [verse(2), verse(3)]}),
  );
  let (window, _studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.set_ref_input("  jn 3:2-3 ".into());
  bridge.invoke_lookup();
  assert_eq!(
    last(&be, "lookupBibleReference"),
    json!(["kjv", "jn 3:2-3"])
  );
  assert_eq!(bridge.get_ref_input(), "John 3:2-3");
  assert_eq!(bridge.get_book_index(), 1);
  assert_eq!(selected(&window), [2, 3]);
  bridge.invoke_chip_clicked(0);
  assert_eq!(
    last(&be, "lookupBibleReference"),
    json!(["web", "John 3:2-3"])
  );
  assert_eq!(selected(&window), [2, 3]);
}

#[test]
fn bind_bible_lookup_failure_warns_and_blank_input_does_nothing() {
  let be = scripted();
  be.fail("lookupBibleReference", "NOT_FOUND", "No such book.");
  be.ok("searchBible", json!({"total": 0, "verses": []}));
  let (window, studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.set_ref_input("   ".into());
  bridge.invoke_lookup();
  assert!(be.calls_to("lookupBibleReference").is_empty());
  bridge.set_ref_input("Hezekiah 1".into());
  bridge.invoke_lookup();
  let toast = studio.state().toasts.toasts[0].clone();
  assert_eq!(toast.title, "Scripture lookup failed");
  assert_eq!(
    toast.detail.as_deref(),
    Some("No such book. No verse has these words.")
  );
  assert_eq!(bridge.get_ref_input(), "Hezekiah 1");
  assert!(!bridge.get_searching());
}

/// `scripted`, where "text" is no reference but found in Genesis 2:3 and John 3:2.
fn with_search() -> Arc<FakeBackend> {
  let be = scripted();
  be.fail("lookupBibleReference", "NOT_FOUND", "No such book.");
  let other = json!({"bookId": 1, "bookName": "Genesis", "chapter": 2, "verse": 3, "text": "text"});
  be.ok(
    "searchBible",
    json!({"total": 478, "verses": [other, verse(2)]}),
  );
  be
}

fn search(window: &ControlWindow) {
  let bridge = window.global::<BibleBridge>();
  bridge.set_ref_input(" text ".into());
  bridge.invoke_lookup();
}

#[test]
fn bind_bible_words_that_are_no_reference_are_searched() {
  let be = with_search();
  let (window, studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  search(&window);
  assert_eq!(last(&be, "searchBible"), json!(["kjv", "text"]));
  assert!(bridge.get_searching());
  assert!(studio.state().toasts.toasts.is_empty());
  let hits: Vec<String> = bridge
    .get_results()
    .iter()
    .map(|h| h.reference.into())
    .collect();
  assert_eq!(hits, ["Genesis 2:3", "John 3:2"]);
  assert_eq!(
    bridge.get_result_heading(),
    "Best 2 of 478 verses with \u{201c}text\u{201d}"
  );
  // The closest verse is ready to present.
  assert_eq!(bridge.get_result_index(), 0);
  assert_eq!(last(&be, "getBibleChapter"), json!(["kjv", 1, 2]));
  assert_eq!(selected(&window), [3]);

  bridge.invoke_result_clicked(1);
  assert_eq!(bridge.get_result_index(), 1);
  assert_eq!(last(&be, "getBibleChapter"), json!(["kjv", 43, 3]));
  assert_eq!(selected(&window), [2]);
  assert_eq!(bridge.get_preview_ref(), "John 3:2 (KJV)");
  bridge.invoke_result_clicked(99); // a row that is gone
  assert_eq!(bridge.get_result_index(), 1);

  bridge.invoke_results_closed();
  assert!(!bridge.get_searching());
  assert_eq!(bridge.get_results().row_count(), 0);
  assert_eq!(
    (bridge.get_book_index(), bridge.get_chapter_index()),
    (1, 2)
  );
  assert_eq!(bridge.get_ref_input(), "John 3:2");
}

#[test]
fn bind_bible_search_presents_and_follows_the_translation() {
  let be = with_search();
  let (window, studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  search(&window);
  bridge.invoke_result_double_clicked(1);
  assert_eq!(
    studio.state().output.output_state.content.lines,
    ["2 text 2"]
  );
  bridge.invoke_chip_clicked(0);
  assert_eq!(last(&be, "searchBible"), json!(["web", "text"]));
  assert!(bridge.get_searching());
}

#[test]
fn bind_bible_double_click_on_a_result_presents_it() {
  let (window, studio) = open(with_search());
  let click = |label: &str| {
    let found = ElementHandle::find_by_accessible_label(&window, label).next();
    let at = found.expect(label).absolute_position();
    let position = LogicalPosition::new(at.x + 10.0, at.y + 8.0);
    let button = PointerEventButton::Left;
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
  };
  click("Bible");
  search(&window);
  click("John 3:2");
  click("John 3:2");
  assert_eq!(window.global::<BibleBridge>().get_result_index(), 1);
  assert_eq!(
    studio.state().output.output_state.content.lines,
    ["2 text 2"]
  );
}

#[test]
fn bind_bible_search_that_fails_says_why() {
  let be = scripted();
  be.fail("lookupBibleReference", "NOT_FOUND", "No such book.");
  be.fail("searchBible", "IO_ERROR", "Failed to search the Bible.");
  let (window, studio) = open(be);
  search(&window);
  let toast = studio.state().toasts.toasts[0].clone();
  assert_eq!(toast.detail.as_deref(), Some("Failed to search the Bible."));
}

/// Wait for the worker thread of an import.
fn finish_import(window: &ControlWindow, studio: &Rc<Studio>) {
  let start = std::time::Instant::now();
  while window.global::<BibleBridge>().get_import_percent() >= 0 {
    assert!(start.elapsed().as_secs() < 20, "the import never ended");
    std::thread::sleep(std::time::Duration::from_millis(5));
    studio.tick();
  }
}

#[test]
fn bind_bible_import_shows_progress_and_then_the_new_bible() {
  let be = scripted();
  let list = json!([translation("kjv"), translation("web"), translation("tb")]);
  be.ok("listBibleTranslations", list); // the second answer, after the import
  be.ok("pickBibleFile", json!("C:/tb.xml"));
  be.ok("importBibleXml", translation("tb"));
  let (window, studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.invoke_import_clicked();
  assert_eq!(bridge.get_import_percent(), 0);
  studio.dispatch(|state, _| state.handle_bible_import_progress(42));
  assert_eq!(bridge.get_import_percent(), 42);
  bridge.invoke_import_clicked(); // one at a time
  assert_eq!(be.calls_to("pickBibleFile").len(), 1);
  finish_import(&window, &studio);
  assert_eq!(last(&be, "importBibleXml"), json!(["C:/tb.xml"]));
  assert_eq!(studio.state().toasts.toasts[0].title, "Bible imported");
  assert_eq!(strings(bridge.get_translations()), ["KJV", "WEB", "TB"]);
  assert_eq!(bridge.get_translation_index(), 2);
  assert_eq!(last(&be, "getBibleBooks"), json!(["tb"]));
  studio.dispatch(|state, _| state.handle_bible_import_progress(99)); // too late
  assert_eq!(bridge.get_import_percent(), -1);
}

#[test]
fn bind_bible_import_cancelled_failed_or_read_only() {
  let be = scripted();
  be.ok("pickBibleFile", Value::Null);
  be.ok("pickBibleFile", json!("C:/x.xml"));
  be.fail(
    "importBibleXml",
    "INVALID_INPUT",
    "The file has no Bible verses.",
  );
  let (window, studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.invoke_import_clicked();
  assert_eq!(bridge.get_import_percent(), -1);
  assert!(be.calls_to("importBibleXml").is_empty());

  bridge.invoke_import_clicked();
  finish_import(&window, &studio);
  assert_eq!(studio.state().toasts.toasts.len(), 1);
  assert_eq!(be.calls_to("importBibleXml"), [json!(["C:/x.xml"])]);

  let asked = be.calls_to("pickBibleFile").len();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  assert!(bridge.get_read_only());
  bridge.invoke_import_clicked();
  assert_eq!(be.calls_to("pickBibleFile").len(), asked);
}

#[test]
fn bind_bible_present_and_add_to_service() {
  let be = scripted();
  let (window, studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.invoke_verse_double_clicked(1); // not selected: that verse alone
  assert_eq!(
    studio.state().output.output_state.content.lines,
    ["2 text 2"]
  );
  bridge.invoke_present_clicked();
  assert_eq!(
    studio.state().output.output_state.content.lines,
    ["1 text 1"]
  );
  bridge.invoke_add_to_service_clicked();
  let created = last(&be, "createPlaylist");
  assert_eq!(created[0], "Sunday Service");
  assert_eq!(created[1][0]["bibleRef"]["translationId"], "kjv");
  assert_eq!(created[1][0]["title"], "John 3:1");
}

/// Let `saveMachineSettings` keep the Bible tab chosen, so a redraw does not leave it.
fn keep_bible_tab(be: &FakeBackend) {
  let mut machine = serde_json::to_value(MachineSettings::default()).unwrap();
  machine["workspaceLayout"]["activeBottomTab"] = json!("bible");
  machine["workspaceLayout"]["bottomBinHeightPx"] = json!(320);
  be.ok("saveMachineSettings", machine);
}

#[test]
fn bind_bible_display_settings_are_saved() {
  let be = scripted();
  let saved = LibrarySettings {
    verses_per_slide: 3,
    show_verse_numbers: false,
    ..LibrarySettings::default()
  };
  be.ok("saveLibrarySettings", serde_json::to_value(saved).unwrap());
  let (window, _studio) = open(be.clone());
  let bridge = window.global::<BibleBridge>();
  bridge.invoke_per_slide_chosen(2);
  assert_eq!(
    last(&be, "saveLibrarySettings"),
    json!([{"versesPerSlide": 3}])
  );
  bridge.invoke_show_numbers_toggled(false);
  assert_eq!(
    last(&be, "saveLibrarySettings"),
    json!([{"showVerseNumbers": false}])
  );
  assert_eq!(bridge.get_per_slide_index(), 2);
  assert!(!bridge.get_show_numbers());
}

#[test]
fn bind_bible_tab_loads_when_the_operator_clicks_it() {
  i_slint_backend_testing::init_no_event_loop();
  let be = scripted();
  keep_bible_tab(&be);
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let _studio = Studio::new(&window, be.clone());
  assert!(be.calls_to("listBibleTranslations").is_empty());
  let tab = ElementHandle::find_by_accessible_label(&window, "Bible")
    .next()
    .unwrap();
  let (at, size) = (tab.absolute_position(), tab.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  window
    .window()
    .dispatch_event(WindowEvent::PointerPressed { position, button });
  window
    .window()
    .dispatch_event(WindowEvent::PointerReleased { position, button });
  slint::platform::update_timers_and_animations();
  // The first query builds the tab, the second sees what it loaded.
  let count = || ElementHandle::find_by_accessible_label(&window, "Genesis").count();
  count();
  assert_eq!(count(), 1);
  assert_eq!(be.calls_to("listBibleTranslations").len(), 1);
  assert_eq!(window.get_active_bottom_tab(), 3);
}
