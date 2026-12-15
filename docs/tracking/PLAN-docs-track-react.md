# Plan: design source of truth moves from FigCraft to `presenting-app`

> Entries dated 2026-12-15 or earlier may name `design/` or FigCraft. That folder was removed on 2026-12-15; the UI reference is now `../presenting-app`.
Date: 2026-12-15. Status: done

Goal: every live rule and spec names the implemented React app `../presenting-app` (not
`design/presenting-app.figcraft`) as the UI/design reference.
Done when: `git grep -in figcraft` on live docs shows no rule that requires FigCraft, and the diff
of `crates/` and `design/` is byte-identical before and after.
Constraints: docs only; no code edits; `design/` stays on disk and in git; history entries
(`WORKLOG.md`, `STATUS.md` Done, older `PLAN-*.md`) keep their wording.

Decisions:
- Point at source files (`src/renderer/`, `src/remote/`, `src/shared/`) over preview PNGs: the
  PNGs contain details React never shipped. Switch if the React repo is retired.
- Keep `design/` over deleting it: deletion is not reversible from the working tree and was not asked.

## Steps
- [x] 1. Edit live docs: `AGENTS.md`, `CLAUDE.md`, `README.md`, `docs/specs/{DESIGN,PLAN,PHASES,CONVENTION,STACK_COMPARISON}.md`, `docs/history/DECISIONS.md`, `docs/tracking/{STATUS,TEST_CASES,WORKLOG}.md`.
  - Check: `git grep -in figcraft` lists only history, anti-reference examples and `design/`.

Stop and ask if: a doc changes underneath the edit, or a rule has no React equivalent.
