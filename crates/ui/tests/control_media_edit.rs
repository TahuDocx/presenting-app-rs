#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::media::{MediaTranscodeProgress, MediaTranscodeStatus};
use presenting_core::settings::MediaClickBehavior;
use presenting_core::types::{AudioState, AudioStatus, BackgroundKind, BackgroundSpec};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::output::PresentSlideOptions;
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

fn snapshot(items: Vec<Value>, collections: &[&str]) -> Value {
  json!({
    "collections": collections,
    "items": items,
    "mediaFolder": "C:/Media"
  })
}

fn job(media_id: &str, percent: f64) -> MediaTranscodeProgress {
  MediaTranscodeProgress {
    media_id: media_id.to_string(),
    status: MediaTranscodeStatus::Running,
    percent,
    output_path: None,
    message: None,
  }
}

#[test]
fn control_media_edit_transcode() {
  let ok = FakeBackend::new();
  ok.ok(
    "transcodeMedia",
    snapshot(vec![item("m5", "video")], &["Backgrounds"]),
  );
  let mut ctl = ControlState::new();
  ctl.transcode_jobs.insert("m5".to_string(), job("m5", 0.0));
  ctl.transcode_media(&ok, "m5", false);
  assert!(ctl.transcode_jobs.is_empty());
  assert_eq!(ctl.status_message, "Transcode to MP4 complete");
  assert_eq!(ok.calls_to("transcodeMedia"), vec![json!(["m5", false])]);

  let bad = FakeBackend::new();
  bad.fail("transcodeMedia", "FFMPEG_FAILED", "ffmpeg exited 1");
  let mut ctl = ControlState::new();
  ctl.transcode_media(&bad, "m5", true);
  assert!(ctl.transcode_jobs.is_empty());
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.detail.as_deref(), Some("[FFMPEG_FAILED]"));
  assert_eq!(bad.calls_to("transcodeMedia"), vec![json!(["m5", true])]);

  let cancel_ok = FakeBackend::new();
  cancel_ok.ok("cancelMediaTranscode", json!(null));
  let mut ctl = ControlState::new();
  ctl.transcode_jobs.insert("m5".to_string(), job("m5", 40.0));
  ctl.cancel_media_transcode(&cancel_ok, "m5");
  assert!(ctl.transcode_jobs.is_empty());
  assert_eq!(ctl.status_message, "Transcode cancelled");

  let cancel_bad = FakeBackend::new();
  cancel_bad.fail("cancelMediaTranscode", "NOT_FOUND", "no job");
  let mut ctl = ControlState::new();
  ctl.transcode_jobs.insert("m5".to_string(), job("m5", 40.0));
  ctl.cancel_media_transcode(&cancel_bad, "m5");
  assert!(ctl.transcode_jobs.contains_key("m5"));
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "no job");
  assert_eq!(err_toast.detail.as_deref(), Some("[NOT_FOUND]"));
}

#[test]
fn control_media_edit_collections() {
  let created = FakeBackend::new();
  created.ok(
    "createMediaCollection",
    snapshot(vec![item("m1", "image")], &["Backgrounds", "Easter"]),
  );
  let mut ctl = ControlState::new();
  ctl.create_media_collection(&created, "Easter");
  assert_eq!(ctl.media_collections.last().unwrap(), "Easter");
  assert_eq!(ctl.status_message, "Ready");
  assert_eq!(
    created.calls_to("createMediaCollection"),
    vec![json!(["Easter"])]
  );

  let create_bad = FakeBackend::new();
  create_bad.fail("createMediaCollection", "INVALID_INPUT", "Name taken");
  let mut ctl = ControlState::new();
  ctl.create_media_collection(&create_bad, "Easter");
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "Name taken");

  let mut tagged = item("m1", "image");
  tagged["collections"] = json!(["Easter"]);
  let set_ok = FakeBackend::new();
  set_ok.ok("setMediaCollections", snapshot(vec![tagged], &["Easter"]));
  let mut ctl = ControlState::new();
  ctl.set_media_item_collections(&set_ok, "m1", &["Easter".to_string()]);
  assert_eq!(ctl.media_items[0].record.collections, vec!["Easter"]);
  assert_eq!(
    set_ok.calls_to("setMediaCollections"),
    vec![json!(["m1", ["Easter"]])]
  );

  let set_bad = FakeBackend::new();
  set_bad.fail("setMediaCollections", "INVALID_INPUT", "Bad collection");
  let mut ctl = ControlState::new();
  ctl.set_media_item_collections(&set_bad, "m1", &["Easter".to_string()]);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "Bad collection");

  let reveal_bad = FakeBackend::new();
  reveal_bad.fail("revealMedia", "INTERNAL", "no shell");
  let mut ctl = ControlState::new();
  ctl.reveal_media(&reveal_bad, "m1");
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "no shell");
  assert_eq!(err_toast.detail.as_deref(), Some("[INTERNAL]"));
}

