# WIRE RUNBOOK: port one logic card from React to Rust (any executor)

For any agent with file and shell tools (haiku, sonnet, local Qwen, other agents, a person). Run
ONE card (absolute path, id NNN), report, stop; a reviewer checks. Under 100K context: only
`Size: base` cards, or use `QWEN-WIRE-RUNBOOK.md` (same stages, stricter reading).

## Fixed paths (copy exactly; never shorten, never use `..`)

- PY = `C:\Users\yahuariel\AppData\Local\Programs\Python\Python313\python.exe`
- WIRE = PY `C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\tools\wire.py`
- CTX = PY `C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\tools\ctx.py`
- React repo (READ ONLY): `C:\Users\yahuariel\Documents\Code\presenting-app`
- Rust repo: `C:\Users\yahuariel\Documents\Code\presenting-app-rs`

## Hard rules

1. Read: this file, your card, the React ranges and React test cases it lists, and the Rust files
   on its `File:` lines. Nothing else unless the card says so (no specs, no AGENTS.md, no images).
2. Edit only the card's `File:` files, with your edit/write tool. Never `sed`, never shell
   redirection (`>`), never `cargo fmt` (WIRE `check` formats), never git, never Cargo.toml,
   never the React repo, never `QUEUE.md`, STATUS, TEST_CASES or WORKLOG.
3. Tests first: write all tests, run WIRE `red NNN`; write code only after `red: ok`.
   After `red: ok`, never change a test to make it pass.
4. Test values come from the card. Never invent, round or "fix" one.
5. The same failure twice in a row, or 3 failed runs of one stage: go to step 7.
6. A command is refused (permission) or a tool is missing: stop and report the exact command.

## Step 1. Start

Run WIRE `start NNN`. Pass: last line `start: ok card=NNN ...`. FAILED: stop, report it.

## Step 2. Read

Read the card, then each React range under `## Read`, then the React test cases it names.
To find a symbol or its callers: CTX `show <name>` (also CTX `find <text>`), at most 5 calls.

## Step 3. Tests (red)

Do the card's `## Edits outside the new code` first (for example `pub mod x;` in `lib.rs`).
Write the tests inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` on the module, using exactly the card's test
names and values. If the tests need the new items to compile, add the card's signatures with
`todo!()` bodies. Run WIRE `red NNN`. Pass: `red: ok`.
FAILED "already pass or no test matched": test names must sit under the card's `Filter:` path,
and the module must be declared (step 3, first line).

## Step 4. Implement (green)

Port the React lines into the card's signatures, exactly as given. Rules: 2-space indent; `///`
doc on every `pub` item (`# Errors` section when it returns `Result`); no `unwrap()`/`expect()`
outside tests; snake_case names; serde structs keep `#[serde(rename_all = "camelCase")]`;
follow `## Port notes`; nothing from `## Out of scope`. Run WIRE `green NNN`.
FAILED: read the errors, fix the code (not the tests), run again.

## Step 5. Check

Run WIRE `check NNN` (rustfmt on card files, clippy `-D warnings`, crate tests; 1-3 minutes).
FAILED: fix what it prints, only in card files, run again.

## Step 6. Done

Run WIRE `done NNN`. Pass: `done: ok`, go to step 8. FAILED "files changed outside": step 7.

## Step 7. Give up

Run WIRE `restore NNN`, then report `result: blocked`.

## Step 8. Report (exactly these lines, then stop)

```text
CARD NNN <card title>
executor: <your agent/model name>
result: done | blocked
red: <the `test result:` line printed by `red`>
green: <the `test result:` line printed by `green`, or "-">
files: <lines printed by `done`, or "restored">
reason: <only if blocked: step, command, last 10 output lines>
```

Do not start another card. Do not edit other code. Do not commit.
