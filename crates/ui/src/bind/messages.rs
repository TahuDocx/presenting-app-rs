//! ui::bind::messages -- Messages tab: rows, the fields of the selected message and the row menu (M14).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a typed title or text is saved on Enter or before the next action of this tab; a refused one
//! gives way to the saved one. The title never leaves Control.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::js_text::js_trim;
use presenting_core::messages::{MessageSpeed, SavedMessage, limit_title};
use presenting_core::ports::Backend;
use presenting_core::types::{TickerMode, TickerPosition};
use slint::ComponentHandle;

use super::service_menu::{menu_item, menu_separator};
use super::{RowMenu, Studio, sync_rows};
use crate::generated::{MessageRowData, UiContextMenuItem};
use crate::state::control::ControlState;
use crate::{ControlWindow, MessagesBridge};

thread_local! {
  /// The message in the two text fields, as last written to them.
  static SHOWN: RefCell<Option<SavedMessage>> = RefCell::default();
}

fn message_at(state: &ControlState, index: i32) -> Option<&SavedMessage> {
  let index = usize::try_from(index).ok()?;
  state.messages.get(index)
}

fn position_of(found: Option<usize>) -> i32 {
  found.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1)
}

fn row(state: &ControlState, message: &SavedMessage) -> MessageRowData {
  let place = match message.position {
    TickerPosition::Top => "Top",
    TickerPosition::Bottom => "Bottom",
  };
  let mode = match message.mode {
    TickerMode::Scroll => "Scroll",
    TickerMode::Static => "Static",
  };
  MessageRowData {
    // The first text of the row names it; the second one is for the message beside its title.
    title: if message.title.is_empty() && message.text.is_empty() {
      message.name().into()
    } else {
      message.title.as_str().into()
    },
    text: message.text.as_str().into(),
    place: format!("{place} \u{b7} {mode}").into(),
    is_live: state.is_message_on_output(&message.id),
    is_empty: message.text.is_empty(),
    is_selected: state
      .selected_message()
      .is_some_and(|chosen| chosen.id == message.id),
  }
}

/// Copy the messages and the selected one to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<MessagesBridge>();
  let rows = state.messages.iter().map(|message| row(state, message));
  if let Some(model) = sync_rows(&bridge.get_rows(), rows.collect()) {
    bridge.set_rows(model);
  }
  bridge.set_read_only(state.library_lock.read_only);
  let selected = state.selected_message();
  let index = selected.and_then(|chosen| state.messages.iter().position(|m| m.id == chosen.id));
  bridge.set_selected_index(position_of(index));
  let Some(message) = selected else {
    SHOWN.take();
    return;
  };
  bridge.set_saved_title(message.title.as_str().into());
  bridge.set_saved_text(message.text.as_str().into());
  bridge.set_place_index(i32::from(message.position == TickerPosition::Top));
  bridge.set_mode_index(i32::from(message.mode == TickerMode::Static));
  let speed = MessageSpeed::nearest(message.speed_px_per_sec);
  let index = MessageSpeed::ALL.iter().position(|known| *known == speed);
  bridge.set_speed_index(position_of(index));
  bridge.set_live(state.is_message_on_output(&message.id));
  SHOWN.with_borrow_mut(|shown| {
    let is_new = shown.as_ref().is_none_or(|old| {
      (&old.id, &old.title, &old.text) != (&message.id, &message.title, &message.text)
    });
    if is_new {
      bridge.set_title_draft(message.title.as_str().into());
      bridge.set_text_draft(message.text.as_str().into());
      *shown = Some(message.clone());
    }
  });
}

/// Save the typed title and text to the message they were typed for.
fn commit(window: &ControlWindow, studio: &Studio) {
  let bridge = window.global::<MessagesBridge>();
  let (title, text) = (bridge.get_title_draft(), bridge.get_text_draft());
  let changed = SHOWN.with_borrow(|shown| {
    let shown = shown.as_ref()?;
    let is_same = title.as_str() == shown.title && text.as_str() == shown.text;
    (!is_same).then(|| shown.id.clone())
  });
  let Some(id) = changed else {
    return;
  };
  SHOWN.take(); // the fields are written again: as saved, or with the old texts
  studio.dispatch(move |state, be| {
    if !state.library_lock.read_only {
      state.update_message(be, &id, |message| {
        message.title = js_trim(&title).to_string();
        message.text = js_trim(&text).to_string();
      });
    }
  });
}

