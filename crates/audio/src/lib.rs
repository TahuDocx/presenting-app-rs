//! presenting_audio -- Plays sound files: `FFmpeg` decodes them, the default sound device plays them.
//! Layer: audio  Rank: 2 (depends on core and infra; never ui, services or app)
//! Invariant: no call from the window waits for a file, `FFmpeg` or the sound device.

pub mod decoder;
pub mod output;
pub mod player;
pub mod queue;
