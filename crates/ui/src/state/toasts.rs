//! presenting_ui::state::toasts -- Non-blocking toast queue and bounded operator error log.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: `report_error` never fails or panics; active toasts cap at 5 and `error_log` caps at 100 entries.

use presenting_core::error::{AppError, format_app_error};
use presenting_core::ports::app::AppPort;
use presenting_core::time::format_iso_timestamp;

/// Maximum number of visible toasts retained in the toast queue.
pub const MAX_VISIBLE_TOASTS: usize = 5;

/// Maximum number of error entries retained in the operator error log.
pub const MAX_ERROR_LOG_ENTRIES: usize = 100;

const DEFAULT_FALLBACK_TITLE: &str = "Operation failed";

/// Visual severity tone for a toast notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastTone {
  /// Informational message.
  Info,
  /// Confirmation of a successful operation.
  Success,
  /// Non-fatal warning message.
  Warning,
  /// Error notification.
  Error,
}

/// A single visible toast notification item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
  /// Unique sequential toast identifier (`toast-<n>`).
  pub id: String,
  /// Visual severity tone.
  pub tone: ToastTone,
  /// Primary operator-facing title.
  pub title: String,
  /// Optional secondary detail text.
  pub detail: Option<String>,
}

/// A single entry in the bounded operator error log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorLogEntry {
  /// Unique sequential error-log identifier (`err-<n>`).
  pub id: String,
  /// UTC ISO-8601 timestamp string.
  pub timestamp: String,
  /// Primary operator-facing title.
  pub title: String,
  /// Optional `[CODE] detail` text.
  pub detail: Option<String>,
}

/// Pure state container managing transient toasts and the bounded error log.
#[derive(Debug, Default)]
pub struct ToastsState {
  /// Active visible toasts, ordered oldest to newest, capped at `MAX_VISIBLE_TOASTS`.
  pub toasts: Vec<ToastItem>,
  /// Recorded error log entries, ordered oldest to newest, capped at `MAX_ERROR_LOG_ENTRIES`.
  pub error_log: Vec<ErrorLogEntry>,
  next_sequence_id: u64,
}

impl ToastsState {
  /// Creates an empty `ToastsState`.
  #[must_use]
  pub fn new() -> Self {
    Self::default()
  }

  fn next_id(&mut self, prefix: &str) -> String {
    self.next_sequence_id += 1;
    format!("{prefix}-{}", self.next_sequence_id)
  }

  /// Pushes a new toast onto the queue (capping at `MAX_VISIBLE_TOASTS`) and returns its ID.
  pub fn push_toast(&mut self, tone: ToastTone, title: &str, detail: Option<&str>) -> String {
    let id = self.next_id("toast");
    self.toasts.push(ToastItem {
      id: id.clone(),
      tone,
      title: title.to_string(),
      detail: detail.map(str::to_string),
    });
    if self.toasts.len() > MAX_VISIBLE_TOASTS {
      let overflow = self.toasts.len() - MAX_VISIBLE_TOASTS;
      self.toasts.drain(0..overflow);
    }
    id
  }

  /// Removes any toast matching `id` from the visible queue.
  pub fn dismiss_toast(&mut self, id: &str) {
    self.toasts.retain(|toast| toast.id != id);
  }

  /// Clears all visible toasts without affecting the error log or sequence counter.
  pub fn clear_toasts(&mut self) {
    self.toasts.clear();
  }

  /// `err`: an AppError JSON object, or `Value::String(message)` for a JS `Error`/string.
  pub fn report_error(
    &mut self,
    be: &dyn AppPort,
    err: &serde_json::Value,
    fallback_title: Option<&str>,
    now_ms: i64,
  ) -> String {
    let fallback = fallback_title.unwrap_or(DEFAULT_FALLBACK_TITLE);
    let formatted = format_app_error(err, fallback);
    let toast_id = self.push_toast(
      ToastTone::Error,
      &formatted.title,
      formatted.detail.as_deref(),
    );
    let log_entry = ErrorLogEntry {
      id: self.next_id("err"),
      timestamp: format_iso_timestamp(now_ms),
      title: formatted.title.clone(),
      detail: formatted.detail.clone(),
    };
    self.error_log.push(log_entry);
    if self.error_log.len() > MAX_ERROR_LOG_ENTRIES {
      let overflow = self.error_log.len() - MAX_ERROR_LOG_ENTRIES;
      self.error_log.drain(0..overflow);
    }
    let _ = be.log_error(&formatted.title, formatted.detail.as_deref());
    toast_id
  }

  /// Formats and reports a typed `AppError`, forwarding to `log_error` while swallowing errors.
  pub fn report_app_error(
    &mut self,
    be: &dyn AppPort,
    err: &AppError,
    fallback_title: Option<&str>,
    now_ms: i64,
  ) -> String {
    let value =
      serde_json::to_value(err).unwrap_or_else(|_| serde_json::Value::String(err.message.clone()));
    self.report_error(be, &value, fallback_title, now_ms)
  }

  /// Clears visible toasts and error log entries while preserving the sequence counter.
  pub fn reset(&mut self) {
    self.toasts.clear();
    self.error_log.clear();
  }
}