/// A click on the tab: save the typed text, give the keyboard back, then act.
fn click(
  window: &slint::Weak<ControlWindow>,
  studio: &Studio,
  action: impl FnOnce(&mut ControlState, &dyn Backend) + 'static,
) {
  if let Some(window) = window.upgrade() {
    commit(&window, studio);
    window.invoke_focus_keys();
  }
  studio.dispatch(action);
}

/// Change the selected message, unless the library is read-only.
fn change(
  state: &mut ControlState,
  be: &dyn Backend,
  change: impl FnOnce(&mut SavedMessage) + 'static,
) {
  let id = state.selected_message().map(|message| message.id.clone());
  if let Some(id) = id.filter(|_| !state.library_lock.read_only) {
    state.update_message(be, &id, change);
  }
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  SHOWN.take(); // a new window starts with an empty tab
  let bridge = window.global::<MessagesBridge>();
  // `bind!(on_x, (args) => |state, be| body)`: a click that acts on the state.
  macro_rules! bind {
    ($on:ident, ($($arg:ident),*) => |$state:ident, $be:ident| $body:expr) => {
      let st = Rc::clone(studio);
      let weak = window.as_weak();
      bridge.$on(move |$($arg),*| click(&weak, &st, move |$state, $be| $body));
    };
  }
  bridge.on_limited_title(|title| limit_title(&title).into());
  bind!(on_row_clicked, (index) => |state, _be| {
    if let Some(id) = message_at(state, index).map(|message| message.id.clone()) {
      state.select_message(&id);
    }
  });
  bind!(on_row_show_clicked, (index) => |state, be| {
    if let Some(id) = message_at(state, index).map(|message| message.id.clone()) {
      state.toggle_message(be, &id);
    }
  });
  bind!(on_show_clicked, () => |state, be| {
    if let Some(id) = state.selected_message().map(|message| message.id.clone()) {
      state.toggle_message(be, &id);
    }
  });
  bind!(on_place_chosen, (index) => |state, be| change(state, be, move |message| {
    message.position = if index == 1 { TickerPosition::Top } else { TickerPosition::Bottom };
  }));
  bind!(on_mode_chosen, (index) => |state, be| change(state, be, move |message| {
    message.mode = if index == 1 { TickerMode::Static } else { TickerMode::Scroll };
  }));
  bind!(on_speed_chosen, (index) => |state, be| change(state, be, move |message| {
    let speed = usize::try_from(index).ok().and_then(|at| MessageSpeed::ALL.get(at));
    if let Some(speed) = speed {
      message.speed_px_per_sec = speed.px_per_sec();
    }
  }));
  bind!(on_save_clicked, () => |_state, _be| ()); // `click` saves the typed texts

  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_new_clicked(move || {
    let window = weak.clone();
    click(&weak, &st, move |state, be| {
      if !state.library_lock.read_only
        && state.add_message(be)
        && let Some(window) = window.upgrade()
      {
        window.global::<MessagesBridge>().set_title_wanted(true);
      }
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_text_accepted(move || {
    if let Some(window) = weak.upgrade() {
      commit(&window, &st);
    }
  });
}

/// The menu of a message row.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "message",
  items,
  run,
};

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(message) = message_at(state, index) else {
    return Vec::new();
  };
  let output = if state.is_message_on_output(&message.id) {
    "Hide on Output"
  } else {
    "Show on Output"
  };
  vec![
    menu_item("toggle-output", output, b""),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      disabled: state.library_lock.read_only,
      ..menu_item("delete", "Delete\u{2026}", b"")
    },
  ]
}

fn run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(message) = message_at(state, index).map(|message| message.id.clone()) else {
    return;
  };
  match id {
    "toggle-output" => state.toggle_message(be, &message),
    "delete" if !state.library_lock.read_only => state.request_message_delete(be, &message),
    _ => {}
  }
}
