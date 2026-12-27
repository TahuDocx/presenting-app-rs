//! Template editor draft: loading, selection, adding, editing, copying, deleting and stacking layers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::geometry::{AlignAction, ZOrderDirection};
use presenting_core::types::{
  LayoutElementType, Template, TextAlign, TransitionKind, default_template,
};
use presenting_ui::state::control::{ControlState, ElementPatch, StylePatch};
use support::FakeBackend;

/// `Date.now()` whose base-36 form is `3v28` (last 4 digits) and `v28` (last 3), checked with node.
const NOW: i64 = 1_700_000_000_000;

fn editor() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = NOW;
  ctl.sync_template_draft();
  ctl
}

fn ids(ctl: &ControlState) -> Vec<String> {
  let elements = &ctl.template_draft.template.elements;
  elements.iter().map(|el| el.id.clone()).collect()
}

#[test]
fn control_edit_template_sync() {
  let mut ctl = ControlState::new();
  assert_eq!(ctl.template_draft.source, None);
  ctl.sync_template_draft();
  assert_eq!(ctl.template_draft.template, default_template());
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-content")
  );
  assert!(!ctl.template_draft.is_dirty);

  ctl.template_rename("Mine");
  assert!(ctl.template_draft.is_dirty && ctl.history.can_undo());
  ctl.sync_template_draft();
  assert_eq!(ctl.template_draft.template.name, "Mine");

  // Another template loads it and clears the undo scope.
  let lower = Template {
    id: "lower".to_string(),
    name: "Lower".to_string(),
    ..default_template()
  };
  ctl.templates.push(lower.clone());
  ctl.editing_template_id = "lower".to_string();
  ctl.sync_template_draft();
  assert_eq!(ctl.template_draft.template, lower);
  assert!(!ctl.template_draft.is_dirty && !ctl.history.can_undo());

  // The stored template changing (a save) loads the draft again; an unknown id shows the first template.
  ctl.templates[1].name = "Lower 2".to_string();
  ctl.sync_template_draft();
  assert_eq!(ctl.template_draft.template.name, "Lower 2");
  ctl.editing_template_id = "gone".to_string();
  ctl.sync_template_draft();
  assert_eq!(ctl.template_draft.template.id, "default-song");
}

#[test]
fn control_edit_template_add() {
  let be = FakeBackend::new();
  let mut ctl = editor();
  // Transcribed from `createNewElement` of EditMode.tsx lines 86-185.
  ctl.template_add_element(LayoutElementType::Text);
  let text = &ctl.template_draft.template.elements[1];
  assert_eq!(text.id, "el-text-3v28");
  assert_eq!(
    (text.x, text.y, text.w, text.h, text.z),
    (0.15, 0.08, 0.7, 0.12, 2.0)
  );
  assert_eq!(text.text.as_deref(), Some("Heading Text"));
  assert_eq!(text.style.font_size, Some(44.0));
  assert_eq!(text.style.min_size, Some(16.0));
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-text-3v28")
  );
  assert_eq!(ctl.history.undo_label(), Some("Add text"));

  ctl.template_add_element(LayoutElementType::Shape);
  let shape = &ctl.template_draft.template.elements[2];
  assert_eq!((shape.z, shape.radius), (2.0, Some(16.0)));
  assert_eq!(shape.fill.as_deref(), Some("rgba(13, 11, 8, 0.65)"));
  ctl.template_add_element(LayoutElementType::Copyright);
  let copyright = &ctl.template_draft.template.elements[3];
  assert_eq!((copyright.y, copyright.z), (0.88, 3.0));
  assert_eq!(
    copyright.text.as_deref(),
    Some("CCLI Song #22025 \u{b7} Public Domain")
  );
  ctl.template_add_element(LayoutElementType::Timer);
  let timer = &ctl.template_draft.template.elements[4];
  assert_eq!(timer.style.align, Some(TextAlign::Right));
  // Image and media layers fall into React's `default` branch: a content layer with the requested type in its id.
  ctl.template_add_element(LayoutElementType::Image);
  let other = &ctl.template_draft.template.elements[5];
  assert_eq!(
    (other.id.as_str(), other.element_type),
    ("el-image-3v28", LayoutElementType::Content)
  );
  assert_eq!(other.z, 5.0);

  assert!(ctl.undo(&be));
  assert_eq!(ctl.template_draft.template.elements.len(), 5);
}

