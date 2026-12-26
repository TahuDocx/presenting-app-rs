//! ui::bind::notices -- lock banner, crash recovery banner and Error Log (React `ControlRoot.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a banner is shown exactly while its text is not empty.

use std::rc::Rc;

use presenting_core::lock::LibraryLockStatus;
use presenting_core::recovery::RecoverySessionSnapshot;
use slint::ComponentHandle;

use super::{Studio, sync_rows};
use crate::generated::ErrorLogRow;
use crate::state::control::ControlState;
use crate::{ControlWindow, NoticesBridge};

/// Connect the banner buttons.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<NoticesBridge>();
  let st = Rc::clone(studio);
  bridge.on_override_lock(move || {
    st.dispatch(|state, be| {
      state.override_library_lock(be);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_recovery_resumed(move || {
    st.dispatch(|state, be| state.resume_recovered_session(be));
  });
  let st = Rc::clone(studio);
  bridge.on_recovery_dismissed(move || {
    st.dispatch(|state, be| state.dismiss_recovery_session(be));
  });
}

/// Copy the lock, the recovered session and the error log to the window.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<NoticesBridge>();
  bridge.set_lock_text(lock_text(&state.library_lock).into());
  let recovery = state.recovery_snapshot.as_ref().map(recovery_text);
  bridge.set_recovery_text(recovery.unwrap_or_default().into());
  let errors = state.toasts.error_log.iter().map(|entry| ErrorLogRow {
    time: entry.timestamp.as_str().into(),
    title: entry.title.as_str().into(),
    detail: entry.detail.as_deref().unwrap_or_default().into(),
  });
  if let Some(model) = sync_rows(&bridge.get_errors(), errors.collect()) {
    bridge.set_errors(model);
  }
}

/// Why the library is read-only; empty when it is not.
fn lock_text(lock: &LibraryLockStatus) -> String {
  if !lock.read_only {
    return String::new();
  }
  let reason = if lock.stale {
    "stale library.lock found"
  } else {
    "locked by another instance"
  };
  let holder = lock.holder.as_ref().map_or_else(String::new, |holder| {
    format!(" ({}@{}, PID {})", holder.user, holder.host, holder.pid)
  });
  format!("Library opened read-only \u{2014} {reason}{holder}")
}

/// What was live when the last session ended.
fn recovery_text(snapshot: &RecoverySessionSnapshot) -> String {
  let content = &snapshot.output_state.content;
  let title = content.title.as_ref().filter(|title| !title.is_empty());
  let first_line = content.lines.first().filter(|line| !line.is_empty());
  let live = title.or(first_line).map_or_else(String::new, |text| {
    format!(" \u{2014} last live: \"{text}\"")
  });
  format!("Previous session ended unexpectedly{live}")
}
