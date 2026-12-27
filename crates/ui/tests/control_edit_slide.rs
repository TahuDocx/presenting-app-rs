//! Slide editor draft: loading, selection, adding, editing, aligning and stacking layers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItemKind, Presentation};
use presenting_core::geometry::{AlignAction, ZOrderDirection};
use presenting_core::media::MediaItem;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::types::{LayoutElementType, TextAlign};
use presenting_ui::state::control::{ControlState, ElementPatch, StylePatch};
use serde_json::{Value, json};
use support::FakeBackend;

fn pres_json() -> Value {
  json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [
      {"id": "sec-1", "label": "Main", "type": "other", "slides": [
        {"id": "p1", "lines": ["Hello"]},
        {"id": "p2", "lines": ["World"]}
      ]},
      {"id": "sec-2", "label": "More", "type": "other", "slides": [
        {"id": "p3", "lines": ["Three"], "elements": [
          {"id": "own-1", "type": "text", "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.2, "z": 1,
           "text": "Own", "style": {}}
        ]}
      ]}
    ],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

/// A presentation deck open in the editor on slide `p1`, draft loaded.
fn open_editor() -> ControlState {
  let presentation: Presentation = serde_json::from_value(pres_json()).unwrap();
  let mut ctl = ControlState::new();
  ctl.active_deck = Some(presentation_to_deck_item(&presentation));
  ctl.active_presentation = Some(presentation);
  ctl.active_presentation_slug = Some("welcome".to_string());
  ctl.editing_slide_id = Some("p1".to_string());
  ctl.sync_slide_draft();
  ctl
}

fn ids(ctl: &ControlState) -> Vec<String> {
  let elements = &ctl.slide_draft.snapshot.elements;
  elements.iter().map(|el| el.id.clone()).collect()
}

fn media(id: &str, kind: &str, missing: bool) -> MediaItem {
  serde_json::from_value(json!({
    "id": id, "name": id, "filePath": format!("C:/Media/{id}"), "kind": kind, "collections": [],
    "sizeBytes": 10, "codecStatus": "native", "addedAt": "2026-12-20T00:00:00.000Z",
    "mediaUrl": format!("media://local/{id}"), "isOutsideMediaFolder": false, "missingOnDisk": missing
  }))
  .unwrap()
}

#[test]
fn control_edit_slide_sync() {
  let mut ctl = ControlState::new();
  assert!(
    ctl.slide_editor_slide().is_none(),
    "a song deck has no slide editor"
  );
  ctl.sync_slide_draft();
  assert_eq!(ctl.slide_draft.key, None);

  let mut ctl = open_editor();
  assert_eq!(
    ctl.slide_draft.key.as_deref(),
    Some("welcome:p1|default-song")
  );
  assert_eq!(ids(&ctl), ["el-content"]);
  assert_eq!(ctl.slide_draft.snapshot.lines, ["Hello"]);
  assert!(!ctl.slide_draft.snapshot.has_override && !ctl.slide_draft.is_dirty);
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-content"));

  // The same slide again keeps the draft; another slide loads it and clears the undo scope.
  ctl.slide_add_element(LayoutElementType::Text);
  assert!(ctl.history.can_undo());
  ctl.sync_slide_draft();
  assert_eq!(ids(&ctl), ["el-content", "el-text-1"]);
  ctl.editing_slide_id = Some("p2".to_string());
  ctl.sync_slide_draft();
  assert_eq!(ctl.slide_draft.snapshot.lines, ["World"]);
  assert_eq!(ids(&ctl), ["el-content"]);
  assert!(!ctl.slide_draft.is_dirty && !ctl.history.can_undo());

  // A slide with its own layers shows them; an unknown id falls back to the first slide.
  ctl.editing_slide_id = Some("p3".to_string());
  ctl.sync_slide_draft();
  assert_eq!(ids(&ctl), ["own-1"]);
  assert!(ctl.slide_draft.snapshot.has_override);
  ctl.editing_slide_id = Some("nope".to_string());
  ctl.sync_slide_draft();
  assert_eq!(
    ctl.slide_draft.key.as_deref(),
    Some("welcome:p1|default-song")
  );

  // A song deck closes the editor.
  ctl.active_deck.as_mut().unwrap().kind = DeckItemKind::Song;
  ctl.sync_slide_draft();
  assert_eq!(ctl.slide_draft.key, None);
  assert!(ctl.slide_draft.snapshot.elements.is_empty());
}

#[test]
fn control_edit_slide_select_and_add() {
  let be = FakeBackend::new();
  let mut ctl = open_editor();
  ctl.select_slide_layer(Some("zz"));
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-content"));
  ctl.select_slide_layer(None);
  assert_eq!(ctl.slide_draft.selected_id, None);
  ctl.select_slide_layer(Some("el-content"));
  assert!(!ctl.slide_draft.is_dirty && !ctl.history.can_undo());

  ctl.media_items = vec![
    media("gone", "image", true),
    media("pic", "image", false),
    media("clip", "video", false),
  ];
  ctl.slide_add_element(LayoutElementType::Image);
  let image = &ctl.slide_draft.snapshot.elements[1];
  assert_eq!(image.id, "el-image-1");
  assert_eq!(image.src.as_deref(), Some("media://local/pic"));
  assert_eq!(image.z, 2.0);
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-image-1"));
  assert!(ctl.slide_draft.is_dirty && ctl.slide_draft.snapshot.has_override);
  assert_eq!(ctl.history.undo_label(), Some("Add image layer"));
  ctl.slide_add_element(LayoutElementType::Media);
  assert_eq!(
    ctl.slide_draft.snapshot.elements[2].src.as_deref(),
    Some("media://local/clip")
  );

  // Undo and redo put the draft and the selection back.
  assert!(ctl.undo(&be));
  assert_eq!(ids(&ctl), ["el-content", "el-image-1"]);
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-image-1"));
  assert!(ctl.undo(&be));
  assert_eq!(ids(&ctl), ["el-content"]);
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-content"));
  assert!(ctl.redo(&be));
  assert_eq!(ids(&ctl), ["el-content", "el-image-1"]);
}

#[test]
fn control_edit_slide_guards() {
  let mut read_only = open_editor();
  read_only.library_lock.read_only = true;
  read_only.slide_add_element(LayoutElementType::Text);
  read_only.slide_update_element(&ElementPatch {
    x: Some(0.5),
    ..ElementPatch::default()
  });
  read_only.slide_update_style(&StylePatch {
    font_size: Some(20.0),
    ..StylePatch::default()
  });
  read_only.slide_align_element(AlignAction::Left);
  read_only.slide_reorder_layer("el-content", ZOrderDirection::Back);
  assert_eq!(ids(&read_only), ["el-content"]);
  assert!(!read_only.history.can_undo() && !read_only.slide_draft.is_dirty);

  let mut closed = ControlState::new();
  closed.slide_add_element(LayoutElementType::Text);
  closed.slide_reorder_layer("x", ZOrderDirection::Back);
  assert!(closed.slide_draft.snapshot.elements.is_empty() && !closed.history.can_undo());

  let mut none_selected = open_editor();
  none_selected.select_slide_layer(None);
  none_selected.slide_update_element(&ElementPatch {
    x: Some(0.5),
    ..ElementPatch::default()
  });
  none_selected.slide_align_element(AlignAction::Left);
  assert!(!none_selected.history.can_undo());
}

#[test]
fn control_edit_slide_update_style_align_reorder() {
  let mut ctl = open_editor();
  // Values from `clampRect` / `alignRect` / `reorderElementZ` of render/geometry.ts (node, 2026-12-22).
  ctl.slide_update_element(&ElementPatch {
    x: Some(2.0),
    ..ElementPatch::default()
  });
  assert_eq!(ctl.slide_draft.snapshot.elements[0].x, 0.16);
  assert_eq!(ctl.history.undo_label(), Some("Edit layer properties"));
  ctl.slide_update_style(&StylePatch {
    align: Some(TextAlign::Left),
    font_size: Some(52.0),
    ..StylePatch::default()
  });
  let style = &ctl.slide_draft.snapshot.elements[0].style;
  assert_eq!(
    (style.align, style.font_size),
    (Some(TextAlign::Left), Some(52.0))
  );
  assert_eq!(ctl.history.undo_label(), Some("Edit layer typography"));
  ctl.slide_align_element(AlignAction::Left);
  assert_eq!(ctl.slide_draft.snapshot.elements[0].x, 0.05);
  assert_eq!(ctl.history.undo_label(), Some("Align layer"));

  // A locked layer refuses geometry and alignment but still takes text and style.
  ctl.slide_draft.snapshot.elements[0].locked = Some(true);
  let before = ctl.history.past.len();
  ctl.slide_update_element(&ElementPatch {
    x: Some(0.5),
    ..ElementPatch::default()
  });
  ctl.slide_update_element(&ElementPatch {
    rotation: Some(Some(5.0)),
    ..ElementPatch::default()
  });
  ctl.slide_align_element(AlignAction::Right);
  assert_eq!(ctl.history.past.len(), before);
  ctl.slide_update_element(&ElementPatch {
    opacity: Some(0.5),
    ..ElementPatch::default()
  });
  assert_eq!(ctl.slide_draft.snapshot.elements[0].opacity, Some(0.5));
  assert_eq!(ctl.history.past.len(), before + 1);

  // Stacking: content z1, text z2; send the content to the front -> text z1, content z2.
  ctl.slide_add_element(LayoutElementType::Text);
  ctl.slide_reorder_layer("el-content", ZOrderDirection::Front);
  let order: Vec<(String, f64)> = ctl
    .slide_draft
    .snapshot
    .elements
    .iter()
    .map(|el| (el.id.clone(), el.z))
    .collect();
  assert_eq!(
    order,
    [
      ("el-text-1".to_string(), 1.0),
      ("el-content".to_string(), 2.0)
    ]
  );
  assert_eq!(ctl.history.undo_label(), Some("Reorder layer"));
}
