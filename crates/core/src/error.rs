//! core::error -- Shared application error contract (`AppError`, `AppResult`).
//! Layer: core  Rank: 0 (leaf; serde + thiserror only)
//! Invariant: JSON shape matches `presenting-app` `AppError` (`code`, `message`, `detail`).

use serde::{Deserialize, Serialize};

/// Stable error category sent across command, IPC, and LAN WebSocket boundaries.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppErrorCode {
  IoError,
  NotFound,
  CorruptData,
  SchemaTooNew,
  LibraryLocked,
  MediaFailed,
  InvalidInput,
  Unauthorized,
  RateLimited,
  PortInUse,
  Internal,
}

/// Application error with a stable code, a human message, and optional technical detail.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
pub struct AppError {
  pub code: AppErrorCode,
  pub message: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub detail: Option<String>,
}

/// Result alias used by every fallible operation in the workspace.
pub type AppResult<T> = Result<T, AppError>;

impl AppError {
  /// Build an error from a code and message, with no detail.
  pub fn new(code: AppErrorCode, message: impl Into<String>) -> Self {
    Self {
      code,
      message: message.into(),
      detail: None,
    }
  }

  /// Return a copy of this error carrying `detail` (e.g. the underlying OS error text).
  pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
    self.detail = Some(detail.into());
    self
  }
}
