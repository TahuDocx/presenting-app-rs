//! presenting_core::ports::output -- Output state broadcast to output/stage/confidence windows.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::types::OutputState;

/// Output calls (`broadcastOutput`, `getOutputState`).
pub trait OutputPort {
  /// `broadcastOutput`; returns the state as stored by the backend.
  fn broadcast_output(&self, _state: &OutputState) -> AppResult<OutputState> {
    not_wired("broadcastOutput")
  }
  /// `getOutputState`.
  fn get_output_state(&self) -> AppResult<OutputState> {
    not_wired("getOutputState")
  }
}