#[test]
fn control_edit_template_update_and_guards() {
  let mut ctl = editor();
  ctl.template_update_element(&ElementPatch {
    x: Some(2.0),
    ..ElementPatch::default()
  });
  assert_eq!(ctl.template_draft.template.elements[0].x, 0.16);
  assert_eq!(ctl.history.undo_label(), Some("Edit element"));
  ctl.template_update_style(&StylePatch {
    align: Some(TextAlign::Right),
    ..StylePatch::default()
  });
  assert_eq!(
    ctl.template_draft.template.elements[0].style.align,
    Some(TextAlign::Right)
  );
  assert_eq!(ctl.history.undo_label(), Some("Edit style"));
  ctl.template_align_element(AlignAction::Left);
  assert_eq!(ctl.template_draft.template.elements[0].x, 0.05);
  assert_eq!(ctl.history.undo_label(), Some("Edit element"));
  ctl.template_rename("Renamed");
  assert_eq!(ctl.history.undo_label(), Some("Rename template"));
  ctl.template_edit_transition(Some(TransitionKind::None), None);
  ctl.template_edit_transition(None, Some(500.0));
  let transition = &ctl.template_draft.template.transition;
  assert_eq!(
    (transition.transition_type, transition.duration_ms),
    (TransitionKind::None, 500.0)
  );
  assert_eq!(ctl.history.undo_label(), Some("Edit template"));

  // A locked layer refuses geometry and alignment, not other edits.
  ctl.template_draft.template.elements[0].locked = Some(true);
  let before = ctl.history.past.len();
  ctl.template_update_element(&ElementPatch {
    y: Some(0.5),
    ..ElementPatch::default()
  });
  ctl.template_align_element(AlignAction::Bottom);
  assert_eq!(ctl.history.past.len(), before);
  ctl.template_update_element(&ElementPatch {
    opacity: Some(0.5),
    ..ElementPatch::default()
  });
  assert_eq!(ctl.history.past.len(), before + 1);

  // Nothing selected, or no template loaded: nothing happens.
  let mut none = editor();
  none.template_draft.selected_id = None;
  none.template_update_element(&ElementPatch {
    x: Some(0.5),
    ..ElementPatch::default()
  });
  none.template_align_element(AlignAction::Left);
  let mut closed = ControlState::new();
  closed.template_add_element(LayoutElementType::Text);
  closed.template_rename("x");
  closed.template_reorder_layer("el-content", ZOrderDirection::Back);
  assert!(!none.history.can_undo() && !closed.history.can_undo());
}

#[test]
fn control_edit_template_copy_delete_reorder() {
  let mut ctl = editor();
  ctl.template_add_element(LayoutElementType::Text);
  ctl.template_duplicate_layer("el-text-3v28");
  assert_eq!(
    ids(&ctl),
    ["el-content", "el-text-3v28", "el-text-3v28-copy-v28"]
  );
  let copy = &ctl.template_draft.template.elements[2];
  assert_eq!((copy.x, copy.y, copy.z), (0.17, 0.1, 3.0));
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-text-3v28-copy-v28")
  );
  assert_eq!(ctl.history.undo_label(), Some("Duplicate layer"));
  ctl.template_duplicate_layer("nope");
  assert_eq!(ctl.template_draft.template.elements.len(), 3);

  // Deleting the selected layer selects the first remaining one; the last layer stays.
  ctl.template_delete_layer("el-text-3v28-copy-v28");
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-content")
  );
  ctl.template_delete_layer("el-text-3v28");
  assert_eq!(ids(&ctl), ["el-content"]);
  let before = ctl.history.past.len();
  ctl.template_delete_layer("el-content");
  assert_eq!(ids(&ctl), ["el-content"]);
  assert_eq!(ctl.history.past.len(), before);

  ctl.template_add_element(LayoutElementType::Text);
  ctl.template_reorder_layer("el-content", ZOrderDirection::Front);
  let order: Vec<(String, f64)> = ctl
    .template_draft
    .template
    .elements
    .iter()
    .map(|el| (el.id.clone(), el.z))
    .collect();
  assert_eq!(
    order,
    [
      ("el-text-3v28".to_string(), 1.0),
      ("el-content".to_string(), 2.0)
    ]
  );
  ctl.select_template_layer("zz");
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-text-3v28")
  );
  ctl.select_template_layer("el-content");
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-content")
  );
}
