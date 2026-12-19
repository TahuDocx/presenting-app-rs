# Card 155: AppErrorCode::MediaFailed serializes the TS name FFMPEG_FAILED
Milestone: M0 (shared `AppError` contract: disk and LAN protocol compatibility with presenting-app)
Tier: small
Size: base
Crate: presenting-core
Filter: error::tests::error_code_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\error.rs

Needs card 035 done (it added `mod tests` with `use super::*;` and `use serde_json::json;` to error.rs).
Do not change anything else in error.rs.

## Goal

`AppErrorCode::MediaFailed` reads and writes the JSON string `"FFMPEG_FAILED"`, the code presenting-app uses.
Every other code already matches the TS union and stays as it is.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 7-24: `AppErrorCode`, `AppError`
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\error.rs: all of it (the file you edit)

## Rust shape (copy exactly)

In `enum AppErrorCode`, replace the line `  MediaFailed,` with these three lines (the Rust variant name stays
`MediaFailed`; only its JSON name changes):

    /// Media probe or transcode failed (TS code `FFMPEG_FAILED`).
    #[serde(rename = "FFMPEG_FAILED")]
    MediaFailed,

## Tests

Write first, inside the existing `mod tests` of error.rs, right after its `use` lines (do not touch other tests):

    #[test]
    fn error_code_media_failed_uses_ts_name() {
      assert_eq!(serde_json::to_value(AppErrorCode::MediaFailed).unwrap(), json!("FFMPEG_FAILED"));
      assert_eq!(
        serde_json::from_value::<AppErrorCode>(json!("FFMPEG_FAILED")).unwrap(),
        AppErrorCode::MediaFailed
      );
      assert!(serde_json::from_value::<AppErrorCode>(json!("MEDIA_FAILED")).is_err());
    }

    #[test]
    fn error_code_app_error_round_trip_keeps_ts_code() {
      let value = json!({"code": "FFMPEG_FAILED", "message": "Transcode failed", "detail": "exit 1"});
      let err: AppError = serde_json::from_value(value.clone()).unwrap();
      assert_eq!(err.code, AppErrorCode::MediaFailed);
      assert_eq!(serde_json::to_value(&err).unwrap(), value);
      assert_eq!(serde_json::to_value(AppErrorCode::IoError).unwrap(), json!("IO_ERROR"));
    }

Red: both tests fail before the change (the enum writes `MEDIA_FAILED`).
Vectors verified: TS union read from `types.ts` lines 7-18 (11 codes; only `FFMPEG_FAILED` differs from the Rust
`SCREAMING_SNAKE_CASE` names); dry run in a scratch copy of core with cards 008-154 applied: red before, 2 passed
after (`cargo test -- error::tests::error_code_`), 2026-12-18.

## Port notes

- No alias for `MEDIA_FAILED`: no file or message ever carried it (the Rust app has not shipped).
- `is_app_error`'s code list (card 035) already uses `FFMPEG_FAILED`; leave it.

## Edits outside the new code

- None.

## Out of scope

- Renaming the variant, other codes, `AppError`, `is_app_error`, specs (PLAN.md, CONVENTION.md), Cargo.toml.
