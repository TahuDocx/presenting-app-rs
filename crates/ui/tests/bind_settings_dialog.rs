//! Settings dialog: tabs, rows, the unsaved draft, Apply and OK, folders, the search index and the lock.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::{
  BackgroundPriority, EmptyBackground, ScreenBackground, ScreenSettings, Theme,
};
use presenting_core::types::default_template;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::{DangerAction, SettingsTabId};
use presenting_ui::{ControlWindow, SettingsBridge, SettingsRow, ShortcutsBridge};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
}

/// The window with the dialog open on `tab`.
fn open(tab: SettingsTabId) -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let bounds = json!({"x": 0, "y": 0, "width": 1920, "height": 1080});
  let display = |id: &str, label: &str, primary: bool| json!({"id": id, "label": label, "bounds": bounds, "workArea": bounds, "isPrimary": primary});
  backend.ok(
    "listDisplays",
    json!([
      display("d1", "Main", true),
      display("d2", "Projector", false)
    ]),
  );
  backend.ok(
    "getLibraryLockStatus",
    json!({"state": "acquired", "readOnly": false, "stale": false}),
  );
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  studio.dispatch(move |state, be| state.open_settings_modal(be, Some(tab)));
  settle();
  Bench {
    backend,
    window,
    studio,
  }
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

impl Bench {
  fn bridge(&self) -> SettingsBridge<'_> {
    self.window.global::<SettingsBridge>()
  }

  /// `label` of every row, card after card.
  fn rows(&self) -> Vec<SettingsRow> {
    let cards = self.bridge().get_cards();
    let rows = cards
      .iter()
      .map(|card| card.rows.iter().collect::<Vec<_>>());
    rows.flatten().collect()
  }

  fn row(&self, key: &str) -> SettingsRow {
    let row = self.rows().into_iter().find(|row| row.key == key);
    row.unwrap_or_else(|| panic!("no row {key}"))
  }

  /// Choose the option with this label.
  fn choose(&self, key: &str, option: &str) {
    let row = self.row(key);
    let at = row.options.iter().position(|label| label == option);
    let at = at.unwrap_or_else(|| panic!("{key} has no {option}"));
    self
      .bridge()
      .invoke_edited(key.into(), i32::try_from(at).unwrap());
    settle();
  }

  fn edit(&self, key: &str, value: i32) {
    self.bridge().invoke_edited(key.into(), value);
    settle();
  }

  fn place(&self, label: &str) -> LogicalPosition {
    let found = ElementHandle::find_by_accessible_label(&self.window, label).last();
    let element = found.expect(label);
    let (at, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
  }

  fn click(&self, label: &str) {
    self.click_at(self.place(label));
  }

  fn click_at(&self, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    let events = self.window.window();
    events.dispatch_event(WindowEvent::PointerMoved { position });
    events.dispatch_event(WindowEvent::PointerPressed { position, button });
    events.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
  }

  fn tap(&self, key: impl Into<SharedString>) {
    let text = key.into();
    let events = self.window.window();
    events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    events.dispatch_event(WindowEvent::KeyReleased { text });
    settle();
  }

  /// The next save gives back the stored settings with `patch` in them, as the real backend does.
  fn library_saves(&self, patch: &Value) {
    let mut saved = serde_json::to_value(&self.studio.state().settings.library).unwrap();
    for (key, value) in patch.as_object().unwrap() {
      saved[key] = value.clone();
    }
    self.backend.ok("saveLibrarySettings", saved);
  }

  fn machine_saves(&self, patch: &Value) {
    let mut saved = serde_json::to_value(&self.studio.state().settings.machine).unwrap();
    for (key, value) in patch.as_object().unwrap() {
      saved[key] = value.clone();
    }
    self.backend.ok("saveMachineSettings", saved);
  }

  fn is_open(&self) -> bool {
    self.bridge().get_open()
  }
}

