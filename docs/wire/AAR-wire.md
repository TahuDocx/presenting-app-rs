# AAR: logic wiring (PLAN-wire.md)

One dated section per milestone of `PLAN-wire.md`.

## 2026-12-20: card writing for rows 041-078 (step W2-3)

**Event**: Lead wrote the wire cards for waves 2-3 (infra + services), rows 041-078.
**Date**: 2026-12-20, one session.
**Participants**: User (request), Opus main thread (card writer, tier lead).

---

### 1. What Was Expected?

**Goals/Objectives**
- Every queue row 041-078 has a card file and status `todo`.

**Plan**
- Per row: read React source + test, run the test green, write signatures + test list with
  tool-computed values, follow `CARD-TEMPLATE.md` size rules.

**Success Criteria**
- All cards parse with `wire.parse_card`; <= 3 files each; React tests green; no recalled values.

**Assumptions**
- One card per queue row; types the services need already exist in core.

---

### 2. What Actually Happened?

**Timeline**
| Time | Event |
|------|-------|
| start | Checked other sessions (idle since 12-19), ran 23 React test files: 91 passed |
| early | 041-051 written; 042 and 046 moved to core because their types belong in core |
| middle | Found `services/search.ts` (703 lines) had no rows but storage/presentations call it: added 158-161; 078 moved to core |
| middle | Found song/presentation/backup request types missing in core: added 162 |
| late | Deps added (notify 9, zip 9, rand 0.10, rusqlite in services); dry runs of zip, rand, notify, templates fixture |
| end | QUEUE updated by script (38 rows + 6 new); card check script: 44 parse, 0 bad |

**Outcomes**
- 44 cards `todo` (38 planned + 157-162). 35 `large`, 9 `base`.

**Compared to Expected**
| Expected | Actual | Gap |
|----------|--------|-----|
| 38 cards | 44 cards | +6 rows (hidden search service, missing types, font I/O split) |
| cards in queue crate | 5 rows retargeted to core | pure logic placed where ports can reach it |
| base-size cards for small models | 35 large | most service cards exceed base limits; Qwen 64K can run only 9 |

---

### 3. Why the Difference?

**What Went Well** (sustain these)
| Success | Contributing Factors |
|---------|---------------------|
| zip 9 `name()` -> `Result` caught before any executor run | dry run of every API a card names |
| media collections rule fixed (defaults only for empty raw list) | re-reading React line by line while writing port notes |
| byte compatibility of zips proven both ways | node + Rust round trip |

**What Didn't Go Well** (improve these)
| Problem | Root Cause |
|---------|-----------|
| `sed -i` on a scratch file | habit; rule says Write even for scratch |
| QUEUE.md turned CRLF by `Path.write_text` | Windows text-mode newline translation |
| WORKLOG anchored on `Next Steps` | known lesson not checked at the moment of the Edit |
| A muddled test line in card 064 (thinking aloud) | wrote while reasoning; caught on re-read |

**Surprises**
- Queue planned 2026-12-18 had no rows for `services/search.ts`.
- Rust `f64` fields write `64.0` where React writes `64`.

---

### 4. What Do We Do Next?

- User decisions: Bible files for the Rust app; whether integral JSON numbers must print as `64`.
- Run cards in dependency order: core first (162, 042, 046, 051, 075, 078, 158), then infra,
  then services; review each against React source, not only its tests.
- Card writers: grep React callers of each module before planning rows (would have found search.ts).

## 2026-12-20: wiring cards 155 and 040-051 (Helium)

**Event**: Wired 13 cards (`155` + `040`–`051`) sequentially using `wire-executor` subagents on Gemini Helium (Medium for `small`, High for `mid` card `049`).
**Date**: 2026-12-20, one session.
**Participants**: User (request), Neon/orchestrator (review + gates), Helium `wire-executor` subagents (one per card).

---

### 1. What Was Expected?

**Goals/Objectives**
- Complete cards `155` (prerequisite for `049`) and `040`–`051` with strict stub-first TDD (`red` -> `green` -> `check` -> `done`).
- Review every card against its spec and the React source before advancing.
- Pass workspace `rustfmt`, `clippy -D warnings`, and `cargo test --workspace`.

---

### 2. What Actually Happened?

**Outcomes**
- 13/13 cards `done` on first attempt: `155`, `040`, `042`, `046`, `051` (`presenting-core`) and `041`, `043`, `044`, `045`, `047`, `048`, `049`, `050` (`presenting-infra`).
- `rustfmt --edition 2024 --check` on all 15 touched `.rs` files: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo test --workspace --quiet`: exit 0, 348 passed, 0 failed (ran outside sandbox for `skia-bindings` prebuilt binary download).
- `docs/wire/QUEUE.md`: 13/13 target rows `done`, 0 CRLF.

**Compared to Expected**
| Expected | Actual | Gap |
|----------|--------|-----|
| 13 cards `done` | 13 cards `done` | none |
| Zero rework | 0 blocked, 0 tier bumps | minor banner nit in `fonts.rs` (`Rank: 1 -> 0`) fixed by lead |
| Workspace tests in sandbox | `skia-bindings` blocked on network | ran once with `BypassSandbox: true`, 348 passed |

---

### 3. Why the Difference?

**What Went Well** (sustain these)
| Success | Contributing Factors |
|---------|---------------------|
| All 13 cards first-try green | explicit MSVC env prefix, pinned `wire.py` path, numbered stub-first briefs |
| Real `ffmpeg`/`ffprobe` & SQLite tests passed in sandbox | `ffmpeg` 8.1.2 already on `PATH` and `tempfile` isolation |
| Subagents caught minor clippy/API issues themselves | `041` (`collapsible_if`), `043` (`type_complexity`), `044` (`zip` v9 `name()`), `049` (`drop_non_drop`) |

**What Didn't Go Well** (improve these)
| Problem | Root Cause |
|---------|-----------|
| `wire.py` needed manual MSVC env prefix in sandbox | sandbox blocks COM/Registry VS discovery |
| `cargo test --workspace` failed inside sandbox on `skia-bindings` | updated `Cargo.lock` changed fingerprint; sandbox blocks GitHub download |

---

### 4. What Do We Do Next?

- Wire remaining `todo` cards in dependency order: core (`153`, `154`, `162`, `075`, `078`, `158`), infra (`157`), then services (`052`–`074`, `076`, `077`, `159`–`161`).
- Keep changes uncommitted until user confirms.
