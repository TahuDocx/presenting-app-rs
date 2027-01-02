//! presenting_core -- Pure domain types, contracts, migrators, and diff logic.
//! Layer: core  Rank: 0 (workspace leaf; no fs, db, gpu, or ui deps)

pub mod audio;
pub mod autofit;
pub mod bible;
pub mod blank_drafts;
pub mod content;
pub mod displays;
pub mod drag;
pub mod error;
pub mod fonts;
pub mod geometry;
pub mod group_colors;
pub mod js_text;
pub mod library_change;
pub mod library_types;
pub mod lock;
pub mod lyrics;
pub mod media;
pub mod messages;
pub mod migrate;
pub mod output_diff;
pub mod portable_paths;
pub mod ports;
pub mod presentations;
pub mod recovery;
pub mod remote_model;
pub mod screens;
pub mod scripture;
pub mod search;
pub mod service;
pub mod service_plan;
pub mod settings;
pub mod shortcuts;
pub mod slide_elements;
pub mod slug;
pub mod stage_host;
pub mod tags;
pub mod time;
pub mod timer_names;
pub mod timers;
pub mod transfer;
pub mod types;
pub mod video;
pub mod video_sync;
pub mod workspace;

pub use error::{AppError, AppErrorCode, AppResult};