#[test]
fn settings_has_nine_tabs_with_their_scope() {
  let bench = open(SettingsTabId::General);
  let bridge = bench.bridge();
  assert!(bench.is_open() && bench.window.get_dialog_open());
  let scopes = [
    ("General", "Computer & Library"),
    ("Display / Output", "Computer & Library"),
    ("Media", "Library (portable)"),
    ("Bible", "Library (portable)"),
    ("Audio", "This computer"),
    ("Remote", "This computer"),
    ("Reliability", "Library (portable)"),
    ("Shortcuts", "Library (portable)"),
    ("Presenter Clicker", "Library (portable)"),
  ];
  let tabs: Vec<_> = bridge.get_tabs().iter().map(String::from).collect();
  assert_eq!(tabs, scopes.map(|(tab, _)| tab));
  for (index, (tab, scope)) in scopes.into_iter().enumerate() {
    bench.click(tab);
    assert_eq!(bridge.get_tab(), i32::try_from(index).unwrap());
    assert_eq!(bridge.get_scope(), scope, "{tab}");
  }
  assert_eq!(
    bridge.get_scope_detail(),
    "Saved in library folder (settings.library.json)"
  );
}

#[test]
fn settings_general_shows_the_stored_values() {
  let bench = open(SettingsTabId::General);
  let titles: Vec<_> = bench.bridge().get_cards().iter().map(|c| c.title).collect();
  assert_eq!(
    titles,
    [
      "LIBRARY LOCATION (THIS COMPUTER)",
      "STUDIO & SONG DEFAULTS (PORTABLE)"
    ]
  );
  let labels: Vec<_> = bench.rows().into_iter().map(|row| row.label).collect();
  assert_eq!(
    labels,
    [
      "Default application data folder",
      "Full-Text Search Index (FTS5)",
      "Appearance Theme",
      "Default Max Lines per Slide",
      "Default Song Empty Slide",
      "Auto-Shrink Minimum Size (pt)",
      "End of Deck Behavior",
      "Confirm before deleting items",
      "Reopen last Service Plan on startup"
    ]
  );
  let library = bench.studio.state().settings.library.clone();
  let lines = bench.row("maxLinesPerSlide");
  assert_eq!((lines.min, lines.max, lines.step), (1, 16, 1));
  assert_eq!(
    lines.value,
    i32::try_from(library.max_lines_per_slide).unwrap()
  );
  assert_eq!(bench.row("theme").index, 0);
}

#[test]
fn settings_are_saved_by_apply_and_only_what_changed() {
  let bench = open(SettingsTabId::General);
  let bridge = bench.bridge();
  assert!(!bridge.get_has_changes());
  bench.choose("theme", "Light");
  bench.edit("maxLinesPerSlide", 4);
  bench.edit("confirmOnDelete", 0);
  assert!(bridge.get_has_changes());
  assert!(bench.backend.calls_to("saveLibrarySettings").is_empty());
  assert_eq!(bench.studio.state().settings.library.theme, Theme::Dark);

  // A tab does not lose what another one changed.
  bench.click("Display / Output");
  bench.choose("outputMonitor", "Projector");
  bench.click("General");
  assert_eq!(bench.row("maxLinesPerSlide").value, 4);

  let patch = json!({"theme": "light", "maxLinesPerSlide": 4, "confirmOnDelete": false});
  bench.library_saves(&patch);
  bench.machine_saves(&json!({"outputMonitor": "d2"}));
  let machine = serde_json::to_value(&bench.studio.state().settings.machine).unwrap();
  bench.backend.ok("setOutputDisplay", machine);
  bench.click("Apply");
  assert_eq!(
    bench.backend.calls_to("saveLibrarySettings"),
    [json!([patch])]
  );
  assert_eq!(
    bench.backend.calls_to("saveMachineSettings"),
    [json!([{"outputMonitor": "d2"}])]
  );
  assert!(bench.is_open() && !bridge.get_has_changes());
  assert_eq!(bench.studio.state().settings.library.theme, Theme::Light);

  bench.click("OK");
  assert!(!bench.is_open());
  assert_eq!(bench.backend.calls_to("saveLibrarySettings").len(), 1);
}

#[test]
fn settings_cancel_and_escape_forget_the_changes() {
  let bench = open(SettingsTabId::Bible);
  bench.edit("versesPerSlide", 3);
  bench.click("Cancel");
  assert!(!bench.is_open());
  bench
    .studio
    .dispatch(|state, be| state.open_settings_modal(be, Some(SettingsTabId::Bible)));
  assert_ne!(bench.row("versesPerSlide").value, 3);
  bench.edit("showVerseNumbers", 0);
  bench.tap(Key::Escape);
  assert!(!bench.is_open());
  assert!(bench.backend.calls_to("saveLibrarySettings").is_empty());
}

