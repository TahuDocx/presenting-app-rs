//! infra::error -- Re-exported core error types plus free-function converters from std, serde_json, and rusqlite errors.
//! Layer: infra  Rank: 0  (imports presenting_core::error and foreign error types only)
//! Invariant: Every OS, JSON, or SQLite failure surfaces as an AppError with a stable code; no foreign type is wrapped by `impl From`.

pub use presenting_core::{AppError, AppErrorCode, AppResult};

/// Convert a `std::io::Error` into an `AppError`, mapping not-found to `NotFound` and everything else to `IoError`.
pub fn from_io(err: &std::io::Error, message: impl Into<String>) -> AppError {
  let code = if err.kind() == std::io::ErrorKind::NotFound {
    AppErrorCode::NotFound
  } else {
    AppErrorCode::IoError
  };
  AppError::new(code, message).with_detail(err.to_string())
}

/// Convert a `serde_json::Error` into a `CorruptData` `AppError`.
pub fn from_json(err: &serde_json::Error, message: impl Into<String>) -> AppError {
  AppError::new(AppErrorCode::CorruptData, message).with_detail(err.to_string())
}

/// Convert a `rusqlite::Error` into an `AppError`: corrupt or non-database files map to `CorruptData`, all else to `IoError`.
pub fn from_sqlite(err: &rusqlite::Error, message: impl Into<String>) -> AppError {
  let code = match err {
    rusqlite::Error::SqliteFailure(failure, _)
      if matches!(
        failure.code,
        rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
      ) =>
    {
      AppErrorCode::CorruptData
    }
    _ => AppErrorCode::IoError,
  };
  AppError::new(code, message).with_detail(err.to_string())
}
