//! tests::logging -- Behaviour tests for the rotating file logger (port of tests/main/infra/logging.test.ts).
//! Layer: tests  Rank: test  (verifies infra::logging)
//! Invariant: The logs dir is created, each event is one ISO-timestamped line, and app.log rotates at max_bytes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;

use presenting_infra::logging::{
  RotatingFile, build_subscriber, format_iso_timestamp, log_file_path,
};

/// Route `f` through a fresh subscriber writing to `logs_dir`, then flush the worker.
fn log_with(logs_dir: &std::path::Path, max_bytes: u64, max_files: u32, f: impl FnOnce()) {
  let rotating = RotatingFile::open(logs_dir, max_bytes, max_files).unwrap();
  let (writer, guard) = tracing_appender::non_blocking(rotating);
  let subscriber = build_subscriber(writer);
  tracing::subscriber::with_default(subscriber, f);
  drop(guard);
}

#[test]
fn creates_logs_dir_and_appends_iso_timestamped_lines() {
  let temp = tempfile::TempDir::new().unwrap();
  let logs_dir = temp.path().join("nested").join("logs");

  let rotating = RotatingFile::open(&logs_dir, 5 * 1024 * 1024, 5).unwrap();
  assert!(logs_dir.is_dir());
  assert_eq!(rotating.path(), log_file_path(&logs_dir));
  assert_eq!(log_file_path(&logs_dir), logs_dir.join("app.log"));
  drop(rotating);

  let log_path = log_file_path(&logs_dir);
  log_with(&logs_dir, 5 * 1024 * 1024, 5, || {
    tracing::info!("Startup complete");
    tracing::warn!(font = "MissingSans", "Fallback font used");
    tracing::error!(error = "ENOENT", "Failed to open file");
  });

  let content = std::fs::read_to_string(&log_path).unwrap();
  let lines: Vec<&str> = content.trim().split('\n').collect();
  assert_eq!(lines.len(), 3);
  assert!(lines[0].starts_with('['), "line 0: {}", lines[0]);
  assert!(
    lines[0].contains("Z] [INFO] Startup complete"),
    "line 0: {}",
    lines[0]
  );
  assert!(
    lines[1].contains("[WARN] Fallback font used"),
    "line 1: {}",
    lines[1]
  );
  assert!(lines[1].contains("MissingSans"), "line 1: {}", lines[1]);
  assert!(
    lines[2].contains("[ERROR] Failed to open file"),
    "line 2: {}",
    lines[2]
  );
  assert!(lines[2].contains("ENOENT"), "line 2: {}", lines[2]);
}

#[test]
fn rotates_log_files_up_to_max_files_when_size_reaches_max_bytes() {
  let temp = tempfile::TempDir::new().unwrap();
  let logs_dir = temp.path().join("logs");

  log_with(&logs_dir, 120, 2, || {
    for idx in 0..10 {
      tracing::info!("Entry number {idx} with enough padding text to exceed threshold");
    }
  });

  assert!(logs_dir.join("app.log").exists());
  assert!(logs_dir.join("app.1.log").exists());
  assert!(logs_dir.join("app.2.log").exists());
  assert!(!logs_dir.join("app.3.log").exists());
  let active = std::fs::read_to_string(logs_dir.join("app.log")).unwrap();
  assert!(active.contains("Entry number 9"));
}

#[test]
fn rotating_file_with_zero_max_files_drops_the_active_log_instead_of_keeping_history() {
  let temp = tempfile::TempDir::new().unwrap();
  let logs_dir = temp.path().join("logs");
  let mut rotating = RotatingFile::open(&logs_dir, 10, 0).unwrap();
  rotating.write_all(b"0123456789abcdef\n").unwrap();
  rotating.write_all(b"next\n").unwrap();
  rotating.flush().unwrap();

  assert!(!logs_dir.join("app.1.log").exists());
  let active = std::fs::read_to_string(logs_dir.join("app.log")).unwrap();
  assert_eq!(active, "next\n");
}

#[test]
fn formats_unix_millis_as_iso_8601_utc() {
  assert_eq!(format_iso_timestamp(0), "1970-01-01T00:00:00.000Z");
  assert_eq!(
    format_iso_timestamp(1_700_000_000_123),
    "2023-11-14T22:13:20.123Z"
  );
}