#[test]
fn control_media_edit_remove() {
  let seeded = FakeBackend::new();
  seeded.ok("listMedia", snapshot(vec![item("m1", "image")], &[]));

  let ok = FakeBackend::new();
  ok.ok("removeMedia", snapshot(vec![], &[]));

  let mut ctl = ControlState::new();
  ctl.load_media(&seeded);
  ctl.preview_media_id = Some("m1".to_string());
  ctl.remove_media(&ok, "m1");
  assert_eq!(ctl.preview_media_id, None);
  assert_eq!(ctl.status_message, "Removed media reference");
  assert!(ctl.media_items.is_empty());
  assert_eq!(ok.calls_to("removeMedia"), vec![json!(["m1"])]);

  let mut ctl = ControlState::new();
  ctl.load_media(&seeded);
  ctl.preview_media_id = Some("m9".to_string());
  ctl.remove_media(&ok, "m1");
  assert_eq!(ctl.preview_media_id.as_deref(), Some("m9"));

  let bad = FakeBackend::new();
  bad.fail("removeMedia", "IO_ERROR", "delete failed");
  let mut ctl = ControlState::new();
  ctl.load_media(&seeded);
  ctl.remove_media(&bad, "m1");
  assert_eq!(ctl.media_items.len(), 1);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "delete failed");
  assert_eq!(err_toast.detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_media_edit_simple() {
  let mut ctl = ControlState::new();
  ctl.set_media_active_collection("Easter");
  assert_eq!(ctl.media_active_collection, "Easter");
  ctl.set_preview_media_id(Some("m2".to_string()));
  assert_eq!(ctl.preview_media_id.as_deref(), Some("m2"));
  ctl.set_preview_media_id(None);
  assert_eq!(ctl.preview_media_id, None);

  let ok = FakeBackend::new();
  let mut saved = ctl.settings.library.clone();
  saved.media_click_behavior = MediaClickBehavior::SingleClickShow;
  ok.ok("saveLibrarySettings", json!(saved));
  ctl.set_media_click_behavior(&ok, MediaClickBehavior::SingleClickShow);
  assert_eq!(
    ctl.settings.library.media_click_behavior,
    MediaClickBehavior::SingleClickShow
  );
  assert_eq!(
    ok.calls_to("saveLibrarySettings"),
    vec![json!([{"mediaClickBehavior": "singleClickShow"}])]
  );

  let bad = FakeBackend::new();
  bad.fail("saveLibrarySettings", "IO_ERROR", "ro");
  ctl.settings.library.media_click_behavior = MediaClickBehavior::SingleClickShow;
  ctl.set_media_click_behavior(&bad, MediaClickBehavior::SinglePreviewDoubleShow);
  assert_eq!(
    ctl.settings.library.media_click_behavior,
    MediaClickBehavior::SinglePreviewDoubleShow
  );
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "ro");
  assert_eq!(err_toast.detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_media_edit_loop() {
  let both = FakeBackend::new();
  both.ok(
    "setMediaLoop",
    snapshot(vec![item("v1", "video"), item("a1", "audio")], &[]),
  );
  let mut ctl = ControlState::new();
  ctl.output.set_background(
    &both,
    Some(BackgroundSpec {
      kind: BackgroundKind::Video,
      src: "media://local/C:/Media/v1".to_string(),
      fit: None,
      muted: None,
      loop_playback: Some(true),
    }),
    &PresentSlideOptions::default(),
  );

  let rev = ctl.output.output_state.rev;
  ctl.set_media_item_loop(&both, "v1", false);
  assert_eq!(ctl.status_message, "Loop disabled: v1.mp4");
  let background = ctl.output.output_state.background.clone().unwrap();
  assert_eq!(background.loop_playback, Some(false));
  assert_eq!(ctl.output.output_state.rev, rev + 1);

  ctl
    .output
    .set_background(&both, None, &PresentSlideOptions::default());
  let rev = ctl.output.output_state.rev;
  ctl.set_media_item_loop(&both, "v1", true);
  assert_eq!(ctl.status_message, "Loop enabled: v1.mp4");
  assert_eq!(ctl.output.output_state.rev, rev);

  ctl.output.set_output(&both, |state| {
    state.audio = AudioState {
      src: Some("media://local/C:/Media/a1".to_string()),
      status: AudioStatus::Playing,
      volume: 1.0,
      loop_playback: Some(false),
    };
  });
  let rev = ctl.output.output_state.rev;
  ctl.set_media_item_loop(&both, "a1", true);
  assert_eq!(ctl.status_message, "Loop enabled: a1.mp3");
  assert_eq!(ctl.output.output_state.audio.loop_playback, Some(true));
  assert_eq!(ctl.output.output_state.rev, rev + 1);

  let missing = FakeBackend::new();
  missing.ok("setMediaLoop", snapshot(vec![], &[]));
  let mut ctl = ControlState::new();
  let rev = ctl.output.output_state.rev;
  ctl.set_media_item_loop(&missing, "v1", true);
  assert_eq!(ctl.status_message, "Loop enabled");
  assert_eq!(ctl.output.output_state.rev, rev);
  ctl.set_media_item_loop(&missing, "v1", false);
  assert_eq!(ctl.status_message, "Loop disabled");
  assert_eq!(ctl.output.output_state.rev, rev);

  let bad = FakeBackend::new();
  bad.fail("setMediaLoop", "IO_ERROR", "loop failed");
  let mut ctl = ControlState::new();
  ctl.set_media_item_loop(&bad, "v1", true);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "loop failed");
  assert_eq!(err_toast.detail.as_deref(), Some("[IO_ERROR]"));
}
