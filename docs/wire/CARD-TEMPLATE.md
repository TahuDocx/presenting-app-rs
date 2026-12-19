# How to write a wire card (for the card writer: `mid` or `lead` tier, never the executor)

Executors (haiku, local Qwen3.5 9B, sonnet, other agents) cannot be trusted to scope work, pick
numbers, or recover from a vague card. Every decision is made here, before the card is queued.

Any executor runs cards with `WIRE-RUNBOOK.md` (small-context agents may use
`QWEN-WIRE-RUNBOOK.md`); tiers and roles are in `PLAN-wire.md`. The writer is `mid` or `lead`,
never the agent that will run the card.

## Size rules (split the card if any fails)

- One crate, at most 3 `File:` lines, one outcome.
- `Size: base` (any executor, also < 100K context such as Qwen 64K): React to read at most ~120
  lines in total; new Rust at most ~150 lines including tests; card text under ~60 lines.
- `Size: large` (executors with >= 100K context only): React to read at most ~400 lines (source +
  its test file); new Rust at most ~300 lines including tests; card text under ~120 lines.
- React ranges are exact absolute paths and line ranges
  (get them with `python docs\wire\tools\ctx.py show <symbol>`).
- `Tier:` copies the queue row's tier (`small`, `mid`, `lead`).
- Pure logic first; a UI-wiring card only after its logic card is `done`, and it names every
  Slint property and callback exactly.
- Test vectors are computed by a tool (run the React function or its vitest file), never recalled.
  Write which command verified them (vitest: see `PLAN-wire.md` Facts for the node path).
- Dry-run the card before queuing: paste its `## Rust shape` code into a scratch crate with a
  reference body and run every test value through it (`cargo run --offline`, 0 mismatches). A card
  whose given code does not compile costs a whole executor run. When the card gives only
  signatures and the test values come from a React test file run green, the dry run is optional.
- Executors never edit Cargo.toml: add any new dependency yourself (after the user approves it)
  before setting the card to `todo`.
- Follow `docs/specs/PLAN.md` milestone order unless the user says otherwise.

## After writing

1. Add a row to `QUEUE.md` with status `todo` (or `hold` while it waits for a decision).
2. After the executor reports `done`: check its report has the `red` and `green` lines, compare
   every test value with the card, review the diff, run `cargo clippy --workspace --all-targets
   -- -D warnings` and `cargo test --workspace`, update STATUS/TEST_CASES/WORKLOG. Executors do
   not touch trackers. Two failed attempts: raise the card's tier by one.
3. After `blocked`: read the reason; fix the card (usually too big or a vague step), set `todo` again.

## Template (copy below this line)

```markdown
# Card NNN: <one-line outcome>
Milestone: <Mx, PLAN.md bullet it covers>
Tier: <small | mid | lead, from the QUEUE row>
Size: <base | large>
Crate: <presenting-core | presenting-infra | presenting-ui | presenting-app>
Filter: <test-name filter that matches ONLY this card's tests, e.g. `slug::`>
File: <C:\absolute\path\new_file.rs> (new)
File: <C:\absolute\path\existing_file.rs>

## Goal
<one sentence: what works after this card>

## Read (React, read only, only these lines)
- <C:\Users\yahuariel\Documents\Code\presenting-app\src\...\file.ts> lines <a>-<b>: <symbol>

## Rust shape (copy signatures exactly)
    pub fn name(arg: &str) -> String

## Tests

Write first, in <path>, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` on the module.

- `<test_name>`: `name("in")` == `"out"`
Vectors verified: `<command run>` on <date>.

## Port notes
- <JS idiom> -> <Rust idiom>, one line each.

## Edits outside the new code
- <file>: add `<exact line>` after `<exact existing line>`.

## Out of scope
- <thing the executor must not do>
```
