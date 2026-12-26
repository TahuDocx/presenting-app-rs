//! `AppBackend` playlists, templates and layouts.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::ports::layouts::LayoutsPort;
use presenting_core::ports::playlists::PlaylistsPort;
use presenting_core::ports::templates::TemplatesPort;
use presenting_core::types::{default_stage_layout, default_template};
use support::{Fixture, assert_locked};

#[test]
fn appdocs_round_trip() {
  let fx = Fixture::new();
  let be = &*fx.backend;

  let playlist = be.create_playlist("Sunday", None).unwrap();
  assert_eq!(playlist.items.len(), 0);
  assert_eq!(be.read_playlist(&playlist.id).unwrap().name, "Sunday");
  assert_eq!(be.save_playlist(&playlist).unwrap().id, playlist.id);
  be.delete_playlist(&playlist.id).unwrap();
  assert!(be.list_playlists().unwrap().playlists.is_empty());

  let before = be.list_templates().unwrap().templates.len();
  let copy = be.duplicate_template(&default_template().id).unwrap();
  assert_eq!(be.list_templates().unwrap().templates.len(), before + 1);
  assert_eq!(be.read_template(&copy.id).unwrap().id, copy.id);
  be.delete_template(&copy.id).unwrap();
  assert_eq!(be.list_templates().unwrap().templates.len(), before);

  let layouts = be.list_stage_layouts().unwrap().layouts.len();
  let copy = be
    .duplicate_stage_layout(&default_stage_layout().id)
    .unwrap();
  assert_eq!(be.save_stage_layout(&copy).unwrap().id, copy.id);
  be.delete_stage_layout(&copy.id).unwrap();
  assert_eq!(be.list_stage_layouts().unwrap().layouts.len(), layouts);

  be.get_confidence_layout().unwrap();
  assert!(fx.backend.paths().confidence_layouts_dir.is_dir());
}

#[test]
fn appdocs_locked_library_is_not_written() {
  let fx = Fixture::locked();
  let be = &*fx.backend;
  assert_locked(be.create_playlist("Sunday", None));
  assert_locked(be.delete_playlist("a"));
  assert_locked(be.save_template(&default_template()));
  assert_locked(be.duplicate_template("a"));
  assert_locked(be.delete_template("a"));
  assert_locked(be.save_stage_layout(&default_stage_layout()));
  assert_locked(be.duplicate_stage_layout("a"));
  assert_locked(be.delete_stage_layout("a"));
  assert!(!be.list_stage_layouts().unwrap().layouts.is_empty());
  be.get_confidence_layout().unwrap();
  assert!(!fx.backend.paths().confidence_layouts_dir.exists());
  assert!(!fx.backend.paths().stage_layouts_dir.exists());
}