#[test]
fn settings_stay_open_when_saving_fails() {
  let bench = open(SettingsTabId::Reliability);
  bench.edit("backupKeepN", 7);
  bench
    .backend
    .fail("saveLibrarySettings", "IO_ERROR", "disk full");
  bench.backend.ok("logError", json!(null));
  bench.click("OK");
  assert!(bench.is_open());
  assert_eq!(bench.studio.state().toasts.toasts[0].title, "disk full");
}

#[test]
fn settings_save_nothing_into_a_read_only_library() {
  let bench = open(SettingsTabId::Reliability);
  bench.studio.dispatch(|state, _| {
    state.library_lock =
      serde_json::from_value(json!({"state": "locked", "readOnly": true, "stale": true,
      "holder": {"user": "me", "host": "pc", "pid": 12, "startedAt": "", "heartbeatAt": ""}}))
      .unwrap();
  });
  let lock = bench.row("lock");
  assert_eq!(lock.label, "Locked (stale lock detected — read-only)");
  assert_eq!(lock.button, "Override Lock");
  assert_eq!(bench.row("holder").label, "Holder: me@pc (PID 12)");
  bench.edit("backupKeepN", 7);
  assert!(!bench.bridge().get_has_changes());

  bench.bridge().invoke_button_clicked("lock".into());
  let asked = bench.studio.state().pending_confirm.clone().unwrap();
  assert_eq!(asked.title, "Override Library Lock");
  assert!(asked.always_prompt);
  assert_eq!(asked.action, DangerAction::OverrideLibraryLock);
}

#[test]
fn settings_display_adds_and_removes_the_second_output() {
  let bench = open(SettingsTabId::Display);
  let screens = || {
    let draft = bench.studio.state().settings_draft.clone().unwrap();
    draft.machine.screens
  };
  let has = |key: &str| bench.rows().iter().any(|row| row.key == key);
  let options = |key: &str| {
    let options = bench.row(key).options;
    options.iter().map(String::from).collect::<Vec<_>>()
  };
  assert!(!has("screenName"));
  assert_eq!(bench.row("addScreen").button, "Add Output");
  bench.click("Add Output");
  assert_eq!(screens(), [ScreenSettings::new("output-2", "Livestream")]);
  assert!(!has("addScreen") && bench.bridge().get_has_changes());

  // Its look, each part the same as the main output at first.
  assert_eq!(
    options("screenMonitor"),
    ["Window (OBS can capture it)", "Main", "Projector"]
  );
  bench.choose("screenMonitor", "Projector");
  let lower = presenting_core::types::Template {
    id: "lower-third".into(),
    name: "Lower Third".into(),
    ..default_template()
  };
  bench
    .studio
    .dispatch(move |state, _| state.templates = vec![default_template(), lower]);
  assert_eq!(options("screenTemplate")[0], "Same as main output");
  bench.choose("screenTemplate", "Lower Third");
  assert_eq!(
    options("screenBackground"),
    [
      "Same as main output",
      "Black",
      "Green (to cut out in OBS)",
      "Media Item"
    ]
  );
  bench.choose("screenBackground", "Green (to cut out in OBS)");
  assert!(!has("screenSafeAreaPct"));
  bench.edit("screenOwnSafeArea", 1);
  assert_eq!(
    bench.row("screenSafeAreaPct").value,
    5,
    "begins as the main one"
  );
  bench.edit("screenSafeAreaPct", 0);
  bench.edit("screenEnabled", 0);
  let expected = ScreenSettings {
    enabled: false,
    monitor: Some("d2".into()),
    template_id: Some("lower-third".into()),
    background: Some(ScreenBackground::Green),
    safe_area_pct: Some(0.0),
    ..ScreenSettings::new("output-2", "Livestream")
  };
  assert_eq!(screens(), [expected]);

  // Back to the main output's look.
  for key in [
    "screenMonitor",
    "screenTemplate",
    "screenBackground",
    "screenOwnSafeArea",
  ] {
    bench.edit(key, 0);
  }
  bench.edit("screenEnabled", 1);
  assert_eq!(screens(), [ScreenSettings::new("output-2", "Livestream")]);
  let bridge = bench.bridge();
  bridge.invoke_button_clicked("removeScreen".into()); // below the visible part
  assert_eq!(screens(), []);
  assert!(has("addScreen") && !bench.bridge().get_has_changes());
}

