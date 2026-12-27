//! presenting_infra -- OS paths, atomic JSON, logging, config, and SQLite FTS5.
//! Layer: infra  Rank: 1 (depends only on core)

pub mod archive;
pub mod config;
pub mod db;
pub mod error;
pub mod fonts;
pub mod json;
pub mod lock;
pub mod logging;
pub mod media_probe;
pub mod media_still;
pub mod paths;
pub mod video_reader;
pub mod watcher;
