//! presenting_core -- Pure domain types, contracts, migrators, and diff logic.
//! Layer: core  Rank: 0 (workspace leaf; no fs, db, gpu, or ui deps)

pub mod autofit;
pub mod bible;
pub mod content;
pub mod displays;
pub mod error;
pub mod fonts;
pub mod geometry;
pub mod group_colors;
pub mod library_change;
pub mod lock;
pub mod lyrics;
pub mod media;
pub mod migrate;
pub mod output_diff;
pub mod ports;
pub mod presentations;
pub mod remote_model;
pub mod scripture;
pub mod service;
pub mod service_plan;
pub mod settings;
pub mod shortcuts;
pub mod slide_elements;
pub mod slug;
pub mod stage_helpers;
pub mod tags;
pub mod timer_names;
pub mod timers;
pub mod types;

pub use error::{AppError, AppErrorCode, AppResult};
