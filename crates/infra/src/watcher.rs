//! infra::watcher -- Recursive library folder watcher with debounced external edit reporting.
//! Layer: infra  Rank: 1  (uses presenting_core::library_change, infra::json, notify)
//! Invariant: At most one native recursive watch handle and background thread live per
//! `LibraryWatcher`; dropping it sets `stop` and joins the thread before releasing `_watcher`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};
use presenting_core::library_change::{ChangeAggregator, LibraryChange};

use crate::json::was_self_write;

/// Maximum sleep interval between `stop` flag checks when waiting for events or deadlines.
const MAX_WAIT_MS: u64 = 50;

/// Running watcher; dropping it stops the thread and the native watch (React's stop function).
pub struct LibraryWatcher {
  stop: Arc<AtomicBool>,
  thread: Option<JoinHandle<()>>,
  _watcher: notify::RecommendedWatcher,
}

impl Drop for LibraryWatcher {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Release);
    let _ = self.thread.take().map(JoinHandle::join);
  }
}

/// Convert elapsed duration since `start` to milliseconds, saturating at `u64::MAX`.
fn elapsed_ms(start: Instant) -> u64 {
  u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Compute the next `recv_timeout` duration, capped at `MAX_WAIT_MS` so `stop` is observed fast.
fn next_wait(deadline_ms: Option<u64>, now_ms: u64) -> Duration {
  let ms = deadline_ms.map_or(MAX_WAIT_MS, |deadline| {
    deadline.saturating_sub(now_ms).min(MAX_WAIT_MS)
  });
  Duration::from_millis(ms)
}

/// Record every non-directory path inside `root` from a single notify event.
fn record_event(
  root: &Path,
  event: &notify::Event,
  aggregator: &mut ChangeAggregator,
  now_ms: u64,
) {
  let is_self_write = |posix: &str| was_self_write(&root.join(posix));
  for path in &event.paths {
    // Windows also reports parent folders of a written file; those echo self-writes, so skip
    // existing directories (a deleted song folder no longer exists and still gets through).
    if path.is_dir() {
      continue;
    }
    let Ok(relative) = path.strip_prefix(root) else {
      continue;
    };
    let relative_str = relative.to_string_lossy();
    aggregator.record(&relative_str, now_ms, &is_self_write);
  }
}

/// Background loop that aggregates raw notify events and emits debounced `LibraryChange` batches.
fn run_watch_loop(
  root: &Path,
  debounce_ms: u64,
  stop: &AtomicBool,
  rx: &mpsc::Receiver<notify::Result<notify::Event>>,
  on_change: &(dyn Fn(LibraryChange) + Send),
) {
  let start = Instant::now();
  let mut aggregator = ChangeAggregator::new(debounce_ms);

  while !stop.load(Ordering::Acquire) {
    let wait = next_wait(aggregator.deadline_ms(), elapsed_ms(start));
    match rx.recv_timeout(wait) {
      Ok(Ok(event)) => {
        let now_ms = elapsed_ms(start);
        record_event(root, &event, &mut aggregator, now_ms);
      }
      Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => break,
      Err(RecvTimeoutError::Timeout) => {}
    }

    if let Some(change) = aggregator.poll(elapsed_ms(start)) {
      on_change(change);
    }
  }
}

/// Watch `root` recursively and report debounced external edits to `on_change`.
///
/// Returns `None` when `root` cannot be watched (React swallows the error: live reload is off).
#[must_use]
pub fn watch_library_folder(
  root: &Path,
  debounce_ms: u64,
  on_change: Box<dyn Fn(LibraryChange) + Send>,
) -> Option<LibraryWatcher> {
  let (tx, rx) = mpsc::channel();
  let mut watcher = notify::recommended_watcher(tx).ok()?;
  watcher.watch(root, RecursiveMode::Recursive).ok()?;

  let stop = Arc::new(AtomicBool::new(false));
  let stop_flag = Arc::clone(&stop);
  let root_buf = root.to_path_buf();
  let thread = thread::spawn(move || {
    run_watch_loop(&root_buf, debounce_ms, &stop_flag, &rx, &*on_change);
  });

  Some(LibraryWatcher {
    stop,
    thread: Some(thread),
    _watcher: watcher,
  })
}
