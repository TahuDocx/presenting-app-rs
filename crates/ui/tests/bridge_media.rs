//! Media panel reports real clicks and typing through `MediaBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, MediaBridge, MediaCardData, MediaPreview};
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
  window.set_active_bottom_tab(2);
  let card = MediaCardData {
    id: "m9".into(),
    name: "Zulu Clip.mp4".into(),
    kind: "video".into(),
    ..MediaCardData::default()
  };
  window.set_media_items(ModelRc::new(VecModel::from(vec![card])));
  let log = Log::default();
  let bridge = window.global::<MediaBridge>();
  bridge.set_preview(MediaPreview {
    shown: true,
    name: "Preview Name".into(),
    kind: "video".into(),
    primary_label: "Set Background".into(),
    can_copy: true,
    transcode_label: "Transcode MP4".into(),
    ..MediaPreview::default()
  });
  let note = |log: &Log| {
    let log = Rc::clone(log);
    move |line: String| log.borrow_mut().push(line)
  };
  let add = note(&log);
  bridge.on_sidebar_clicked(move |i| add(format!("side {i}")));
  let add = note(&log);
  bridge.on_kind_clicked(move |i| add(format!("kind {i}")));
  let add = note(&log);
  bridge.on_search_edited(move |q| add(format!("search {q}")));
  let add = note(&log);
  bridge.on_card_clicked(move |i| add(format!("card {i}")));
  let add = note(&log);
  bridge.on_card_double_clicked(move |i| add(format!("double {i}")));
  let add = note(&log);
  bridge.on_empty_clicked(move || add("empty".into()));
  let add = note(&log);
  bridge.on_preview_closed(move || add("close".into()));
  let add = note(&log);
  bridge.on_primary_clicked(move || add("primary".into()));
  let add = note(&log);
  bridge.on_add_clicked(move || add("add".into()));
  let add = note(&log);
  bridge.on_copy_clicked(move || add("copy".into()));
  let add = note(&log);
  bridge.on_transcode_clicked(move || add("transcode".into()));
  (window, log)
}

/// Left click in the middle of the first element with this accessible label.
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bridge_media_reports_clicks_and_typing() {
  let (window, log) = open();
  click(&window, "Stills");
  click(&window, "Image");
  click(&window, "Zulu Clip.mp4");
  click(&window, "Zulu Clip.mp4");
  click(&window, "Search media...");
  let text = SharedString::from("z");
  window
    .window()
    .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window
    .window()
    .dispatch_event(WindowEvent::KeyReleased { text });
  assert_eq!(
    *log.borrow(),
    [
      "side 3", "kind 2", "card 0", "card 0", "double 0", "search z"
    ]
  );
}

#[test]
fn bridge_media_preview_buttons_and_empty_state() {
  let (window, log) = open();
  click(&window, "Set Background");
  click(&window, "+ Service");
  click(&window, "Copy In");
  click(&window, "Transcode MP4");
  click(&window, "Close Preview");
  let bridge = window.global::<MediaBridge>();
  window.set_media_items(ModelRc::new(VecModel::<MediaCardData>::default()));
  bridge.set_empty_title("No items".into());
  bridge.set_empty_action("+ Import Media".into());
  click(&window, "+ Import Media");
  assert_eq!(
    *log.borrow(),
    ["primary", "add", "copy", "transcode", "close", "empty"]
  );
}
