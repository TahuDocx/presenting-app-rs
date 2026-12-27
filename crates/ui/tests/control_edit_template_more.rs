//! Template editor draft: save, apply live, new, copy, default for and the mount rule of both drafts.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::Presentation;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::types::{Template, default_template};
use presenting_core::workspace::{EditModeTarget, StudioMode, TemplateContentType};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn tpl(id: &str, name: &str) -> Value {
  let template = Template {
    id: id.to_string(),
    name: name.to_string(),
    ..default_template()
  };
  serde_json::to_value(template).unwrap()
}

fn editor() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.mode = StudioMode::Edit;
  ctl.edit_mode_target = EditModeTarget::Template;
  ctl.sync_edit_drafts();
  ctl
}

#[test]
fn control_edit_tplmore_save() {
  let mut ctl = editor();
  let be = FakeBackend::new();
  be.ok("saveTemplate", tpl("default-song", "Mine"));
  ctl.template_rename("Mine");
  ctl.template_add_element(presenting_core::types::LayoutElementType::Text);
  let saved = ctl.template_save(&be).unwrap();
  assert_eq!(saved.name, "Mine");
  assert_eq!(be.calls_to("saveTemplate")[0][0]["name"], "Mine");
  assert_eq!(
    be.calls_to("saveTemplate")[0][0]["elements"]
      .as_array()
      .unwrap()
      .len(),
    2
  );
  assert!(!ctl.template_draft.is_dirty);
  assert_eq!(ctl.status_message, "Saved template: Mine");
  // The stored template changed: the next sync loads it again (selection first, undo cleared).
  ctl.sync_edit_drafts();
  assert_eq!(ctl.template_draft.template.name, "Mine");
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-content")
  );
  assert!(!ctl.history.can_undo());

  // A failed save keeps the draft dirty; a read-only library never writes.
  let failing = FakeBackend::new();
  failing.fail("saveTemplate", "IO_ERROR", "disk");
  ctl.template_rename("Again");
  assert!(ctl.template_save(&failing).is_none());
  assert!(ctl.template_draft.is_dirty);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  ctl.library_lock.read_only = true;
  let none = FakeBackend::new();
  assert!(ctl.template_save(&none).is_none());
  ctl.template_apply_live(&none);
  assert!(none.call_names().is_empty());
}

#[test]
fn control_edit_tplmore_apply_live() {
  let mut ctl = editor();
  let be = FakeBackend::new();
  // Clean draft: no save, the template goes live.
  ctl.template_apply_live(&be);
  assert!(be.calls_to("saveTemplate").is_empty());
  assert_eq!(
    ctl.active_template_override_id.as_deref(),
    Some("default-song")
  );
  assert_eq!(ctl.status_message, "Applied template: Default Center");

  // Dirty draft: saved first, then live, and clean.
  let be = FakeBackend::new();
  be.ok("saveTemplate", tpl("default-song", "Live"));
  ctl.template_rename("Live");
  ctl.template_apply_live(&be);
  assert_eq!(be.calls_to("saveTemplate").len(), 1);
  assert_eq!(ctl.output.output_state.template.name, "Live");
  assert!(!ctl.template_draft.is_dirty);

  // A failed save does not go live.
  let failing = FakeBackend::new();
  failing.fail("saveTemplate", "IO_ERROR", "disk");
  ctl.status_message = "S".to_string();
  ctl.template_rename("Nope");
  ctl.template_apply_live(&failing);
  assert_eq!(ctl.status_message, "S");
  assert!(ctl.template_draft.is_dirty);
}

#[test]
fn control_edit_tplmore_new_copy_default() {
  let mut ctl = editor();
  let be = FakeBackend::new();
  be.ok("saveTemplate", tpl("new-1", "New Template"));
  ctl.template_new(&be);
  assert_eq!(be.calls_to("saveTemplate")[0][0]["name"], "New Template");
  assert_eq!(ctl.editing_template_id, "new-1");
  ctl.sync_edit_drafts();
  assert_eq!(ctl.template_draft.template.id, "new-1");

  be.ok(
    "duplicateTemplate",
    tpl("new-1-copy", "New Template (Copy)"),
  );
  ctl.template_copy(&be);
  assert_eq!(be.calls_to("duplicateTemplate"), [json!(["new-1"])]);
  assert_eq!(ctl.editing_template_id, "new-1-copy");

  // Default for: the first content type whose default is the draft; "None" does nothing.
  let mut ctl = editor();
  assert_eq!(ctl.template_default_for(), Some(TemplateContentType::Song));
  let be = FakeBackend::new();
  be.ok(
    "saveLibrarySettings",
    serde_json::to_value(&ctl.settings.library).unwrap(),
  );
  ctl.template_set_default_for(&be, None);
  assert!(be.call_names().is_empty());
  ctl.template_set_default_for(&be, Some(TemplateContentType::Scripture));
  let patch = &be.calls_to("saveLibrarySettings")[0][0];
  assert_eq!(patch["defaultTemplates"]["scripture"], "default-song");
  assert_eq!(ctl.status_message, "Set default scripture template");

  // A read-only library writes nothing.
  ctl.library_lock.read_only = true;
  let none = FakeBackend::new();
  ctl.template_new(&none);
  ctl.template_copy(&none);
  ctl.template_set_default_for(&none, Some(TemplateContentType::Song));
  assert!(none.call_names().is_empty());
}

#[test]
fn control_edit_tplmore_drafts_follow_the_mode() {
  let mut ctl = ControlState::new();
  ctl.sync_edit_drafts();
  assert!(ctl.template_draft.source.is_none() && ctl.slide_draft.key.is_none());

  ctl.mode = StudioMode::Edit;
  ctl.edit_mode_target = EditModeTarget::Template;
  ctl.sync_edit_drafts();
  assert!(ctl.template_draft.source.is_some() && ctl.slide_draft.key.is_none());
  ctl.template_rename("x");
  assert!(ctl.history.can_undo());

  // The Slide target unmounts the Template editor (its undo scope goes) and mounts the Slide editor.
  let presentation: Presentation = serde_json::from_value(json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [{"id": "s", "label": "Main", "type": "other", "slides": [{"id": "p1", "lines": ["Hello"]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  }))
  .unwrap();
  ctl.active_deck = Some(presentation_to_deck_item(&presentation));
  ctl.active_presentation = Some(presentation);
  ctl.edit_mode_target = EditModeTarget::Slide;
  ctl.editing_slide_id = Some("p1".to_string());
  ctl.sync_edit_drafts();
  assert!(ctl.template_draft.source.is_none() && ctl.slide_draft.key.is_some());
  assert!(!ctl.history.can_undo());
  ctl.slide_change_text("A");
  assert!(ctl.history.can_undo());

  // Leaving Edit mode drops both.
  ctl.mode = StudioMode::Show;
  ctl.sync_edit_drafts();
  assert!(ctl.slide_draft.key.is_none() && ctl.template_draft.source.is_none());
  assert!(!ctl.history.can_undo());
}
