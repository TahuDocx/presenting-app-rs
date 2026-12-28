//! New Presentation and Quick Text Slide dialogs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::types::default_template;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, NewPresentation, QuickSlide};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  (backend, window, studio)
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

fn tap(window: &ControlWindow, key: impl Into<SharedString>) {
  let text = key.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
  settle();
}

fn write(window: &ControlWindow, text: &str) {
  for letter in text.chars() {
    tap(window, letter);
  }
}

/// Tap `key` while `held` are down.
fn chord(window: &ControlWindow, held: &[Key], key: impl Into<SharedString>) {
  let events = window.window();
  for held in held {
    let text = (*held).into();
    events.dispatch_event(WindowEvent::KeyPressed { text });
  }
  tap(window, key);
  for held in held.iter().rev() {
    let text = (*held).into();
    events.dispatch_event(WindowEvent::KeyReleased { text });
  }
  settle();
}

/// Click the visible control with this label; false when there is none.
fn click(window: &ControlWindow, label: &str) -> bool {
  let Some(element) = ElementHandle::find_by_accessible_label(window, label).next() else {
    return false;
  };
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
  true
}

fn made() -> Value {
  json!({
    "schemaVersion": 1, "slug": "made", "title": "Made", "tags": [], "collections": [],
    "createdAt": "2026-12-28T09:00:00.000Z", "updatedAt": "2026-12-28T09:00:00.000Z",
    "sections": [{ "id": "sec-1", "label": "Slide 1", "type": "other",
      "slides": [{ "id": "slide-1", "lines": ["Made"] }] }]
  })
}

/// Label, heading and body of every slide of the dialog.
fn slides(window: &ControlWindow) -> Vec<[String; 3]> {
  let slides = window.global::<NewPresentation>().get_slides();
  let slides = slides.iter();
  slides
    .map(|slide| [slide.label, slide.heading, slide.body].map(String::from))
    .collect()
}

fn slide(texts: [&str; 3]) -> [String; 3] {
  texts.map(str::to_string)
}

#[test]
fn ctrl_shift_n_opens_and_create_sends_every_field() {
  let (backend, window, studio) = open();
  let dialog = window.global::<NewPresentation>();
  assert!(!dialog.get_open());
  chord(&window, &[Key::Control, Key::Shift], "N");
  assert!(dialog.get_open() && window.get_dialog_open());
  assert!(!dialog.get_can_create());
  assert_eq!(slides(&window), [slide(["Slide 1", "", ""])]);

  // The title has the focus; Tab goes on through the other fields.
  write(&window, " Made ");
  assert!(dialog.get_can_create());
  tap(&window, Key::Tab);
  write(&window, " Sermons");
  tap(&window, Key::Tab);
  write(&window, "Sermon, , Sunday AM ,");
  assert!(click(&window, "Add Slide"));
  assert_eq!(slides(&window)[1], slide(["Slide 2", "", ""]));
  tap(&window, Key::Tab); // a click leaves the focus in the field: on to the button
  tap(&window, Key::Tab); // the first card
  tap(&window, Key::Tab); // its bin
  tap(&window, Key::Tab);
  write(&window, "Hope");
  tap(&window, Key::Tab);
  write(&window, "a\nb");
  assert_eq!(slides(&window)[0], slide(["Slide 1", "Hope", "a\nb"]));

  backend.ok("createPresentation", made());
  dialog.invoke_confirmed();
  let calls = backend.calls_to("createPresentation");
  assert_eq!(calls.len(), 1);
  let expected = json!({
    "title": "Made", "tags": ["Sermon", "Sunday AM"], "collections": ["Sermons"],
    "slides": [{ "sectionLabel": "Slide 1", "title": "Hope", "body": "a\nb" }] // the empty one stays out
  });
  assert_eq!(calls[0][0], expected);
  assert!(!dialog.get_open() && !studio.state().new_presentation_modal_open);
  assert_eq!(studio.state().status_message, "Created presentation: Made");
}

