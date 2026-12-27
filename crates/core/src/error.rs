//! core::error -- Shared application error contract (`AppError`, `AppResult`).
//! Layer: core  Rank: 0 (leaf; serde + thiserror only)
//! Invariant: JSON shape matches `presenting-app` `AppError` (`code`, `message`, `detail`).

use crate::js_text::js_trim;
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
  /// Media probe or transcode failed (TS code `FFMPEG_FAILED`).
  #[serde(rename = "FFMPEG_FAILED")]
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

/// Title shown when an error value carries no usable message (`formatAppError` default).
pub const DEFAULT_ERROR_TITLE: &str = "Unexpected error";

/// Toast-ready error text: a title and an optional technical detail line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedError {
  /// Operator-facing headline.
  pub title: String,
  /// `[CODE] detail` line for an `AppError`; `None` for other values.
  pub detail: Option<String>,
}

/// Every error code the TypeScript app accepts in `isAppError` (note `FFMPEG_FAILED`).
const TS_APP_ERROR_CODES: [&str; 11] = [
  "IO_ERROR",
  "NOT_FOUND",
  "CORRUPT_DATA",
  "SCHEMA_TOO_NEW",
  "LIBRARY_LOCKED",
  "FFMPEG_FAILED",
  "INVALID_INPUT",
  "UNAUTHORIZED",
  "RATE_LIMITED",
  "PORT_IN_USE",
  "INTERNAL",
];

/// True when `value` is a JSON object with a known string `code`, a string `message`, and an absent or string `detail`.
#[must_use]
pub fn is_app_error(value: &serde_json::Value) -> bool {
  let Some(object) = value.as_object() else {
    return false;
  };
  let Some(code) = object.get("code").and_then(serde_json::Value::as_str) else {
    return false;
  };
  if !TS_APP_ERROR_CODES.contains(&code) {
    return false;
  }
  if !object
    .get("message")
    .is_some_and(serde_json::Value::is_string)
  {
    return false;
  }
  object
    .get("detail")
    .is_none_or(serde_json::Value::is_string)
}

