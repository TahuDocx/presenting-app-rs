//! presenting_core::ports::templates -- Slide template calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::library_types::TemplateListResult;
use crate::types::Template;

/// Template calls (`listTemplates` .. `deleteTemplate`).
pub trait TemplatesPort {
  /// `listTemplates`.
  fn list_templates(&self) -> AppResult<TemplateListResult> {
    not_wired("listTemplates")
  }
  /// `readTemplate`.
  fn read_template(&self, _id: &str) -> AppResult<Template> {
    not_wired("readTemplate")
  }
  /// `saveTemplate`.
  fn save_template(&self, _template: &Template) -> AppResult<Template> {
    not_wired("saveTemplate")
  }
  /// `duplicateTemplate`.
  fn duplicate_template(&self, _id: &str) -> AppResult<Template> {
    not_wired("duplicateTemplate")
  }
  /// `deleteTemplate`.
  fn delete_template(&self, _id: &str) -> AppResult<()> {
    not_wired("deleteTemplate")
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use crate::error::{AppErrorCode, AppResult};
  use crate::ports::layouts::LayoutsPort;

  struct Fake;
  impl LayoutsPort for Fake {
    fn delete_stage_layout(&self, _id: &str) -> AppResult<()> {
      Ok(())
    }
  }
  impl TemplatesPort for Fake {}

  #[test]
  fn ports_layouts_templates_defaults() {
    let err = Fake.get_confidence_layout().unwrap_err();
    assert_eq!(err.message, "Port not wired: getConfidenceLayout");
    let err = Fake.duplicate_template("t1").unwrap_err();
    assert_eq!(err.message, "Port not wired: duplicateTemplate");
    assert_eq!(err.code, AppErrorCode::Internal);
    assert!(Fake.delete_stage_layout("s1").is_ok());
  }
}
