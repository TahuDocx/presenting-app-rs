# Card 017: apply saved timer names to the timer list
Milestone: M10 (`core::timer_names`: `applyTimerNames`)
Tier: small
Size: base
Crate: presenting-core
Filter: timer_names::tests::apply_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\timer_names.rs

Needs card 015 done (`create_default_timers`, used by the tests). `normalize_timer_name`, `with_timer_name` and
`resolve_timer_label` already exist in this file; do not change them.

## Goal
`apply_timer_names(timers, defaults, names)` labels each timer with its saved name, else the default
timer's label with the same id, else its own label, exactly like React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\timer-names.ts lines 36-48: `applyTimerNames` (doc comment starts at line 36, function at 39)
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\timer-names.test.ts lines 22-32
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\017-apply-timer-names.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the body)
Add to the top `use` lines of timer_names.rs: `use crate::types::TimerState;`
Add after `resolve_timer_label`, before `#[cfg(test)]`:

    /// Label each timer with its saved name, else the label of the same id in `defaults`, else its own.
    /// A saved name that is an empty string still wins (React `??`, not `||`).
    #[must_use]
    pub fn apply_timer_names(
      timers: &[TimerState],
      defaults: &[TimerState],
      names: &BTreeMap<String, String>,
    ) -> Vec<TimerState>

## Tests
Write first, inside the existing `mod tests` (the module has no `allow` line; add
`#[allow(clippy::unwrap_used, clippy::expect_used)]` above `mod tests` only if clippy needs it). Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\017-apply-timer-names.tests.rs.txt`
exactly (it is part of this card). Names (both start with `apply_`):
- `apply_saved_names_and_restore_defaults_for_the_rest`: React lines 22-32 (labels `Pre-Service`, `Start 10:00`, `Message`, `System Clock`),
  only the label changes, and a `Doors` rename.
- `apply_edge_values_match_react`: empty saved name wins; id without default keeps its own label; no label stays `None`; the default's label
  beats the timer's own; a default without a label falls back to the timer's own.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/timer-names.test.ts` on 2026-12-18: `Tests  3 passed (3)`.
Edge labels: `timer-names.ts` and `timers.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/shared/timer-names.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
`applyTimerNames` called on seven inputs, labels printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes both tests.

## Port notes
- `names[timer.id] ?? defaults.find(..)?.label ?? timer.label` is
  `names.get(&timer.id).cloned().or_else(|| defaults.iter().find(|d| d.id == timer.id).and_then(|d| d.label.clone())).or_else(|| timer.label.clone())`.
  Do not filter empty strings (that is what the older `resolve_timer_label` does; this function must not).
- Result: `TimerState { label, ..timer.clone() }` for each timer, same order.

## Edits outside the new code
- None.

## Out of scope
- Loading names from settings, `with_timer_name`, `normalize_timer_name` (TS `slice` counts UTF-16 units, the existing Rust counts chars: not this card), Cargo.toml.
