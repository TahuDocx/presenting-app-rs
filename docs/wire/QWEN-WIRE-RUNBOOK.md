# QWEN WIRE RUNBOOK: port one logic card from React to Rust

You are the local Qwen agent. You do ONE card per run, then stop. Follow the steps in order.
Launch sentence (the user types it):
`Read C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\QWEN-WIRE-RUNBOOK.md and run it for card NNN.`
(NNN = the card id the reviewer gives, e.g. 017.)

## Fixed paths (copy exactly; never shorten, never use `..`)

- PY = `C:\Users\yahuariel\AppData\Local\Programs\Python\Python313\python.exe`
- WIRE = PY `C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\tools\wire.py`
- CTX = PY `C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\tools\ctx.py`
- React repo (READ ONLY): `C:\Users\yahuariel\Documents\Code\presenting-app`
- Rust repo: `C:\Users\yahuariel\Documents\Code\presenting-app-rs`

## Hard rules

1. Read only: this file, your card, CTX output, and the line ranges your card lists (read tool with
   offset and limit). Never read a whole big file, `docs\specs`, AGENTS.md, PLAN.md, or images.
2. Edit only the files on the card's `File:` lines, with the edit or write tool.
   Never `sed`, never shell redirection (`>`), never `cargo fmt`, never git commands, never Cargo.toml.
3. Never edit the React repo. After step 4 passes, never change a test to make it pass.
4. Each step says what to do on FAILED. The same failure twice in a row: go to step 9.
5. A command is refused (permission): STOP and print the exact command for the user.

## Step 1. Start

Run: WIRE `start NNN` (NNN from the launch sentence; never plain `start`).
Pass: last line `start: ok card=NNN path=<card file>`. Remember the card path.
FAILED: STOP and report the last line. Nothing was changed.

## Step 2. Read the card

Read the card file (it is short). Then read each range under `## Read`, one at a time.
To find where a symbol lives or who calls it, run CTX `show <name>` (also: CTX `find <text>`,
CTX `file <path relative to repo root>`). At most 5 CTX calls per card.

## Step 3. Write the tests first

Do the card's `## Edits outside the new code` first (for example `pub mod x;` in lib.rs).
Then write the tests from `## Tests` into the file it names, with exactly the given values.
Do not write the function bodies yet.

## Step 4. Red

Run: WIRE `red NNN`
Pass: last line `red: ok`.
FAILED "already pass or no test matched": check that every test name is inside the module the
card's `Filter:` names and that the module is declared (step 3). Fix, run again.

## Step 5. Implement

Write the code in `## Rust shape` (signatures exactly as given) by porting the React lines you read.
Follow `## Port notes`. Rules: 2-space indent; `///` doc on every `pub` item; no `unwrap()` or
`expect()` outside `mod tests`; snake_case names; nothing from `## Out of scope`.

## Step 6. Green

Run: WIRE `green NNN`
Pass: last line `green: ok`.
FAILED: read the printed errors, fix the CODE (not the tests), run again. At most 3 runs, then step 9.

## Step 7. Check

Run: WIRE `check NNN` (formats the card files, runs clippy and all crate tests; 1 to 3 minutes)
Pass: last line `check: ok`.
FAILED: fix what it prints, only in card files, run again. At most 3 runs, then step 9.

## Step 8. Done

Run: WIRE `done NNN`
Pass: last line `done: ok`. Go to step 10.
FAILED "files changed outside the card": go to step 9.

## Step 9. Give up (only from a step that sends you here)

Run: WIRE `restore NNN`. Then report with `result: blocked` and the reason.

## Step 10. Report and stop

Reply with exactly these lines, nothing else:

```text
CARD NNN <card title>
result: done | blocked
steps: start, red, green, check, done (list the ones that passed)
files: <the lines printed by `done`, or "restored">
reason: <only if blocked: the step, the command, the last 10 output lines>
STOP: waiting for the reviewer.
```

Do not start another card. Do not "improve" other code. Do not commit.
