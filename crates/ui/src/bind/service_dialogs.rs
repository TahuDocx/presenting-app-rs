//! ui::bind::service_dialogs -- the dialog for operator notes of the Service Plan (React `ServicePanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the dialog is open while `ASKED` holds the note it is for.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::js_text::js_trim;
use slint::{ComponentHandle, SharedString};

use super::Studio;
use crate::{ControlWindow, NoteDialog};

/// What the dialog writes.
#[derive(Clone)]
pub(super) enum Note {
  /// A new row with only a note.
  New,
  /// The note of the row `id`.
  Of {
    id: String,
    title: String,
    note: String,
  },
}

thread_local! {
  /// One Control window per UI thread; `wire` resets it.
  static ASKED: RefCell<Option<Note>> = const { RefCell::new(None) };
}

/// Open the dialog at the next redraw.
pub(super) fn ask(note: Note) {
  ASKED.set(Some(note));
}

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  ASKED.take();
  let dialog = window.global::<NoteDialog>();
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_confirmed(move || {
    let Some(window) = weak.upgrade() else {
      return;
    };
    let dialog = window.global::<NoteDialog>();
    let (title, text) = (dialog.get_line(), dialog.get_area());
    let is_blank = js_trim(&title).is_empty() && js_trim(&text).is_empty();
    let is_new = ASKED.with_borrow(|asked| matches!(asked, Some(Note::New)));
    if is_new && is_blank {
      return;
    }
    let asked = ASKED.take();
    st.dispatch(move |state, be| match asked {
      Some(Note::New) => state.add_note_to_service(be, &title, &text),
      Some(Note::Of { id, .. }) => state.update_service_item_note(be, &id, &text),
      None => {}
    });
  });
  let st = Rc::clone(studio);
  dialog.on_cancelled(move || {
    ASKED.take();
    st.dispatch(|_, _| {});
  });
}

/// Show or hide the dialog.
pub(super) fn refresh(window: &ControlWindow) {
  let dialog = window.global::<NoteDialog>();
  ASKED.with_borrow(|asked| {
    if let Some(note) = asked.as_ref().filter(|_| !dialog.get_open()) {
      let (title, description, confirm, label, placeholder, text) = match note {
        Note::New => (
          "Add Operator Note".to_string(),
          "Visible only to operators in the Service Plan.",
          "Add Note",
          "Operator Cue",
          "Cue details for sound/lights operator...",
          "",
        ),
        Note::Of { title, note, .. } => (
          format!("Edit Note: {title}"),
          "Operator notes never show on Output windows.",
          "Save Note",
          "Operator Note",
          "Acoustic intro, key change, camera cue...",
          note.as_str(),
        ),
      };
      dialog.set_title(title.into());
      dialog.set_description(description.into());
      dialog.set_confirm_label(confirm.into());
      dialog.set_has_line(matches!(note, Note::New));
      dialog.set_line(SharedString::new());
      dialog.set_area_label(label.into());
      dialog.set_area_placeholder(placeholder.into());
      dialog.set_area(text.into());
    }
    dialog.set_open(asked.is_some());
  });
}
