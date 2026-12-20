# Card 042: library change types, path classify and a clock-driven change aggregator (core, pure)
Milestone: M6.1 (live reload of external library edits)
Tier: small
Size: large
Crate: presenting-core
Filter: library_change::tests::change_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\library_change.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`classify_library_path` and `ChangeAggregator` behave like React's `classifyLibraryPath` and
`createChangeAggregator`, with time passed in (`now_ms`) instead of `setTimeout`, so card 043
(infra, `notify`) only feeds paths and polls.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\watcher.ts lines 11-108
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 260-267
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\watcher.test.ts lines 18-85

## Rust shape (copy signatures exactly)
    pub const DEFAULT_DEBOUNCE_MS: u64 = 300;

    // Variants in alphabetical order so derived Ord equals JS string sort of the names.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum LibraryChangeKind { Media, Other, Playlists, Presentations, Songs, Templates }

    #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct LibraryChange { pub kinds: Vec<LibraryChangeKind>, pub paths: Vec<String> }

    #[must_use] pub fn to_posix_path(relative_path: &str) -> String
    #[must_use] pub fn classify_library_path(relative_path: &str) -> LibraryChangeKind
    #[must_use] pub fn is_temp_file_path(posix_path: &str) -> bool   // /\.tmp(\.|$)/

    #[derive(Debug, Clone, Default)]
    pub struct ChangeAggregator { debounce_ms: u64, pending: BTreeSet<String>,
      deadline_ms: Option<u64>, disposed: bool }
    impl ChangeAggregator {
      #[must_use] pub fn new(debounce_ms: u64) -> Self
      pub fn record(&mut self, relative_path: &str, now_ms: u64, is_self_write: &dyn Fn(&str) -> bool)
      pub fn poll(&mut self, now_ms: u64) -> Option<LibraryChange>
      #[must_use] pub fn deadline_ms(&self) -> Option<u64>
      pub fn dispose(&mut self)
    }

## Tests
Write first, at the end of library_change.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`. `no_self = |_: &str| false`.
- `change_classify_first_segment`: `songs/amazing-grace/lyrics.txt` Songs;
  `songs\\amazing-grace\\song.json` Songs; `presentations/notices/presentation.json`
  Presentations; `templates/lower-third.json` Templates; `playlists/sunday.json` Playlists;
  `media/loop.mp4` Media; `media.json` Media; `settings.library.json` Other; `media.json/x` Media;
  `Songs/a` Other; `/songs/a` Songs; `mediax` Other.
- `change_posix_and_temp`: `to_posix_path("\\songs\\\\a/")` == `"songs/a"`,
  `"a//b\\\\c"` -> `"a/b/c"`, `""` -> `""`, `"///"` -> `""` (Rust literals as written);
  `is_temp_file_path`: `songs/a.json.tmp` true, `songs/a.json.tmp.1.2` true, `songs/a.tmpx`
  false, `tmp/a` false, `songs/x.tmp/y` false.
- `change_flushes_once_per_quiet_period` (React lines 36-62), debounce 200: record
  `songs/a/lyrics.txt` at 0; at 150 record it again and `playlists/sunday.json`;
  `poll(300)` == None; `poll(360)` == `{kinds: [Playlists, Songs], paths:
  ["playlists/sunday.json", "songs/a/lyrics.txt"]}`; `poll(361)` == None; record `media.json`
  at 360; `poll(570)` == `{kinds: [Media], paths: ["media.json"]}`.
- `change_ignores_temp_self_writes_and_after_dispose` (React lines 64-84), debounce 100,
  `is_self_write = |p| p == "songs/b/song.json"`: record `songs/b/song.json.tmp.123.456.1` and
  `songs/b/song.json` at 0; `poll(150)` == None and `deadline_ms()` == None; record
  `songs/c/lyrics.txt` at 150; `dispose()`; `poll(300)` == None; record `songs/d/x` at 300;
  `poll(1000)` == None.
- `change_kinds_serialize_lowercase`: `serde_json::to_string(&LibraryChange{kinds: vec![Media,
  Other], paths: vec!["a".into()]})` == `{"kinds":["media","other"],"paths":["a"]}`.
Vectors verified: React watcher.test.ts 4 passed (vitest) 2026-12-20; posix/temp/classify extras
from node 26 (esbuild bundle of watcher.ts, the same regex and split) 2026-12-20.

## Port notes
- `to_posix_path`: split on `/` and `\`, drop empty parts, join with `/`.
- `classify_library_path`: first segment of `to_posix_path`; `songs`, `presentations`,
  `templates`, `playlists`, `media`, `media.json` map to their kind; anything else `Other`.
- `record`: ignore when disposed, when the posix path is empty, when `is_temp_file_path`, or when
  `is_self_write(&posix_path)` (the caller resolves it against the root). Else insert it and set
  `deadline_ms = Some(now_ms + debounce_ms)` (restart the timer).
- `poll`: `None` unless `deadline_ms` is `Some(d)` with `now_ms >= d`; then clear the deadline;
  if `pending` is empty return `None`, else take the sorted paths, kinds = sorted unique
  `classify_library_path` of each, clear `pending`, return the change.
- `dispose`: `disposed = true`, clear `pending` and the deadline.
- No regex needed: `is_temp_file_path` = some `.tmp` match index `i` where the next char after
  `i + 4` is `.` or the end.

## Edits outside the new code
- crates\core\src\lib.rs: add `pub mod library_change;` after `pub mod group_colors;`.

## Out of scope
- Threads, `notify`, the filesystem, the self-write map: card 043.
