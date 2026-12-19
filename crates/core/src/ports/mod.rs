//! presenting_core::ports -- Backend traits that `ui::state` calls and `app` implements.
//! Layer: core  Rank: 1 (uses core::types and core::error only)
//! Invariant: one file per domain, so parallel cards never edit the same port file.
