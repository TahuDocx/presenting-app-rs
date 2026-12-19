# Plan: Qwen logic-wiring workflow + graphify on both repos
Date: 2026-12-18. Status: done (steps 1-5; wire.ps1 became wire.py: pure logic needed unit tests
and PowerShell 5.1 mangles quoted args)

Goal: let the local Qwen3.5 9B agent (opencode, 64K context) port logic from `../presenting-app`
into this workspace one small card at a time, with a code graph of both repos to look up relations.

Done when:
- `graphify-out/graph.json` exists in both repos (code only, no LLM pass) and
  `python docs/wire/tools/ctx.py <symbol>` prints a <= 60-line answer from both graphs.
- `docs/wire/QWEN-WIRE-RUNBOOK.md` (< 100 lines), `CARD-TEMPLATE.md`, `QUEUE.md`, one sample card
  and `tools/wire.ps1` exist; `wire.ps1 -stage gate` runs green on the current tree.

Constraints:
- Qwen reads only: the runbook, one card, `ctx.py` output, and the line ranges the card names.
- Never edit React source; React graph output stays out of its git (`.git/info/exclude`).
- Milestone order from `docs/specs/PLAN.md`; TDD; 2-space indent; no sed; no cargo fmt -p.

Facts:
- graphify 0.8.25 installed as uv tool; `graphify update <path>` = AST only, no LLM: verified (`graphify --help`).
- `.rs .ts .tsx` supported, `.slint` not: verified (`graphify.detect.CODE_EXTENSIONS`).
- `.graphifyignore` + `.gitignore` respected: verified (string present in `graphify.detect`).
- opencode model `llamacpp/qwen`, context 65536: verified `~/.config/opencode/opencode.json`.
- Existing parity runbook pattern (scripts check, Qwen runs stages): verified `docs/compare/2026-12-17/rounds/QWEN-RUNBOOK.md`.
- React repo on `style/design-match`, dirty tree (user work): verified `git status`.

Decisions:
- Cards written by the reviewer (Claude/user), Qwen only executes: a 9B model cannot scope safely.
  Switch if Qwen proves reliable on 5+ cards.
- Small `ctx.py` CLI over graph.json instead of the graphify MCP server: one shell call, bounded
  output, no tool-schema overhead for a 9B model. Switch if opencode MCP proves stable with Qwen.
- One graph per repo (not merged): React and Rust symbol names differ; `ctx.py` searches both.

Left out:
- Semantic (LLM) graphify pass over docs: costly, code relations are what Qwen needs.
- Cards beyond one sample: which milestone to queue is the user's call.

## Steps
- [ ] 1. Spike: `graphify update` on both repos, check node counts and that `.rs`/`.tsx` symbols appear.
- [ ] 2. `docs/wire/tools/ctx.py` (TDD on a tiny fixture graph) + `.graphifyignore`/exclude entries.
- [ ] 3. `docs/wire/tools/wire.ps1` stages: gate, red, green, check, diff.
- [ ] 4. Runbook, card template, queue, sample card.
- [ ] 5. Dry-run the stages; WORKLOG entry.

Stop and ask if: graphify writes outside `graphify-out/`, a stage fails twice, React tree changes.
