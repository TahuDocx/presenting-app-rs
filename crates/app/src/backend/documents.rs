//! app::backend::documents -- Playlists, templates, stage and confidence layouts.
//! Layer: app  Rank: 4 (services::{playlists, templates, stage_layouts, confidence_layouts})
//! Invariant: every write asks `writable_paths` first; a read-only library is never written.

use presenting_core::error::AppResult;
use presenting_core::library_types::{StageLayoutListResult, TemplateListResult};
use presenting_core::ports::layouts::LayoutsPort;
use presenting_core::ports::playlists::PlaylistsPort;
use presenting_core::ports::templates::TemplatesPort;
use presenting_core::service::{PlaylistListResult, ServiceItem, ServicePlaylist};
use presenting_core::types::{ConfidenceLayout, StageLayout, Template};
use presenting_services::{confidence_layouts, playlists, stage_layouts, templates};

use super::AppBackend;

impl AppBackend {
  fn is_read_only(&self) -> bool {
    self.core.state().lock.read_only
  }
}

impl PlaylistsPort for AppBackend {
  fn list_playlists(&self) -> AppResult<PlaylistListResult> {
    playlists::list_playlists(&self.paths())
  }

  fn read_playlist(&self, id: &str) -> AppResult<ServicePlaylist> {
    playlists::read_playlist(&self.paths(), id)
  }

  fn create_playlist(
    &self,
    name: &str,
    items: Option<&[ServiceItem]>,
  ) -> AppResult<ServicePlaylist> {
    playlists::create_playlist(&self.writable_paths()?, name, items.unwrap_or_default())
  }

  fn save_playlist(&self, playlist: &ServicePlaylist) -> AppResult<ServicePlaylist> {
    playlists::save_playlist(&self.writable_paths()?, playlist)
  }

  fn delete_playlist(&self, id: &str) -> AppResult<()> {
    playlists::delete_playlist(&self.writable_paths()?, id)
  }
}

impl TemplatesPort for AppBackend {
  fn list_templates(&self) -> AppResult<TemplateListResult> {
    templates::list_templates(&self.paths().templates_dir)
  }

  fn read_template(&self, id: &str) -> AppResult<Template> {
    templates::read_template(&self.paths().templates_dir, id)
  }

  fn save_template(&self, template: &Template) -> AppResult<Template> {
    templates::save_template(&self.writable_paths()?.templates_dir, template)
  }

  fn duplicate_template(&self, id: &str) -> AppResult<Template> {
    templates::duplicate_template(&self.writable_paths()?.templates_dir, id)
  }

  fn delete_template(&self, id: &str) -> AppResult<()> {
    templates::delete_template(&self.writable_paths()?.templates_dir, id)
  }
}

impl LayoutsPort for AppBackend {
  fn get_confidence_layout(&self) -> AppResult<ConfidenceLayout> {
    confidence_layouts::get_default_confidence_layout(&self.paths(), self.is_read_only())
  }

  fn list_stage_layouts(&self) -> AppResult<StageLayoutListResult> {
    stage_layouts::list_stage_layouts(&self.paths(), self.is_read_only())
  }

  fn save_stage_layout(&self, layout: &StageLayout) -> AppResult<StageLayout> {
    stage_layouts::save_stage_layout(&self.writable_paths()?, layout)
  }

  fn duplicate_stage_layout(&self, id: &str) -> AppResult<StageLayout> {
    stage_layouts::duplicate_stage_layout(&self.writable_paths()?, id)
  }

  fn delete_stage_layout(&self, id: &str) -> AppResult<()> {
    stage_layouts::delete_stage_layout(&self.writable_paths()?, id)
  }
}
