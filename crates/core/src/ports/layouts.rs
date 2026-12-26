//! presenting_core::ports::layouts -- Confidence and stage layout calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::library_types::StageLayoutListResult;
use crate::types::{ConfidenceLayout, StageLayout};

/// Layout calls (`getConfidenceLayout` .. `deleteStageLayout`).
pub trait LayoutsPort {
  /// `getConfidenceLayout`.
  fn get_confidence_layout(&self) -> AppResult<ConfidenceLayout> {
    not_wired("getConfidenceLayout")
  }
  /// `listStageLayouts`.
  fn list_stage_layouts(&self) -> AppResult<StageLayoutListResult> {
    not_wired("listStageLayouts")
  }
  /// `saveStageLayout`.
  fn save_stage_layout(&self, _layout: &StageLayout) -> AppResult<StageLayout> {
    not_wired("saveStageLayout")
  }
  /// `duplicateStageLayout`.
  fn duplicate_stage_layout(&self, _id: &str) -> AppResult<StageLayout> {
    not_wired("duplicateStageLayout")
  }
  /// `deleteStageLayout`.
  fn delete_stage_layout(&self, _id: &str) -> AppResult<()> {
    not_wired("deleteStageLayout")
  }
}
