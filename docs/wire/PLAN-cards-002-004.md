# Plan: wire cards 002-004
Date: 2026-12-18. Status: done (99 vectors, reference impl from the card snippets: 0 mismatches)

Goal: three Qwen-sized cards, queued `todo`, each with tool-verified test vectors.
Done when: `wire.parse_card` parses all three, `next_card` returns 002, and each vector list was produced
by running the React function (node 26 type stripping) and pasted from its output.

Facts:
- `regex` 1.13.2 in Cargo.lock (transitive); user approved it as a direct core dependency 2026-12-18.
- React sources: `src/shared/lyrics.ts` 36-41 (chord regex), 43-97 (section rules + infer), 126-129
  (strip); `src/renderer/render/group-colors.ts` 20-30, 51-92: verified by `ctx.py file`.
- Rust core has no `SectionTypeDef`: verified grep `crates/core/src`.
- JS `\b` is ASCII-only; Rust regex `\b` is Unicode: use `(?-u:\b)` for parity. assumed-safe, checked by
  the differential vectors.

Decisions:
- 002 strip_inline_chords, 003 infer_section_type_from_label, both in new `crates/core/src/lyrics.rs`
  (003 appends to the file 002 creates). 004 group colours in new `crates/core/src/group_colors.rs`.
- 004 returns an enum (`Custom(String)` / `Token(String)`) instead of a CSS `var(...)` string: Rust UI
  has no CSS. Token keeps the JSON `colorToken` text for disk parity.

## Steps
- [ ] 1. Add `regex.workspace = true` (+ workspace entry) and check `cargo test -p presenting-core`.
- [ ] 2. Compute vectors with node for the three functions (React tests' inputs + edge cases).
- [ ] 3. Write cards 002-004, queue rows, parse check.

Stop and ask if: a vector differs from the React test's expectation, or core build breaks.
