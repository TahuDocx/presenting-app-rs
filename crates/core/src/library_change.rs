//! library_change -- Pure library path classification and clock-driven change aggregation.
//! Layer: core  Rank: 0 (no fs, threads, notify, or timers)
//! Invariant: paths emitted by `ChangeAggregator::poll` are POSIX `/`-separated, deduplicated,
//! sorted, and exclude temp files, self-writes, and anything recorded after `dispose`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Default quiet period (in milliseconds) before a batch of library changes flushes.
pub const DEFAULT_DEBOUNCE_MS: u64 = 300;

/// Content category owning a library-relative path's first segment.
///
/// Variants are declared in alphabetical order so derived `Ord` matches JavaScript string sort
/// of their lowercase serialized names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryChangeKind {
  /// Media files under `media/` or the `media.json` index.
  Media,
  /// Any other path inside the library root.
  Other,
  /// Service playlists under `playlists/`.
  Playlists,
  /// Presentations under `presentations/`.
  Presentations,
  /// Songs under `songs/`.
  Songs,
  /// Templates under `templates/`.
  Templates,
}

/// One debounced batch of external library-folder edits (paths relative to root, `/`-separated).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryChange {
  /// Sorted unique content kinds represented by `paths`.
  pub kinds: Vec<LibraryChangeKind>,
  /// Sorted unique POSIX-normalized relative paths.
  pub paths: Vec<String>,
}

/// Normalize a relative path to POSIX `/` separators, dropping empty segments.
#[must_use]
pub fn to_posix_path(relative_path: &str) -> String {
  relative_path
    .split(['/', '\\'])
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("/")
}

/// Map a library-relative path (either separator) to the content kind owning its first segment.
#[must_use]
pub fn classify_library_path(relative_path: &str) -> LibraryChangeKind {
  let posix = to_posix_path(relative_path);
  let first_segment = posix.split('/').next().unwrap_or("");
  match first_segment {
    "songs" => LibraryChangeKind::Songs,
    "presentations" => LibraryChangeKind::Presentations,
    "templates" => LibraryChangeKind::Templates,
    "playlists" => LibraryChangeKind::Playlists,
    "media" | "media.json" => LibraryChangeKind::Media,
    _ => LibraryChangeKind::Other,
  }
}

/// Return `true` when `posix_path` matches the atomic-write temp pattern `/\.tmp(\.|$)/`.
#[must_use]
pub fn is_temp_file_path(posix_path: &str) -> bool {
  let bytes = posix_path.as_bytes();
  posix_path
    .match_indices(".tmp")
    .any(|(i, _)| matches!(bytes.get(i + 4), None | Some(b'.')))
}

/// Clock-driven debouncer that collects raw watcher paths and yields sorted `LibraryChange` batches.
#[derive(Debug, Clone, Default)]
pub struct ChangeAggregator {
  debounce_ms: u64,
  pending: BTreeSet<String>,
  deadline_ms: Option<u64>,
  disposed: bool,
}

impl ChangeAggregator {
  /// Create an empty aggregator that flushes after `debounce_ms` milliseconds of quiet.
  #[must_use]
  pub fn new(debounce_ms: u64) -> Self {
    Self {
      debounce_ms,
      pending: BTreeSet::new(),
      deadline_ms: None,
      disposed: false,
    }
  }

  /// Record a raw library-relative path at `now_ms`, ignoring temp files, self-writes, and empty paths.
  pub fn record(&mut self, relative_path: &str, now_ms: u64, is_self_write: &dyn Fn(&str) -> bool) {
    if self.disposed {
      return;
    }
    let posix_path = to_posix_path(relative_path);
    if posix_path.is_empty() || is_temp_file_path(&posix_path) || is_self_write(&posix_path) {
      return;
    }
    self.pending.insert(posix_path);
    self.deadline_ms = Some(now_ms.saturating_add(self.debounce_ms));
  }

  /// Return the flushed batch when `now_ms` has reached the active deadline, or `None` otherwise.
  pub fn poll(&mut self, now_ms: u64) -> Option<LibraryChange> {
    let deadline = self.deadline_ms?;
    if now_ms < deadline {
      return None;
    }
    self.deadline_ms = None;
    if self.pending.is_empty() {
      return None;
    }
    let paths: Vec<String> = std::mem::take(&mut self.pending).into_iter().collect();
    let kinds: Vec<LibraryChangeKind> = paths
      .iter()
      .map(|p| classify_library_path(p))
      .collect::<BTreeSet<_>>()
      .into_iter()
      .collect();
    Some(LibraryChange { kinds, paths })
  }