#[test]
fn only_a_title_is_needed_and_enter_creates() {
  let (backend, window, studio) = open();
  let dialog = window.global::<NewPresentation>();
  studio.dispatch(|state, _| state.open_new_presentation_modal());
  settle();
  tap(&window, Key::Return);
  write(&window, "  ");
  tap(&window, Key::Return);
  assert!(backend.calls_to("createPresentation").is_empty());
  assert!(dialog.get_open(), "a blank title creates nothing");
  write(&window, "Made");
  backend.fail("createPresentation", "IO_ERROR", "Disk full");
  tap(&window, Key::Return);
  let calls = backend.calls_to("createPresentation");
  assert_eq!(
    calls[0][0],
    json!({ "title": "Made", "tags": [], "collections": [] })
  );
  assert!(dialog.get_open(), "a failed one keeps the dialog");
  assert_eq!(dialog.get_title(), "  Made");
  assert_eq!(studio.state().toasts.toasts.len(), 1);
}

#[test]
fn removing_a_slide_keeps_the_texts_of_the_others() {
  let (_backend, window, studio) = open();
  let dialog = window.global::<NewPresentation>();
  studio.dispatch(|state, _| state.open_new_presentation_modal());
  settle();
  let has_bin = |number: usize| {
    let label = format!("Remove slide {number}");
    ElementHandle::find_by_accessible_label(&window, &label)
      .next()
      .is_some()
  };
  assert!(!has_bin(1), "the only slide stays");
  dialog.invoke_add_slide();
  dialog.invoke_add_slide();
  settle();
  assert!(has_bin(1));
  let rows = dialog.get_slides();
  for (index, heading) in ["one", "two", "three"].into_iter().enumerate() {
    let mut row = rows.row_data(index).unwrap();
    row.heading = heading.into();
    rows.set_row_data(index, row);
  }
  assert!(click(&window, "Remove slide 1"));
  let left = [
    slide(["Slide 2", "two", ""]),
    slide(["Slide 3", "three", ""]),
  ];
  assert_eq!(slides(&window), left);
  dialog.invoke_remove_slide(7);
  dialog.invoke_remove_slide(-1);
  assert_eq!(slides(&window), left);

  // React names a new slide after the number of slides.
  dialog.invoke_add_slide();
  assert_eq!(slides(&window)[2][0], "Slide 3");

  tap(&window, Key::Escape);
  assert!(!dialog.get_open());
  dialog.set_title("old".into());
  studio.dispatch(|state, _| state.open_new_presentation_modal());
  assert_eq!(dialog.get_title(), "");
  assert_eq!(slides(&window), [slide(["Slide 1", "", ""])], "empty again");
}

/// Two templates; the second is the default of presentations.
fn with_templates(studio: &Rc<Studio>) {
  studio.dispatch(|state, _| {
    let named = |id: &str, name: &str| {
      let mut template = default_template();
      template.id = id.to_string();
      template.name = name.to_string();
      template
    };
    state.templates = vec![named("a", "Center"), named("b", "Lower Third")];
    state.settings.library.default_templates.presentation = "b".to_string();
  });
}

fn live_lines(studio: &Studio) -> Vec<String> {
  studio.state().output.output_state.content.lines.clone()
}

