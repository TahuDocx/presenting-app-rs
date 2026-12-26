//! presenting_stage -- Draws `OutputState` into 1920x1080 frames with Skia on the CPU.
//! Layer: stage  Rank: 2 (depends on core only; never ui, services or app)
//! Invariant: Preview == Output; audience windows, preview and thumbnails all render via this crate.

pub mod css;
pub mod elements;
pub mod layers;
pub mod renderer;
pub mod surface;
pub mod text;
