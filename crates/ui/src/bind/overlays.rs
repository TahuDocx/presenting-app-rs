//! ui::bind::overlays -- toasts and the danger dialog (React `ToastHost`, `ConfirmDangerModal.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the dialog is open exactly while `pending_confirm` is set.

use std::rc::Rc;

use super::{Studio, sync_rows};
use crate::ControlWindow;
use crate::generated::UiToastItem;
use crate::state::control::{ControlState, DangerAction, DangerConfirmRequest};
use crate::state::toasts::ToastTone;

/// Connect the toast and dialog callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let st = Rc::clone(studio);
  window.on_dismiss_toast(move |id| {
    st.dispatch(move |state, _| state.toasts.dismiss_toast(id.as_str()));
  });
  let st = Rc::clone(studio);
  window.on_danger_confirmed(move || {
    let studio = Rc::clone(&st);
    st.dispatch(move |state, be| match state.accept_danger_confirm() {
      // Unpacking can take long: on another thread.
      Some(DangerAction::RestoreBackup { zip_path }) => studio.restore_backup(state, be, zip_path),
      Some(DangerAction::ImportTransfer { options }) => studio.import_transfer(state, be, options),
      Some(action) => state.run_danger_action(be, action),
      None => {}
    });
  });
  let st = Rc::clone(studio);
  window.on_danger_cancelled(move || st.dispatch(|state, _| state.cancel_danger_confirm()));
}

/// Copy toasts and the pending question to the window.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let toasts = state.toasts.toasts.iter().map(|toast| UiToastItem {
    id: toast.id.as_str().into(),
    tone: match toast.tone {
      ToastTone::Info => "info",
      ToastTone::Success => "success",
      ToastTone::Warning => "warning",
      ToastTone::Error => "error",
    }
    .into(),
    title: toast.title.as_str().into(),
    detail: toast.detail.as_deref().unwrap_or_default().into(),
  });
  if let Some(model) = sync_rows(&window.get_toasts(), toasts.collect()) {
    window.set_toasts(model);
  }

  // The texts stay while the dialog closes.
  if let Some(pending) = &state.pending_confirm {
    window.set_danger_title(pending.title.as_str().into());
    window.set_danger_description(dialog_text(pending).into());
    window.set_danger_confirm_label(pending.confirm_label.as_str().into());
    let cancel = pending.cancel_label.as_deref().unwrap_or("Cancel");
    window.set_danger_cancel_label(cancel.into());
  }
  window.set_danger_open(state.pending_confirm.is_some());
}

/// Description, detail and React's hint, one paragraph each: `UiModal` has one text.
fn dialog_text(pending: &DangerConfirmRequest) -> String {
  let mut parts = vec![pending.description.as_str()];
  parts.extend(pending.detail.as_deref());
  if !pending.always_prompt {
    // React writes the arrow \u{25b8}, which Inter does not have: it came out as an empty box.
    parts.push("You can turn off delete prompts in Settings \u{203a} General.");
  }
  parts.retain(|part| !part.is_empty());
  parts.join("\n\n")
}
