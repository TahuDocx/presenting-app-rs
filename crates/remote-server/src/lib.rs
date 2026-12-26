//! presenting_remote_server -- LAN HTTP + WebSocket server for the phone remote.
//! Layer: remote-server  Rank: 3 (depends on core only; never ui, services or app)
//! Invariant: phones are read-only mirrors of `OutputState` that send validated `RemoteCommand`s.

pub mod auth;
pub mod http;
pub mod messages;
pub mod network;
pub mod protocol;
pub mod server;
pub mod sessions;
pub mod shared;
pub mod socket;
pub mod static_files;
