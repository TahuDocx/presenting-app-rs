//! presenting_core -- Pure domain types, contracts, migrators, and diff logic.
//! Layer: core  Rank: 0 (workspace leaf; no fs, db, gpu, or ui deps)

pub mod autofit;
pub mod bible;
pub mod content;
pub mod error;
pub mod geometry;
pub mod group_colors;
pub mod lyrics;
pub mod media;
pub mod migrate;
pub mod output_diff;
pub mod ports;
pub mod service;
pub mod settings;
pub mod shortcuts;
pub mod slug;
pub mod stage_helpers;
pub mod timer_names;
pub mod timers;
pub mod types;

pub use error::{AppError, AppErrorCode, AppResult};
