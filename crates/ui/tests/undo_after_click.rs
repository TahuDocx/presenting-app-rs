//! Ctrl+Z after a click on a button undoes what the button did, also when a text field had the keyboard before:
//! in React the clicked button takes the keyboard from the field.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use serde_json::Value;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};
use support::FakeBackend;

struct Bench {
  window: ControlWindow,
  studio: Rc<Studio>,
}

fn open(mode: StudioMode) -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(move |state, _| {
    state.mode = mode;
    state.edit_mode_target = EditModeTarget::Template;
  });
  window.show().unwrap();
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  Bench { window, studio }
}

impl Bench {
  fn click(&self, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for event in [
      WindowEvent::PointerMoved { position },
      WindowEvent::PointerPressed { position, button },
      WindowEvent::PointerReleased { position, button },
    ] {
      self.window.window().dispatch_event(event);
    }
    mock_elapsed_time(Duration::from_secs(1));
  }

  fn click_button(&self, label: &str) {
    let found = ElementHandle::find_by_accessible_label(&self.window, label).next();
    let found = found.expect(label);
    let (at, size) = (found.absolute_position(), found.size());
    self.click(at.x + size.width / 2.0, at.y + size.height / 2.0);
  }

  /// Bottom right corner of the first control `kind` in the inspector on the right.
  fn corner(&self, kind: &str) -> (f32, f32) {
    let all = ElementHandle::find_by_element_type_name(&self.window, kind);
    let mut inside = all.filter(|found| found.absolute_position().x > 1000.0);
    let found = inside.next().expect(kind);
    let (at, size) = (found.absolute_position(), found.size());
    (at.x + size.width, at.y + size.height)
  }

  /// Click into the first text field of the inspector and type `text`.
  fn type_into_field(&self, text: &str) {
    let (right, bottom) = self.corner("UiTextInput");
    self.click(right - 20.0, bottom - 10.0);
    self.key(text.into());
  }

  fn key(&self, text: SharedString) {
    let window = self.window.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
  }

  fn undo(&self) {
    let text = SharedString::from(Key::Control);
    let window = self.window.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    self.key("z".into());
    window.dispatch_event(WindowEvent::KeyReleased { text });
    mock_elapsed_time(Duration::from_secs(1));
  }

  /// The edited layout or template.
  fn draft(&self) -> Value {
    let state = self.studio.state();
    if state.mode == StudioMode::Stage {
      return serde_json::to_value(state.stage_view().layout).unwrap();
    }
    serde_json::to_value(&state.template_draft.template).unwrap()
  }

  /// `act` changes the box; Ctrl+Z takes that back although a text field was typed into before.
  fn check(&self, what: &str, act: impl Fn(&Self)) {
    self.type_into_field("1");
    let before = self.draft();
    act(self);
    assert_ne!(self.draft(), before, "{what} changes it");
    self.undo();
    assert_eq!(self.draft(), before, "Ctrl+Z after {what}");
  }
}

#[test]
fn undo_after_a_click_in_the_stage_inspector() {
  let b = open(StudioMode::Stage);
  b.check("Align Right", |b| b.click_button("Align Right"));
  b.check("the + of X", |b| {
    let (right, bottom) = b.corner("UiNumberInput");
    b.click(right - 13.0, bottom - 15.0);
  });
}

#[test]
fn undo_after_a_click_in_the_edit_inspector() {
  let b = open(StudioMode::Edit);
  b.check("Align Right", |b| b.click_button("Align Right"));
  b.check("a switch", |b| {
    let (right, bottom) = b.corner("UiToggle");
    b.click(right - 10.0, bottom - 8.0);
  });
  b.check("the + of X", |b| {
    let (right, bottom) = b.corner("UiNumberInput");
    b.click(right - 13.0, bottom - 15.0);
  });
}

#[test]
fn undo_in_a_field_still_undoes_the_typing() {
  let b = open(StudioMode::Stage);
  let label = || {
    let view = b.studio.state().stage_view();
    let item = view.layout.items.into_iter();
    let id = view.selected_id.unwrap();
    item.into_iter().find(|item| item.id == id).unwrap().label
  };
  let before = label();
  b.type_into_field("Q");
  assert_ne!(label(), before);
  b.undo();
  assert_eq!(label().unwrap_or_default(), before.unwrap_or_default());
}
