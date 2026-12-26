//! presenting_ui::state -- Pure Control-window state (toasts, history, settings, output, control).
//! Layer: ui  Rank: 3 (core types and core::ports only; no Slint, services, or std::fs)
//! Invariant: backend calls go through `core::ports` traits; tests use fake ports.

pub mod control;
pub mod history;
pub mod output;
pub mod settings;
pub mod toasts;
