//! presenting_services -- Library domain services (songs, presentations, playlists, media, Bible).
//! Layer: services  Rank: 2 (depends only on core + infra; never ui, remote-server, or app)
//! Invariant: on-disk JSON stays byte-compatible with presenting-app (`camelCase`, `schemaVersion`).

pub mod backup;
pub mod bible;
pub mod bible_import;
mod bible_xml;
pub mod confidence_layouts;
pub mod media;
pub mod messages;
pub mod playlists;
pub mod presentations;
pub mod recovery;
pub mod search;
pub mod section_types;
pub mod settings;
pub mod shortcuts;
pub mod stage_layouts;
pub mod storage;
pub mod templates;
pub mod transfer;
