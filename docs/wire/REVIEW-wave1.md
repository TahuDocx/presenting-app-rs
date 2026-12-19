# Wave-1 card review notes (2026-12-18, for the next session)

## Status after opus review (2026-12-18): all 41 wave-1 rows `todo`

Combined dry run: core scratch `208 passed`, ui scratch `24 + 10 passed`, 039 `1 passed`; all card
signatures/fields and 14 companion test files present verbatim; filters unique. Fixes: 028 uses
`media::MediaKind` (dep 151); companion files named in `## Read`; 016 absolute paths; 019 deps
144, 145; 036 dep 145; new fix card 155 (`MEDIA_FAILED` -> `FFMPEG_FAILED` serde rename).
Lead check: 41 todo / 152 rows parse / tool tests OK / ui Cargo.toml +1 dev-dep line.

Run order (start every card BY ID; `wire.py` does not check deps; one card at a time):
144, 145, 151, 152, 150, 008, 009, 010, 011, 012, 013, 015, 016, 146, 017, 018, 019, 020, 021,
022, 023, 024, 025, 026, 027, 028, 029, 030, 031, 032, 033, 034, 153, 035, 155, 154, then
014, 036, 037, 038, 039 (039 tier mid).
Qwen-sized: only 017 (base); 025, 153 borderline.

Progress (stopped by user after 010, 2026-12-18): done 144, 145, 151, 152, 150, 015 (haiku),
017 (Qwen, ~7 min, tests verbatim), 008, 009, 010 (haiku), 011 (Qwen code, never reached green;
lead fixed 4 React edge divergences, 2026-12-19), 016 (Qwen broke timers.rs: nested `pub mod`,
truncated; restored; haiku redid it, tests verbatim, logic = React), 012, 146 (haiku, tests
verbatim, logic = React), 013 (haiku, same), 018 (Qwen ~16 min, all steps; lead fixed 2 React
divergences: running-status check, elapsed clamp), 019 (haiku, test values = card, logic = React).
020, 021, 022, 023, 024 (haiku; 024 rerun after first run skipped red and self-restored; all
logic = React). NEXT: 025, then
018, 019 ... per the run order. Companion tests verified with
`scratchpad\cmp_tests.py <companion> <rust file>` (144, 145, 008, 009, 010, 017 all match).
Still to do: sonnet value review of 150/151/152 (no companion); 145 red had 1 of 2 tests passing
before code (check why). Gates: clippy (excl. presenting-app) clean, 143 tests pass;
`presenting-app` bin failed to link (LNK1140/LNK1318, likely lock by the parity session; retry).
User 2026-12-18: all defaults accepted (no split, JSON-only rename, scopes as carded); haiku
runs from 144; Qwen tries 017 (after 015/016/146).
Former open user decisions: split 015 (~450 lines)? · 155 keeps Rust name `MediaFailed` (JSON only) or
rename `FfmpegFailed` + specs? · 018 ports 2 of 5 fns · timers ignore DST · 12h `PM` vs `pm` ·
014 shifted digits -> none · 154 own `RecoveryDeckKind` vs reuse `DeckItemKind`.

Writers (sonnet) finished A (008-018 + 144-146) and B (019-029); C (030-039 + 150-154) pending at
time of writing. Nothing reviewed yet; all rows still `plan`. Writer claims, not verified.

## To do at review

1. Read each card; check every companion `NNN-*.tests.rs.txt` (writer A) is named in the card's
   `## Read` and `## Tests` by absolute path (runbook lets the executor read only named files).
2. Combined dry run: one scratch crate, all wave-1 cards in queue order (A, B, C together) to catch
   type clashes between writers. Known risks: `MediaKind` (B card 028 in `core::types` vs C card
   151 media types); `ConfidenceLayout` (B card 029).
3. Add QUEUE rows: 144 content-types (deps -), 145 song-types (deps 144), 146 timer-adjust
   (deps 016), plus C's new type rows. Fix deps below. Then `plan` -> `todo`.

## Deps that differ from QUEUE (writer claims)

- A: 008 deps 006, 144 · 010 deps 008, 144, 145 · 013 deps 011, 012 · 014 deps 011, 012 ·
  016 deps 015 · 017 deps 015 · 018 deps 007 only.
- B: 019 deps 144 · 020 deps 019, 144 · 025 deps 144 only (not 022) · 026 deps 025, 022 (022 makes
  `geometry::{round4, clamp}` `pub(crate)`) · 027 deps 025, 026, 144 · 028, 029 none.

## Scope decisions to confirm with the user

- 018: only `computeTimerDisplayMs`, `formatStageTimer` ported. `buildCrossItemNextPreview` needs a
  new card after 020 + ServiceItem type. `detectLocaleUses12Hour`/`formatLocaleClock` (OS `Intl`)
  replaced by `core::timers::format_local_clock(now, utc_offset_minutes, ClockFormat, os_uses_12h)`;
  12h text `03:05:09 PM` vs React en-GB `pm`.
- 015/016/146: take `utc_offset_minutes: i32`; DST ignored.
- 014: `route_key` unchanged; adds `chord_to_event`, `resolve_chord_action`; full keymap wiring in
  119/135. Shifted digits (`!`) resolve to None (no physical key code).
- 029: only `ConfidenceLayout`, `default_stage_layout`, `default_confidence_layout` (rest exist).
- 025: no clone function (Rust `.clone()`).
- Existing Rust: `normalize_timer_name` counts chars, TS counts UTF-16 units (not fixed).

## Writer C (030-039 + 150-154), finished

- New type cards: 150 service-types (deps 151, 152), 151 media-types (none), 152 bible-types
  (none), 153 remote-countdown (split from 034; deps 034, 030), 154 recovery-snapshot (none).
- Deps: 030 -> 150 · 031, 032, 033, 036 + 144 · 033 + 152 · 034 -> 150 (not 030) · 037 -> 036,
  151 · 054 -> 154 (not 035) · 035 scope = error formatting + tags only.
- Card 036 needs `serde_json.workspace = true` in `crates/ui` `[dev-dependencies]` (lead adds).
- 039 audit: output_diff complete; one library-settings round-trip gap (endOfDeckAction advance,
  initialOutput logo, versesPerSlide 2, showVerseNumbers false).
- C used a stand-in `DeckKind`; A's 144 names it `DeckItemKind`. Check C cards.
- 030 `service_item_id_from_uuid(uuid)` (caller gives UUID); 036 `formatLastUsed` takes epoch ms +
  UTC offset (no ISO parse); 154 takes `saved_at: &str`.

## Lead decisions (2026-12-18)

- `MediaKind`: card 151 (`core::media`) owns it; card 028 must import `crate::media::MediaKind`
  and depend on 151.
- `AppErrorCode::MediaFailed` serializes `MEDIA_FAILED`, TS says `FFMPEG_FAILED`: TS wins (disk/
  protocol compatibility constraint); needs a fix card on `core::error`.
- ui `serde_json` dev-dependency: allowed (already a workspace dep).

## Size outliers

- 015 ~450 lines with tests (split `format_local_clock`/`format_timer_clock` out; needs a new id).
- 008 ~400 lines; 026 ~140 card lines; 144 long (type definitions).

## Scratch (vectors, reference bodies)

`C:\Users\yahuariel\AppData\Local\Temp\claude\s\461172047037\scratchpad\writer{A,B,C}` (may be
cleared by a reboot).