#[test]
fn ctrl_shift_t_opens_and_ctrl_enter_presents() {
  let (backend, window, studio) = open();
  with_templates(&studio);
  let dialog = window.global::<QuickSlide>();
  chord(&window, &[Key::Control, Key::Shift], "T");
  assert!(dialog.get_open() && window.get_dialog_open());
  let names: Vec<_> = dialog.get_template_names().iter().collect();
  assert_eq!(names, ["Center", "Lower Third"]);
  assert_eq!(
    dialog.get_template_index(),
    1,
    "the default of presentations"
  );

  let before = live_lines(&studio);
  chord(&window, &[Key::Control], Key::Return);
  assert!(dialog.get_open(), "nothing to present yet");
  assert_eq!(dialog.get_body(), "", "and no new line");
  // The body has the focus; Enter alone makes a new line.
  write(&window, "Parent of #104\n please visit Room B");
  assert!(dialog.get_has_content());
  assert_eq!(live_lines(&studio), before);
  dialog.set_heading("Nursery Notice".into());
  chord(&window, &[Key::Control], Key::Return);
  assert!(!dialog.get_open() && !studio.state().quick_slide_open);
  assert_eq!(
    live_lines(&studio),
    ["Nursery Notice", "Parent of #104", "please visit Room B"]
  );
  assert_eq!(studio.state().output.output_state.template.id, "b");
  assert!(backend.calls_to("createPresentation").is_empty());

  // Open again: empty, and the shortcuts did not run behind the dialog.
  chord(&window, &[Key::Control, Key::Shift], "T");
  assert_eq!(
    (dialog.get_heading(), dialog.get_body()),
    Default::default()
  );
  assert!(!dialog.get_has_content());
}

#[test]
fn ctrl_enter_on_cancel_does_not_go_live() {
  let (_backend, window, studio) = open();
  with_templates(&studio);
  studio.dispatch(|state, _| state.open_quick_slide_modal());
  settle();
  let before = live_lines(&studio);
  write(&window, "Not yet");
  tap(&window, Key::Tab); // template
  tap(&window, Key::Tab); // Cancel
  chord(&window, &[Key::Control], Key::Return);
  assert_eq!(live_lines(&studio), before);
}

#[test]
fn quick_slide_uses_the_chosen_template_and_can_be_saved() {
  let (backend, window, studio) = open();
  with_templates(&studio);
  let dialog = window.global::<QuickSlide>();
  studio.dispatch(|state, _| state.open_quick_slide_modal());
  dialog.invoke_template_chosen(0);
  assert_eq!(dialog.get_template_index(), 0);
  studio.dispatch(|_, _| {}); // another change of the state must not bring the default back
  assert_eq!(dialog.get_template_index(), 0);
  dialog.invoke_save_clicked();
  assert!(backend.calls_to("createPresentation").is_empty());
  dialog.set_body("Fellowship at 11:30".into());
  dialog.invoke_edited();
  let live = live_lines(&studio);

  backend.fail("createPresentation", "IO_ERROR", "Disk full");
  dialog.invoke_save_clicked();
  assert!(dialog.get_open(), "a failed save keeps the text");
  assert_eq!(dialog.get_body(), "Fellowship at 11:30");
  let calls = backend.calls_to("createPresentation");
  let expected = json!({
    "title": "Fellowship at 11:30", "tags": ["Quick Slide"], "defaultTemplate": "a",
    "slides": [{ "sectionLabel": "Quick Slide", "body": "Fellowship at 11:30" }]
  });
  assert_eq!(calls[0][0], expected);
  assert_eq!(live_lines(&studio), live, "saving presents nothing");

  dialog.invoke_present_clicked();
  assert_eq!(studio.state().output.output_state.template.id, "a");
}

#[test]
fn quick_slide_saves_and_closes_but_not_in_a_read_only_library() {
  let (backend, window, studio) = open();
  with_templates(&studio);
  let dialog = window.global::<QuickSlide>();
  studio.dispatch(|state, _| {
    state.library_lock.read_only = true;
    state.open_quick_slide_modal();
  });
  dialog.set_heading("Notice".into());
  dialog.invoke_edited();
  assert!(dialog.get_read_only() && dialog.get_has_content());
  dialog.invoke_save_clicked();
  assert!(backend.calls_to("createPresentation").is_empty());

  studio.dispatch(|state, _| state.library_lock.read_only = false);
  backend.ok("createPresentation", made());
  dialog.invoke_save_clicked();
  assert_eq!(backend.calls_to("createPresentation").len(), 1);
  assert!(!dialog.get_open());
}
