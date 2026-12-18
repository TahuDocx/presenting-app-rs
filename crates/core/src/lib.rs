//! presenting_core -- Pure domain types, contracts, migrators, and diff logic.
//! Layer: core  Rank: 0 (workspace leaf; no fs, db, gpu, or ui deps)

pub mod error;
pub mod group_colors;
pub mod lyrics;
pub mod migrate;
pub mod output_diff;
pub mod settings;
pub mod slug;
pub mod timer_names;
pub mod types;

pub use error::{AppError, AppErrorCode, AppResult};