#[test]
fn settings_display_takes_a_picture_or_video_behind_the_second_output() {
  let bench = open(SettingsTabId::Display);
  bench.click("Add Output");
  bench.choose("screenBackground", "Media Item");
  assert_eq!(
    bench.row("screenBackground").index,
    0,
    "nothing in Media yet"
  );
  let item = json!({"id": "v", "name": "Sea.mp4", "filePath": "C:/m/Sea.mp4", "kind": "video", "collections": [],
    "sizeBytes": 1, "codecStatus": "native", "addedAt": "", "mediaUrl": "media://v",
    "isOutsideMediaFolder": false, "missingOnDisk": false});
  let items = serde_json::from_value(json!([item])).unwrap();
  bench
    .studio
    .dispatch(move |state, _| state.media_items = items);
  bench.choose("screenBackground", "Media Item");
  bench.choose("screenBackgroundMedia", "Sea.mp4");
  let draft = bench.studio.state().settings_draft.clone().unwrap();
  let media =
    json!({"kind": "video", "src": "media://v", "fit": "cover", "muted": true, "loop": true});
  assert_eq!(
    draft.machine.screens[0].background,
    Some(ScreenBackground::Media { media })
  );
}

#[test]
fn settings_display_names_the_second_output() {
  let bench = open(SettingsTabId::Display);
  bench.click("Add Output");
  let name = || {
    bench
      .studio
      .state()
      .settings_draft
      .as_ref()
      .unwrap()
      .machine
      .screens[0]
      .name
      .clone()
  };
  let field = || {
    let fields = ElementHandle::find_by_element_type_name(&bench.window, "TextInput");
    let field = fields.filter(|field| field.accessible_label().as_deref() == Some("Name"));
    field.last().expect("the name field")
  };
  let at = field();
  let (place, size) = (at.absolute_position(), at.size());
  bench.click_at(LogicalPosition::new(
    place.x + size.width / 2.0,
    place.y + size.height / 2.0,
  ));
  bench.tap(Key::End);
  for letter in [" ", "B"] {
    bench.tap(letter);
  }
  assert_eq!(name(), "Livestream B");
  // 400 letters: cut while they are typed, and the field keeps its place in the dialog.
  let width = field().size().width;
  for _ in 0..400 {
    bench.tap("x");
  }
  assert_eq!(name().chars().count(), 40);
  assert_eq!(field().accessible_value().unwrap().chars().count(), 40);
  assert!((field().size().width - width).abs() < 200.0);

  // What is saved is trimmed; an empty name gets one.
  let sent = |typed: &str| {
    bench
      .bridge()
      .invoke_renamed("screenName".into(), typed.into());
    settle();
    let (machine, _) = bench.studio.state().settings_patches();
    machine["screens"][0]["name"].clone()
  };
  assert_eq!(sent("  Overflow room "), "Overflow room");
  assert_eq!(
    bench.row("screenName").typed,
    "  Overflow room ",
    "a space can be typed"
  );
  assert_eq!(sent("   "), "Output 2");
}

#[test]
fn settings_display_offers_the_displays_and_the_empty_background() {
  let bench = open(SettingsTabId::Display);
  let options = |key: &str| {
    let options = bench.row(key).options;
    options.iter().map(String::from).collect::<Vec<_>>()
  };
  assert_eq!(
    options("outputMonitor"),
    ["Automatic (non-primary display)", "Main", "Projector"]
  );
  assert_eq!(options("stageMonitor")[0], "Automatic (next free display)");
  bench.choose("backgroundPriority", "Media Bin background stays on top");
  let draft = || bench.studio.state().settings_draft.clone().unwrap();
  assert_eq!(
    draft().library.background_priority,
    BackgroundPriority::Media
  );

  // Without media the choice is refused, and the list shows the old one again.
  let revision = bench.bridge().get_revision();
  bench.choose("emptyBackground", "Custom Media Item");
  assert_eq!(bench.row("emptyBackground").index, 0);
  assert_ne!(bench.bridge().get_revision(), revision);

  let media = |id: &str, name: &str, kind: &str| {
    json!({"id": id, "name": name, "filePath": format!("C:/m/{name}"), "kind": kind,
      "collections": [], "sizeBytes": 1, "codecStatus": "native", "addedAt": "",
      "mediaUrl": format!("media://{id}"), "isOutsideMediaFolder": false, "missingOnDisk": false})
  };
  let items = [
    media("s", "Song.mp3", "audio"),
    media("p", "Sky.jpg", "image"),
    media("v", "Sea.mp4", "video"),
  ];
  bench
    .studio
    .dispatch(move |state, _| state.media_items = serde_json::from_value(json!(items)).unwrap());
  bench.choose("emptyBackground", "Custom Media Item");
  assert_eq!(options("emptyBackgroundMedia"), ["Sky.jpg", "Sea.mp4"]);
  let spec = json!({"kind": "image", "src": "media://p", "fit": "cover"});
  assert_eq!(
    draft().library.empty_background,
    EmptyBackground::Media { media: spec }
  );
  bench.choose("emptyBackgroundMedia", "Sea.mp4");
  let spec =
    json!({"kind": "video", "src": "media://v", "fit": "cover", "muted": true, "loop": true});
  assert_eq!(
    draft().library.empty_background,
    EmptyBackground::Media { media: spec }
  );
}

