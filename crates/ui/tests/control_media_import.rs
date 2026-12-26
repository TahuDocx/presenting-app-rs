#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn item(id: &str, kind: &str) -> Value {
  let ext = match kind {
    "image" => "png",
    "video" => "mp4",
    _ => "mp3",
  };
  json!({
    "id": id,
    "name": format!("{id}.{ext}"),
    "filePath": format!("C:/Media/{id}"),
    "kind": kind,
    "collections": [],
    "sizeBytes": 10,
    "codecStatus": "native",
    "addedAt": "2026-12-20T00:00:00.000Z",
    "mediaUrl": format!("media://local/C:/Media/{id}"),
    "isOutsideMediaFolder": false,
    "missingOnDisk": false
  })
}

fn outside_item(id: &str, kind: &str) -> Value {
  let mut value = item(id, kind);
  value["isOutsideMediaFolder"] = json!(true);
  value
}

fn snapshot(items: Vec<Value>, collections: &[&str]) -> Value {
  json!({
    "collections": collections,
    "items": items,
    "mediaFolder": "C:/Media"
  })
}

#[test]
fn control_media_import_load() {
  let be = FakeBackend::new();
  be.ok(
    "listMedia",
    snapshot(vec![item("m1", "image")], &["Backgrounds"]),
  )
  .fail("listMedia", "CORRUPT_DATA", "bad media.json");

  let mut ctl = ControlState::new();
  ctl.load_media(&be);

  assert_eq!(ctl.media_items.len(), 1);
  assert_eq!(ctl.media_items[0].record.id, "m1");
  assert_eq!(ctl.media_collections, vec!["Backgrounds"]);
  assert_eq!(ctl.media_folder, "C:/Media");

  ctl.load_media(&be);

  assert_eq!(ctl.media_items.len(), 1);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "bad media.json");
  assert_eq!(err_toast.detail.as_deref(), Some("[CORRUPT_DATA]"));
}

#[test]
fn control_media_import_paths() {
  let empty = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.import_media_paths(&empty, &[], None);
  assert!(empty.call_names().is_empty());

  let outside = FakeBackend::new();
  outside.ok(
    "importMediaFiles",
    json!({
      "snapshot": snapshot(
        vec![item("m1", "image"), item("m2", "video"), item("m3", "audio")],
        &[]
      ),
      "imported": [outside_item("o1", "video"), outside_item("o2", "image")]
    }),
  );
  let mut ctl = ControlState::new();
  ctl.import_media_paths(
    &outside,
    &["D:/a.mp4".to_string(), "D:/b.png".to_string()],
    Some("Backgrounds"),
  );
  assert_eq!(ctl.media_items.len(), 3);
  assert_eq!(ctl.status_message, "Imported 2 media item(s)");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Warning);
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "2 media file(s) outside Media Folder"
  );
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("Use \"Copy into Media Folder\" if moving libraries between computers.")
  );
  assert_eq!(
    outside.calls_to("importMediaFiles"),
    vec![json!([["D:/a.mp4", "D:/b.png"], "Backgrounds"])]
  );

  let inside = FakeBackend::new();
  inside.ok(
    "importMediaFiles",
    json!({
      "snapshot": snapshot(vec![item("m1", "image")], &[]),
      "imported": [item("m1", "image")]
    }),
  );
  let mut ctl = ControlState::new();
  ctl.import_media_paths(&inside, &["C:/Media/m1".to_string()], None);
  assert_eq!(ctl.status_message, "Imported 1 media item(s)");
  assert!(ctl.toasts.toasts.is_empty());
  assert_eq!(
    inside.calls_to("importMediaFiles"),
    vec![json!([["C:/Media/m1"], null])]
  );

  let bad = FakeBackend::new();
  bad.fail("importMediaFiles", "INVALID_INPUT", "Unsupported file");
  let mut ctl = ControlState::new();
  ctl.import_media_paths(&bad, &["D:/a.mp4".to_string()], None);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "Unsupported file");
  assert_eq!(err_toast.detail.as_deref(), Some("[INVALID_INPUT]"));
}

#[test]
fn control_media_import_pick() {
  let none = FakeBackend::new();
  none.ok("pickMediaFiles", json!([]));
  let mut ctl = ControlState::new();
  ctl.pick_and_import_media(&none, None);
  assert_eq!(none.call_names(), vec!["pickMediaFiles"]);

  let some = FakeBackend::new();
  some.ok("pickMediaFiles", json!(["D:/c.png"]));
  some.ok(
    "importMediaFiles",
    json!({
      "snapshot": snapshot(vec![], &[]),
      "imported": []
    }),
  );
  let mut ctl = ControlState::new();
  ctl.pick_and_import_media(&some, Some("Stills"));
  assert_eq!(
    some.call_names(),
    vec!["pickMediaFiles", "importMediaFiles"]
  );
  assert_eq!(
    some.calls_to("importMediaFiles"),
    vec![json!([["D:/c.png"], "Stills"])]
  );

  let broken = FakeBackend::new();
  broken.fail("pickMediaFiles", "INTERNAL", "dialog");
  let mut ctl = ControlState::new();
  ctl.pick_and_import_media(&broken, None);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "dialog");
  assert_eq!(err_toast.detail.as_deref(), Some("[INTERNAL]"));
}

#[test]
fn control_media_import_copy() {
  let ok = FakeBackend::new();
  ok.ok(
    "copyMediaToFolder",
    snapshot(vec![item("m1", "image")], &[]),
  );
  let mut ctl = ControlState::new();
  ctl.copy_media_to_folder(&ok, "m1");
  assert_eq!(ctl.status_message, "Copied media into Media Folder");
  assert_eq!(ctl.media_items.len(), 1);
  assert_eq!(ok.calls_to("copyMediaToFolder"), vec![json!(["m1"])]);

  let bad = FakeBackend::new();
  bad.fail("copyMediaToFolder", "INVALID_INPUT", "Unsupported file");
  let mut ctl = ControlState::new();
  ctl.copy_media_to_folder(&bad, "m1");
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "Unsupported file");
  assert_eq!(err_toast.detail.as_deref(), Some("[INVALID_INPUT]"));
}
