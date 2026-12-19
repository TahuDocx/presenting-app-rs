# Card 035: error formatting and tag input helpers
Milestone: M33 (toast error text), M3 (tag input on song properties)
Tier: small
Size: large
Crate: presenting-core
Filter: tests::misc_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\error.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\tags.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

The recovery snapshot builder that the queue row listed here moved to card 154.

## Goal

`is_app_error`, `format_app_error` (in `core::error`) and `append_unique_tags` (new `core::tags`) match the React helpers.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\errors.ts lines 8-68: `FormattedError`, `isAppError`, `formatAppError`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\songs.ts lines 41-62: `appendUniqueTags`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\stores\toasts-store.test.ts lines 22-47: the `errors helper` test

## Rust shape (copy exactly; you write only the function bodies)

Add to the end of `error.rs` (before the new test module); `core::error::AppError` stays as it is:

    /// Title shown when an error value carries no usable message (`formatAppError` default).
    pub const DEFAULT_ERROR_TITLE: &str = "Unexpected error";

    /// Toast-ready error text: a title and an optional technical detail line.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FormattedError {
      /// Operator-facing headline.
      pub title: String,
      /// `[CODE] detail` line for an `AppError`; `None` for other values.
      pub detail: Option<String>,
    }

    /// Every error code the TypeScript app accepts in `isAppError` (note `FFMPEG_FAILED`).
    const TS_APP_ERROR_CODES: [&str; 11] = [
      "IO_ERROR", "NOT_FOUND", "CORRUPT_DATA", "SCHEMA_TOO_NEW", "LIBRARY_LOCKED", "FFMPEG_FAILED",
      "INVALID_INPUT", "UNAUTHORIZED", "RATE_LIMITED", "PORT_IN_USE", "INTERNAL",
    ];

    /// True when `value` is a JSON object with a known string `code`, a string `message`, and an absent or string `detail`.
    #[must_use]
    pub fn is_app_error(value: &serde_json::Value) -> bool

    /// Format an `AppError` object or a plain string into toast-ready text; anything else gives `fallback_title`.
    /// A JS `Error` is passed as `Value::String(message)`.
    #[must_use]
    pub fn format_app_error(err: &serde_json::Value, fallback_title: &str) -> FormattedError

New file `tags.rs`:

    //! core::tags -- Pure comma-separated tag input helper.
    //! Layer: core  Rank: 0 (std only)
    //! Invariant: existing tags keep their order and spelling; new tags are trimmed and unique ignoring case.

    /// Split `raw_input` on commas and append each trimmed, non-empty part to a copy of `existing`
    /// unless a tag with the same lowercase text is already there (or was just added).
    #[must_use]
    pub fn append_unique_tags(existing: &[String], raw_input: &str) -> Vec<String>

## Tests

Write first: in `error.rs` a `#[cfg(test)] mod tests` and in `tags.rs` a `mod tests`, each with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;` (`use serde_json::json;` in `error.rs`).
Every test name starts with `misc_`. Helpers: in `error.rs`
`fn fmt(value: serde_json::Value, fallback: &str) -> (String, Option<String>)` (title and detail of `format_app_error(&value, fallback)`);
in `tags.rs` `fn tags(list: &[&str]) -> Vec<String>`.

- `misc_is_app_error_accepts_known_codes_only` (`is_app_error(&json!(..))`): `{"code":"IO_ERROR","message":"Disk full","detail":"/tmp/song.json"}` true;
  `{"code":"UNKNOWN_CODE","message":"nope"}` false; `{"code":"FFMPEG_FAILED","message":"x"}` true; `{"code":"MEDIA_FAILED","message":"x"}` false;
  `{"code":"INTERNAL","message":"x","detail":5}` false; `{"code":"INTERNAL","message":"x","detail":""}` true; `{"code":"INTERNAL"}` false;
  `{"code":"IO_ERROR","message":"","detail":"d"}` true; `[]` false; `null` false; `"str"` false
- `misc_format_app_error_shapes` (value, fallback -> (title, detail)); `DEFAULT` is `DEFAULT_ERROR_TITLE` (assert it equals `"Unexpected error"` first):
  `{"code":"IO_ERROR","message":"Disk full","detail":"/tmp/song.json"}`, DEFAULT -> (`"Disk full"`, `Some("[IO_ERROR] /tmp/song.json")`);
  `{"code":"NOT_FOUND","message":""}`, `"Missing item"` -> (`"Missing item"`, `Some("[NOT_FOUND]")`);
  `{"code":"IO_ERROR","message":"  Disk full  ","detail":"   "}`, DEFAULT -> (`"Disk full"`, `Some("[IO_ERROR]")`);
  `{"code":"FFMPEG_FAILED","message":"Bad","detail":"  x y  "}`, DEFAULT -> (`"Bad"`, `Some("[FFMPEG_FAILED] x y")`);
  `{"code":"INTERNAL","message":"   "}`, DEFAULT -> (`"Unexpected error"`, `Some("[INTERNAL]")`);
  `"Plain string error"`, DEFAULT -> (`"Plain string error"`, `None`); `"  hi  "`, DEFAULT -> (`"hi"`, `None`);
  `"   "`, `"Fb"` -> (`"Fb"`, `None`); `null`, `"Fallback title"` -> (`"Fallback title"`, `None`);
  `42`, DEFAULT -> (`"Unexpected error"`, `None`); `{"code":"NOPE","message":"m"}`, DEFAULT -> (`"Unexpected error"`, `None`)
- `misc_append_adds_trimmed_unique_tags_in_order` (`append_unique_tags(&existing, raw)`):
  `["Hymn","Sunday"]`, `"sunday, Easter ,, easter,  New  "` -> `["Hymn","Sunday","Easter","New"]`; `[]`, `"a,b,A"` -> `["a","b"]`;
  `["x"]`, `" , ,"` -> `["x"]`; `["x"]`, `""` -> `["x"]`; `["A","a"]`, `"a"` -> `["A","a"]`
- `misc_append_compares_lowercase_unicode`: `["Éclair"]`, `"éclair, ÉCLAIR, straße, STRASSE"` -> `["Éclair","straße","STRASSE"]`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/stores/toasts-store.test.ts`
(file also holds the toast store tests) -> `Tests  4 passed (4)`; every value above was printed from `errors.ts` and `songs.ts` bundled with
esbuild (`node.exe node_modules/esbuild/bin/esbuild <file> --bundle --platform=node --format=cjs --outfile=<scratch>.js`), 2026-12-18;
reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- JS `Error` instances have no JSON form: a caller passes `Value::String(error.message)`, which takes the plain-string branch.
- `err.message.trim() || fallback_title`: a blank message uses `fallback_title`; the detail line is built from `code` and the trimmed `detail`.
- `candidate.detail === undefined || typeof detail === 'string'`: `get("detail").is_none_or(Value::is_string)`; a JSON `null` detail is NOT a string, so it fails.
- The code list is the TypeScript one, copied as given (it contains `FFMPEG_FAILED`). Do not change `AppErrorCode` (card 155 owns that).
- `Set` of lowercase text -> `HashSet<String>` of `to_lowercase()`; `toLowerCase()` and `to_lowercase()` agree for the values here.
- `split(',')` then `trim()` then drop empty parts, in order; the input slice is never mutated (`to_vec()`).

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod tags;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Changing `AppError` or `AppErrorCode`, the toast store, the recovery snapshot (card 154), Cargo.toml.
