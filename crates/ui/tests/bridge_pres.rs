//! Presentations panel reports real clicks and typing through `PresBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, DeckCardData, DeckExtra, PresBridge, SearchFocus};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, SharedString, VecModel};

type Log = Rc<RefCell<Vec<String>>>;

fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  window.set_active_bottom_tab(1);
  let deck = DeckCardData {
    slug: "zulu".into(),
    title: "Zulu Deck".into(),
    ..DeckCardData::default()
  };
  window.set_decks(ModelRc::new(VecModel::from(vec![deck])));
  let log = Log::default();
  let bridge = window.global::<PresBridge>();
  let extra = DeckExtra {
    heading: "Poster Heading".into(),
    footer: "Deck".into(),
    ..DeckExtra::default()
  };
  bridge.set_extra(ModelRc::new(VecModel::from(vec![extra])));
  let note = |log: &Log| {
    let log = Rc::clone(log);
    move |line: String| log.borrow_mut().push(line)
  };
  let add = note(&log);
  bridge.on_sidebar_clicked(move |i| add(format!("side {i}")));
  let add = note(&log);
  bridge.on_tag_clicked(move |i| add(format!("tag {i}")));
  let add = note(&log);
  bridge.on_search_edited(move |q| add(format!("search {q}")));
  let add = note(&log);
  bridge.on_deck_clicked(move |i| add(format!("deck {i}")));
  let add = note(&log);
  bridge.on_deck_double_clicked(move |i| add(format!("double {i}")));
  let add = note(&log);
  bridge.on_add_clicked(move |i| add(format!("add {i}")));
  let add = note(&log);
  bridge.on_empty_clicked(move || add("empty".into()));
  let add = note(&log);
  bridge.on_delete_confirmed(move || add("delete".into()));
  (window, log)
}

/// Left click in the middle of the last element with this accessible label (a dialog's button
/// comes after its title).
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).last();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn type_key(window: &ControlWindow, key: &str) {
  let text = SharedString::from(key);
  window
    .window()
    .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window
    .window()
    .dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn bridge_pres_reports_clicks_typing_and_takes_the_search_focus() {
  let (window, log) = open();
  click(&window, "Announcements");
  click(&window, "Sermon");
  click(&window, "+ Service");
  click(&window, "Poster Heading");
  click(&window, "Poster Heading");
  window.global::<SearchFocus>().set_wanted(true);
  slint::platform::update_timers_and_animations();
  type_key(&window, "z");
  assert_eq!(
    *log.borrow(),
    [
      "side 1", "tag 2", "add 0", "deck 0", "deck 0", "double 0", "search z"
    ]
  );
  assert!(!window.global::<SearchFocus>().get_wanted());
}

#[test]
fn bridge_pres_shows_empty_state_and_delete_dialog() {
  let (window, log) = open();
  let bridge = window.global::<PresBridge>();
  window.set_decks(ModelRc::new(VecModel::<DeckCardData>::default()));
  bridge.set_empty_title("No presentations yet".into());
  bridge.set_empty_action("+ New Presentation".into());
  click(&window, "+ New Presentation");
  bridge.set_delete_text("Permanently delete it?".into());
  click(&window, "Delete Presentation");
  assert_eq!(*log.borrow(), ["empty", "delete"]);
}