#[test]
fn settings_choose_folders() {
  let bench = open(SettingsTabId::Media);
  bench.backend.ok("pickFolder", json!("D:/Pictures"));
  bench.click("Change Folder…");
  assert_eq!(
    bench.backend.calls_to("pickFolder"),
    [json!(["Choose Media Folder", null])]
  );
  let folder = bench.row("mediaFolder");
  assert_eq!(
    (folder.label.as_str(), folder.second.as_str()),
    ("D:/Pictures", "Use Default")
  );
  assert!(bench.bridge().get_has_changes());
  bench.click("Use Default");
  assert_eq!(bench.row("mediaFolder").label, "Default (<library>/media)");
  assert!(!bench.bridge().get_has_changes());
}

#[test]
fn settings_library_folder_moves_at_once_unless_cancelled() {
  let bench = open(SettingsTabId::General);
  bench.backend.ok("pickFolder", json!(null));
  bench.bridge().invoke_button_clicked("libraryFolder".into());
  assert!(bench.backend.calls_to("relocateLibraryFolder").is_empty());
  bench.studio.dispatch(|state, _| {
    state.settings.machine.library_folder = Some("D:/Library".to_string());
  });
  assert_eq!(bench.row("libraryFolder").label, "D:/Library");
  bench
    .backend
    .fail("relocateLibraryFolder", "IO_ERROR", "no");
  bench.backend.ok("logError", json!(null));
  bench.click("Use Default");
  assert_eq!(
    bench.backend.calls_to("relocateLibraryFolder"),
    [json!([null])]
  );
}

#[test]
fn settings_rebuild_the_search_index_on_another_thread() {
  let bench = open(SettingsTabId::General);
  let result = json!({"songsIndexed": 12, "presentationsIndexed": 3, "durationMs": 40});
  bench.backend.ok("rebuildSearchIndex", result);
  bench.click("Rebuild Search Index");
  let index = bench.row("searchIndex");
  assert!(index.disabled && index.button == "Rebuilding…");
  let start = Instant::now();
  while bench.row("searchIndex").disabled {
    assert!(start.elapsed() < Duration::from_secs(10));
    std::thread::sleep(Duration::from_millis(5));
    bench.studio.tick();
  }
  let toast = bench.studio.state().toasts.toasts[0].clone();
  assert_eq!(toast.title, "Search index rebuilt");
  assert_eq!(
    toast.detail.as_deref(),
    Some("12 songs, 3 presentations in 40 ms")
  );
}

#[test]
fn settings_numbers_can_be_typed() {
  let bench = open(SettingsTabId::Reliability);
  let old = bench.row("autosaveIntervalMs").value.to_string();
  bench.click(&old);
  for digit in ["1", "5", "0", "0"] {
    bench.tap(digit);
  }
  let value = || bench.row("autosaveIntervalMs").value;
  assert_eq!(value(), 1500, "also without Return");
  bench.tap(Key::Return);
  assert_eq!(value(), 1500);
  assert!(bench.is_open());

  // Too small a number becomes the smallest; no number changes nothing; Escape keeps the old one.
  bench.click("1500");
  bench.tap("3");
  bench.tap(Key::Return);
  assert_eq!(value(), 250);
  bench.click("250");
  bench.tap("x");
  bench.tap(Key::Return);
  assert_eq!(value(), 250);
  bench.click("250");
  for digit in ["9", "0", "0"] {
    bench.tap(digit);
  }
  assert_eq!(value(), 900);
  bench.tap(Key::Escape);
  assert_eq!(value(), 250);
  assert!(bench.is_open(), "Escape ended only the typing");
  // A click on a button right after the last digit.
  bench.click("250");
  for digit in ["5", "0", "0"] {
    bench.tap(digit);
  }
  bench.click("Apply");
  assert!(
    bench.backend.calls_to("saveLibrarySettings")[0]
      .to_string()
      .contains("\"autosaveIntervalMs\":500")
  );
}

