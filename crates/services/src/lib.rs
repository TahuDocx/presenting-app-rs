//! presenting_services -- Library domain services (songs, presentations, playlists, media, Bible).
//! Layer: services  Rank: 2 (depends only on core + infra; never ui, remote-server, or app)
//! Invariant: on-disk JSON stays byte-compatible with presenting-app (`camelCase`, `schemaVersion`).
