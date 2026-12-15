# Plan: port presenting-app spec changes (2026-12-06 → 2026-12-14) into rs docs
Date: 2026-12-15. Status: done

Goal: rs spec docs carry every decision/spec change made in `../presenting-app` since `23cf0aa`.
Done when: `grep` of rs `*.md` finds `slideBackgrounds`, `lastPresentedAt`, `defaultSongEmptySlide`,
`clickerRejection`, `M9.1`, `M33.4`, `M35.1`, `M45`, `Ctrl/Cmd+F5`; no bare `F5` countdown binding left.
Constraints: Rust idiom (`snake_case` fields, crate paths); no Electron-only details (CSS, tsc, `fs.watch`).

Facts:
- Source diff: `git diff 23cf0aa HEAD -- AGENTS.md docs/specs` in `../presenting-app`: verified.
- rs docs untouched since 2026-12-06: verified (mtimes).
- Sibling `MediaRecord.loop` is uncommitted (M5-4 manual pending): verified `git status`.
Decisions:
- ~~Keep `M9.1` as its own milestone~~ → changed 2026-12-15: user chose to fold `M9.1` v2 layout into `M1` (D13 Transformed).
- Skip uncommitted `loop` field: not settled. Port once sibling commits it.
- Skip sibling Phase Review Log statuses: rs has not built any phase.
Left out:
- Electron-only Lessons (CSS classes, tsc configs, `-webkit-user-drag`): no Rust analogue.

## Steps
- [x] 1. PLAN.md: settings, Song model, catalog B/C/L/M/N, M6/M6.1/M9.1/M11/M23.2/M33/M18/M19/M14/M15/M33.4/M35.1/M36.2/M38.2/M45, build order, F5.
- [x] 2. PHASES.md: build order, phase 1–3 bullets, phase 10, deferred decisions section.
- [x] 3. DESIGN.md, DECISIONS.md (D1, D2, D13 + D24–D28), AGENTS.md, DEPENDENCIES.md, PRODUCT/STATUS/TEST_CASES F5 refs.
- [x] 4. Done-check grep; WORKLOG entry.

Stop and ask if: a source change conflicts with an rs-specific decision.
