//! presenting_ui -- Slint views, primitives, layout math, and shortcut routing.
//! Layer: ui  Rank: 3 (depends on core + slint; never services or infra)

pub mod control;
pub mod filters;
pub mod list_scroll;
pub mod mock_data;
pub mod resize;
pub mod shortcuts;
pub mod state;

/// Slint-generated views. Generated code calls `unwrap`, so the workspace lint is relaxed here only.
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod generated {
  slint::include_modules!();
}

pub use generated::{ControlWindow, Tokens};

pub use control::ControlHandle;