#[test]
fn settings_clicker_keys_are_detected_and_removed() {
  let bench = open(SettingsTabId::Clicker);
  let draft = || {
    let draft = bench.studio.state().settings_draft.clone().unwrap();
    draft.library.clicker_rejection
  };
  let keys = |key: &str| {
    let options = bench.row(key).options;
    options.iter().map(String::from).collect::<Vec<_>>()
  };
  assert!(keys("clickerKeys").is_empty());
  assert!(
    bench
      .row("clickerKeys")
      .label
      .starts_with("No clicker keys detected yet."),
    "{}",
    bench.row("clickerKeys").label
  );
  bench.edit("clickerEnabled", 1);
  assert!(draft().enabled);

  // While detecting, a key goes nowhere else: Return does not press the button that has the focus.
  bench.click("Detect Clicker Keys");
  assert!(bench.studio.state().clicker_detect_active);
  bench.tap(Key::PageDown);
  bench.tap(Key::PageUp);
  bench.tap(Key::PageDown);
  bench.tap(Key::Return);
  bench.tap(Key::RightArrow);
  assert!(bench.is_open());
  assert_eq!(draft().keys, ["PageDown", "PageUp", "Enter", "ArrowRight"]);
  bench.tap(Key::Escape);
  assert!(bench.is_open(), "Escape only ends the detection");
  assert!(!bench.studio.state().clicker_detect_active);

  // The arrow is a shortcut too.
  let conflicts = keys("clickerConflicts");
  assert_eq!(
    conflicts,
    ["\u{2192} \u{2014} Next Slide (rebind shortcut or turn off rejection while operating)"]
  );
  bench.bridge().invoke_chip_removed("clickerKeys".into(), 3);
  assert_eq!(draft().keys, ["PageDown", "PageUp", "Enter"]);
  assert!(bench.rows().iter().all(|row| row.key != "clickerConflicts"));

  let patch =
    json!({"clickerRejection": {"enabled": true, "keys": ["PageDown", "PageUp", "Enter"]}});
  bench.library_saves(&patch);
  bench.click("Apply");
  assert_eq!(
    bench.backend.calls_to("saveLibrarySettings"),
    [json!([patch])]
  );
  bench.click("Clear Keys");
  assert!(draft().keys.is_empty());
}

#[test]
fn settings_another_tab_ends_the_detection() {
  let bench = open(SettingsTabId::Clicker);
  bench.click("Detect Clicker Keys");
  bench.click("Bible");
  assert!(!bench.studio.state().clicker_detect_active);
  bench.tap(Key::PageDown);
  let draft = bench.studio.state().settings_draft.clone().unwrap();
  assert!(draft.library.clicker_rejection.keys.is_empty());
}

#[test]
fn settings_shortcuts_tab_records_a_key() {
  let bench = open(SettingsTabId::Shortcuts);
  assert!(bench.bridge().get_cards().row_count() == 0);
  assert!(ElementHandle::find_by_accessible_label(&bench.window, "Prev / Next arrows").count() > 0);
  bench
    .window
    .global::<ShortcutsBridge>()
    .invoke_record_clicked(0);
  let saved = serde_json::to_value(&bench.studio.state().shortcuts).unwrap();
  bench.backend.ok("saveShortcuts", saved);
  bench.tap("j");
  assert_eq!(bench.backend.calls_to("saveShortcuts").len(), 1);
  // Another tab ends the recording.
  bench
    .window
    .global::<ShortcutsBridge>()
    .invoke_record_clicked(0);
  bench.click("General");
  assert_eq!(bench.window.global::<ShortcutsBridge>().get_recording(), -1);

  bench.click("Shortcuts");
  bench.click("Reset Defaults");
  let asked = bench.studio.state().pending_confirm.clone().unwrap();
  assert_eq!(asked.title, "Reset Keyboard Shortcuts");
}