/// Format an `AppError` object or a plain string into toast-ready text; anything else gives `fallback_title`.
/// A JS `Error` is passed as `Value::String(message)`.
#[must_use]
pub fn format_app_error(err: &serde_json::Value, fallback_title: &str) -> FormattedError {
  if is_app_error(err) {
    let code = err
      .get("code")
      .and_then(serde_json::Value::as_str)
      .unwrap_or_default();
    let message = err
      .get("message")
      .and_then(serde_json::Value::as_str)
      .map(js_trim)
      .unwrap_or_default();
    let detail = err
      .get("detail")
      .and_then(serde_json::Value::as_str)
      .map(js_trim)
      .filter(|text| !text.is_empty());
    let title = if message.is_empty() {
      fallback_title
    } else {
      message
    };
    let detail = match detail {
      Some(text) => format!("[{code}] {text}"),
      None => format!("[{code}]"),
    };
    return FormattedError {
      title: title.to_string(),
      detail: Some(detail),
    };
  }
  if let Some(text) = err.as_str() {
    let trimmed = js_trim(text);
    let title = if trimmed.is_empty() {
      fallback_title
    } else {
      trimmed
    };
    return FormattedError {
      title: title.to_string(),
      detail: None,
    };
  }
  FormattedError {
    title: fallback_title.to_string(),
    detail: None,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn error_code_media_failed_uses_ts_name() {
    assert_eq!(
      serde_json::to_value(AppErrorCode::MediaFailed).unwrap(),
      json!("FFMPEG_FAILED")
    );
    assert_eq!(
      serde_json::from_value::<AppErrorCode>(json!("FFMPEG_FAILED")).unwrap(),
      AppErrorCode::MediaFailed
    );
    assert!(serde_json::from_value::<AppErrorCode>(json!("MEDIA_FAILED")).is_err());
  }

  #[test]
  fn error_code_app_error_round_trip_keeps_ts_code() {
    let value = json!({"code": "FFMPEG_FAILED", "message": "Transcode failed", "detail": "exit 1"});
    let err: AppError = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(err.code, AppErrorCode::MediaFailed);
    assert_eq!(serde_json::to_value(&err).unwrap(), value);
    assert_eq!(
      serde_json::to_value(AppErrorCode::IoError).unwrap(),
      json!("IO_ERROR")
    );
  }

  fn fmt(value: serde_json::Value, fallback: &str) -> (String, Option<String>) {
    let formatted = format_app_error(&value, fallback);
    (formatted.title, formatted.detail)
  }

  #[test]
  fn misc_is_app_error_accepts_known_codes_only() {
    assert!(is_app_error(
      &json!({"code": "IO_ERROR", "message": "Disk full", "detail": "/tmp/song.json"})
    ));
    assert!(!is_app_error(
      &json!({"code": "UNKNOWN_CODE", "message": "nope"})
    ));
    assert!(is_app_error(
      &json!({"code": "FFMPEG_FAILED", "message": "x"})
    ));
    assert!(!is_app_error(
      &json!({"code": "MEDIA_FAILED", "message": "x"})
    ));
    assert!(!is_app_error(
      &json!({"code": "INTERNAL", "message": "x", "detail": 5})
    ));
    assert!(is_app_error(
      &json!({"code": "INTERNAL", "message": "x", "detail": ""})
    ));
    assert!(!is_app_error(&json!({"code": "INTERNAL"})));
    assert!(is_app_error(
      &json!({"code": "IO_ERROR", "message": "", "detail": "d"})
    ));
    assert!(!is_app_error(&json!([])));
    assert!(!is_app_error(&json!(null)));
    assert!(!is_app_error(&json!("str")));
  }

  #[test]
  fn misc_format_app_error_shapes() {
    assert_eq!(DEFAULT_ERROR_TITLE, "Unexpected error");
    assert_eq!(
      fmt(
        json!({"code": "IO_ERROR", "message": "Disk full", "detail": "/tmp/song.json"}),
        DEFAULT_ERROR_TITLE
      ),
      (
        "Disk full".to_string(),
        Some("[IO_ERROR] /tmp/song.json".to_string())
      )
    );
    assert_eq!(
      fmt(json!({"code": "NOT_FOUND", "message": ""}), "Missing item"),
      ("Missing item".to_string(), Some("[NOT_FOUND]".to_string()))
    );
    assert_eq!(
      fmt(
        json!({"code": "IO_ERROR", "message": "  Disk full  ", "detail": "   "}),
        DEFAULT_ERROR_TITLE
      ),
      ("Disk full".to_string(), Some("[IO_ERROR]".to_string()))
    );
    assert_eq!(
      fmt(
        json!({"code": "FFMPEG_FAILED", "message": "Bad", "detail": "  x y  "}),
        DEFAULT_ERROR_TITLE
      ),
      ("Bad".to_string(), Some("[FFMPEG_FAILED] x y".to_string()))
    );
    assert_eq!(
      fmt(
        json!({"code": "INTERNAL", "message": "   "}),
        DEFAULT_ERROR_TITLE
      ),
      (
        "Unexpected error".to_string(),
        Some("[INTERNAL]".to_string())
      )
    );
    assert_eq!(
      fmt(json!("Plain string error"), DEFAULT_ERROR_TITLE),
      ("Plain string error".to_string(), None)
    );
    assert_eq!(
      fmt(json!("  hi  "), DEFAULT_ERROR_TITLE),
      ("hi".to_string(), None)
    );
    assert_eq!(fmt(json!("   "), "Fb"), ("Fb".to_string(), None));
    assert_eq!(
      fmt(json!(null), "Fallback title"),
      ("Fallback title".to_string(), None)
    );
    assert_eq!(
      fmt(json!(42), DEFAULT_ERROR_TITLE),
      ("Unexpected error".to_string(), None)
    );
    assert_eq!(
      fmt(json!({"code": "NOPE", "message": "m"}), DEFAULT_ERROR_TITLE),
      ("Unexpected error".to_string(), None)
    );
  }

  #[test]
  fn trim231_error_text_like_js() {
    let shown = |value: serde_json::Value| {
      let formatted = format_app_error(&value, "F");
      (formatted.title, formatted.detail)
    };
    let app = |message: &str, detail: &str| serde_json::json!({"code": "NOT_FOUND", "message": message, "detail": detail});
    assert_eq!(
      shown(app("\u{feff}Gone\u{feff}", "\u{feff}")),
      ("Gone".to_string(), Some("[NOT_FOUND]".to_string()))
    );
    assert_eq!(
      shown(app("\u{85}", "\u{85}")),
      ("\u{85}".to_string(), Some("[NOT_FOUND] \u{85}".to_string()))
    );
    assert_eq!(shown("\u{feff}".into()), ("F".to_string(), None));
    assert_eq!(shown("\u{85}".into()), ("\u{85}".to_string(), None));
  }
}
