#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::media::{MediaItem, MediaTranscodeProgress, MediaTranscodeStatus};
use presenting_core::types::{
  AudioState, AudioStatus, BackgroundFit, BackgroundKind, BackgroundSource, BackgroundSpec,
  ShowState,
};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::output::PresentSlideOptions;
use serde_json::{Value, json};
use support::FakeBackend;

fn item(id: &str, kind: &str, loop_pref: Option<bool>) -> MediaItem {
  let ext = match kind {
    "image" => "png",
    "video" => "mp4",
    _ => "mp3",
  };
  let mut value: Value = json!({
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
  });
  if let Some(flag) = loop_pref {
    value["loop"] = json!(flag);
  }
  serde_json::from_value(value).unwrap()
}

fn options(release_clear: bool) -> PresentSlideOptions {
  PresentSlideOptions {
    release_clear,
    ..PresentSlideOptions::default()
  }
}

fn progress(media_id: &str, status: MediaTranscodeStatus, percent: f64) -> MediaTranscodeProgress {
  MediaTranscodeProgress {
    media_id: media_id.to_string(),
    status,
    percent,
    output_path: None,
    message: None,
  }
}

#[test]
fn control_media_present_locked() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.output_locked = true;

  ctl.present_media_background(&be, &item("i1", "image", None), &options(false));
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to change live background"
  );

  ctl.play_media_audio(&be, &item("a1", "audio", None));
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to change audio"
  );
  assert_eq!(ctl.output.output_state.rev, 0);
}

#[test]
fn control_media_present_background() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  ctl.present_media_background(&be, &item("i1", "image", None), &options(false));
  assert_eq!(ctl.status_message, "Live Background: i1.png");
  assert_eq!(
    ctl.output.output_state.background,
    Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: "media://local/C:/Media/i1".to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(false),
    })
  );
  assert_eq!(
    ctl.output.output_state.background_source,
    Some(BackgroundSource::Media)
  );
  assert_eq!(ctl.output.output_state.rev, 1);

  ctl.present_media_background(&be, &item("v2", "video", None), &options(false));
  assert_eq!(
    ctl
      .output
      .output_state
      .background
      .as_ref()
      .unwrap()
      .loop_playback,
    Some(true)
  );

  ctl.present_media_background(&be, &item("v3", "video", Some(false)), &options(false));
  assert_eq!(
    ctl
      .output
      .output_state
      .background
      .as_ref()
      .unwrap()
      .loop_playback,
    Some(false)
  );

  ctl.present_media_background(&be, &item("i4", "image", Some(true)), &options(false));
  assert_eq!(
    ctl
      .output
      .output_state
      .background
      .as_ref()
      .unwrap()
      .loop_playback,
    Some(false)
  );

  let mut ctl = ControlState::new();
  ctl.output.set_show_state(&be, ShowState::Clear);
  ctl.present_media_background(&be, &item("i1", "image", None), &options(true));
  assert_eq!(ctl.output.output_state.show_state, ShowState::Program);
  assert_eq!(ctl.output.output_state.clear_held, Some(false));
}

#[test]
fn control_media_present_audio() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  let a1 = item("a1", "audio", None);

  ctl.present_media_background(&be, &a1, &options(false));
  assert_eq!(ctl.status_message, "Playing Audio: a1.mp3");
  assert_eq!(
    ctl.output.output_state.audio,
    AudioState {
      src: Some("media://local/C:/Media/a1".to_string()),
      status: AudioStatus::Playing,
      volume: 1.0,
      loop_playback: Some(false),
    }
  );
  assert!(!ctl.output.output_state.cleared.audio);

  ctl.play_media_audio(&be, &a1);
  assert_eq!(ctl.status_message, "Paused Audio: a1.mp3");
  assert_eq!(ctl.output.output_state.audio.status, AudioStatus::Paused);

  ctl.play_media_audio(&be, &a1);
  assert_eq!(ctl.status_message, "Playing Audio: a1.mp3");

  let a2 = item("a2", "audio", Some(true));
  ctl.play_media_audio(&be, &a2);
  assert_eq!(ctl.output.output_state.audio.status, AudioStatus::Playing);
  assert_eq!(ctl.output.output_state.audio.loop_playback, Some(true));
}

#[test]
fn control_media_present_progress() {
  let mut ctl = ControlState::new();

  ctl.handle_media_transcode_progress(progress("m5", MediaTranscodeStatus::Running, 25.0));
  assert_eq!(
    ctl.transcode_jobs.get("m5"),
    Some(&progress("m5", MediaTranscodeStatus::Running, 25.0))
  );

  ctl.handle_media_transcode_progress(progress("m6", MediaTranscodeStatus::Running, 0.0));
  assert_eq!(ctl.transcode_jobs.len(), 2);

  for status in [
    MediaTranscodeStatus::Completed,
    MediaTranscodeStatus::Cancelled,
    MediaTranscodeStatus::Error,
  ] {
    ctl.handle_media_transcode_progress(progress("m5", MediaTranscodeStatus::Running, 25.0));
    assert!(ctl.transcode_jobs.contains_key("m5"));
    ctl.handle_media_transcode_progress(progress("m5", status, 100.0));
    assert!(!ctl.transcode_jobs.contains_key("m5"));
  }
}
