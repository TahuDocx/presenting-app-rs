# Card 043: watch the library folder with notify and report debounced external edits (infra)
Milestone: M6.1 (live reload of external library edits)
Tier: small
Size: large
Crate: presenting-infra
Filter: watcher_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\watcher.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\tests\watcher.rs (new)

## Goal
`watch_library_folder` reports one `LibraryChange` per quiet period for edits made by other
programs and never for the app's own atomic writes, like React's `watchLibraryFolder`.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\watcher.ts lines 110-153
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\watcher.test.ts lines 87-122
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\library_change.rs (card 042:
  `ChangeAggregator`, `LibraryChange`, `DEFAULT_DEBOUNCE_MS`)
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\json.rs lines 60-90
  (`mark_self_write`, `was_self_write`)

## Rust shape (copy signatures exactly)
    /// Running watcher; dropping it stops the thread and the native watch (React's stop function).
    pub struct LibraryWatcher { stop: Arc<AtomicBool>, thread: Option<JoinHandle<()>>,
      _watcher: notify::RecommendedWatcher }
    impl Drop for LibraryWatcher { fn drop(&mut self) }   // set stop, join the thread
    /// `None` when `root` cannot be watched (React swallows the error: live reload is off).
    #[must_use]
    pub fn watch_library_folder(root: &Path, debounce_ms: u64,
      on_change: Box<dyn Fn(LibraryChange) + Send>) -> Option<LibraryWatcher>

## Tests
Write first, in `crates\infra\tests\watcher.rs` with `#![allow(clippy::unwrap_used,
clippy::expect_used)]`; `on_change` pushes into an `Arc<Mutex<Vec<LibraryChange>>>`.
- `watcher_reports_external_edit_once_and_skips_self_writes` (React lines 101-122): tempdir,
  create `songs/grace`; watch with debounce 150; sleep 200 ms; `mark_self_write(&root.join("songs")
  .join("grace").join("song.json"), SELF_WRITE_TTL)`, then `fs::write` that file `{}`; sleep
  500 ms; changes is empty. Write `songs/grace/lyrics.txt` = `Amazing grace`; wait up to 3000 ms
  (poll every 50 ms) for at least one change; sleep 400 ms; exactly 1 change, `kinds ==
  [LibraryChangeKind::Songs]`, `paths == ["songs/grace/lyrics.txt"]`.
- `watcher_missing_root_returns_none`: `watch_library_folder(&tempdir.join("nope"), 150, ..)`
  is `None`.
- `watcher_drop_stops_reporting`: watch a tempdir (debounce 100), sleep 200 ms, drop the
  watcher, write `songs/x.txt`, sleep 400 ms: changes empty.
Vectors verified: React watcher.test.ts 4 passed (vitest) 2026-12-20 (lines 101-122 real fs).

## Port notes
- `notify::recommended_watcher(tx)` with a `std::sync::mpsc` channel (notify 9.0; `tx` is a
  `Sender<notify::Result<notify::Event>>`), then `watcher.watch(root, RecursiveMode::Recursive)`
  (needs `use notify::Watcher;`); any error from either -> `None`. Dry run 2026-12-20:
  `recommended_watcher(tx)` compiles and returns Ok on this machine.
- One thread owns a `ChangeAggregator::new(debounce_ms)` and a start `Instant`; `now_ms` =
  elapsed millis. Loop until `stop` is set: `rx.recv_timeout(wait)` where `wait` = time left to
  `deadline_ms()` or 50 ms when none (at most 50 ms, so `stop` is seen fast).
- Each event path: skip if it is an existing directory (`path.is_dir()`, React lines 134-138);
  `strip_prefix(root)`, else skip; record the relative path as a string with
  `is_self_write = |posix| crate::json::was_self_write(&root.join(posix))`.
- After each wake: `if let Some(change) = aggregator.poll(now_ms) { on_change(change) }`.
- `Err(Disconnected)` or an event `Err` ends the loop (React closes on `error`).
- Drop: `stop.store(true)`, `thread.take().map(JoinHandle::join)`; ignore the join result.

## Edits outside the new code
- crates\infra\src\lib.rs: add `pub mod watcher;` after `pub mod paths;`.
- Cargo.toml: already done by the card writer (`notify` in the workspace and presenting-infra).

## Out of scope
- Library reload on a change (control state, card 090); Cargo.toml.
