//! presenting_stage -- Draws `OutputState` into 1920x1080 frames with Skia on the CPU.
//! Layer: stage  Rank: 2 (depends on core only; never ui, services or app)
//! Invariant: Preview == Output; audience windows, preview and thumbnails all render via this crate.

pub mod background;
pub mod confidence_display;
pub mod css;
pub mod dissolve;
pub mod elements;
pub mod layers;
pub mod media;
pub mod overlays;
pub mod renderer;
pub mod service_video;
pub mod stage_display;
pub mod surface;
pub mod text;
mod ticker;
pub mod video;
pub mod video_layer;