  /// Return the current flush deadline in milliseconds, if a batch is pending.
  #[must_use]
  pub fn deadline_ms(&self) -> Option<u64> {
    self.deadline_ms
  }

  /// Permanently drop pending paths and ignore all future `record` and `poll` calls.
  pub fn dispose(&mut self) {
    self.disposed = true;
    self.pending.clear();
    self.deadline_ms = None;
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn change_classify_first_segment() {
    assert_eq!(
      classify_library_path("songs/amazing-grace/lyrics.txt"),
      LibraryChangeKind::Songs
    );
    assert_eq!(
      classify_library_path("songs\\amazing-grace\\song.json"),
      LibraryChangeKind::Songs
    );
    assert_eq!(
      classify_library_path("presentations/notices/presentation.json"),
      LibraryChangeKind::Presentations
    );
    assert_eq!(
      classify_library_path("templates/lower-third.json"),
      LibraryChangeKind::Templates
    );
    assert_eq!(
      classify_library_path("playlists/sunday.json"),
      LibraryChangeKind::Playlists
    );
    assert_eq!(
      classify_library_path("media/loop.mp4"),
      LibraryChangeKind::Media
    );
    assert_eq!(
      classify_library_path("media.json"),
      LibraryChangeKind::Media
    );
    assert_eq!(
      classify_library_path("settings.library.json"),
      LibraryChangeKind::Other
    );
    assert_eq!(
      classify_library_path("media.json/x"),
      LibraryChangeKind::Media
    );
    assert_eq!(classify_library_path("Songs/a"), LibraryChangeKind::Other);
    assert_eq!(classify_library_path("/songs/a"), LibraryChangeKind::Songs);
    assert_eq!(classify_library_path("mediax"), LibraryChangeKind::Other);
  }

  #[test]
  fn change_posix_and_temp() {
    assert_eq!(to_posix_path("\\songs\\\\a/"), "songs/a");
    assert_eq!(to_posix_path("a//b\\\\c"), "a/b/c");
    assert_eq!(to_posix_path(""), "");
    assert_eq!(to_posix_path("///"), "");

    assert!(is_temp_file_path("songs/a.json.tmp"));
    assert!(is_temp_file_path("songs/a.json.tmp.1.2"));
    assert!(!is_temp_file_path("songs/a.tmpx"));
    assert!(!is_temp_file_path("tmp/a"));
    assert!(!is_temp_file_path("songs/x.tmp/y"));
  }

  #[test]
  fn change_flushes_once_per_quiet_period() {
    let no_self = |_: &str| false;
    let mut agg = ChangeAggregator::new(200);

    agg.record("songs/a/lyrics.txt", 0, &no_self);
    agg.record("songs/a/lyrics.txt", 150, &no_self);
    agg.record("playlists/sunday.json", 150, &no_self);
    assert_eq!(agg.poll(300), None);
    assert_eq!(
      agg.poll(360),
      Some(LibraryChange {
        kinds: vec![LibraryChangeKind::Playlists, LibraryChangeKind::Songs],
        paths: vec![
          "playlists/sunday.json".to_string(),
          "songs/a/lyrics.txt".to_string(),
        ],
      })
    );
    assert_eq!(agg.poll(361), None);

    agg.record("media.json", 360, &no_self);
    assert_eq!(
      agg.poll(570),
      Some(LibraryChange {
        kinds: vec![LibraryChangeKind::Media],
        paths: vec!["media.json".to_string()],
      })
    );
  }

  #[test]
  fn change_ignores_temp_self_writes_and_after_dispose() {
    let is_self_write = |p: &str| p == "songs/b/song.json";
    let mut agg = ChangeAggregator::new(100);

    agg.record("songs/b/song.json.tmp.123.456.1", 0, &is_self_write);
    agg.record("songs/b/song.json", 0, &is_self_write);
    assert_eq!(agg.poll(150), None);
    assert_eq!(agg.deadline_ms(), None);

    agg.record("songs/c/lyrics.txt", 150, &is_self_write);
    agg.dispose();
    assert_eq!(agg.poll(300), None);

    agg.record("songs/d/x", 300, &is_self_write);
    assert_eq!(agg.poll(1000), None);
  }

  #[test]
  fn change_kinds_serialize_lowercase() {
    let change = LibraryChange {
      kinds: vec![LibraryChangeKind::Media, LibraryChangeKind::Other],
      paths: vec!["a".into()],
    };
    assert_eq!(
      serde_json::to_string(&change).unwrap(),
      r#"{"kinds":["media","other"],"paths":["a"]}"#
    );
  }
}
