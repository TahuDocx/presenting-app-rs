#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::media::MediaItem;
use presenting_core::service::ServiceItem;
use presenting_core::types::{VideoPlaybackState, VideoPlaybackStatus};
use presenting_ui::state::control::ControlState;
use serde_json::json;
use support::FakeBackend;

const T: i64 = 1_766_200_000_000;

fn new_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = T;
  ctl.media_items = vec![
    serde_json::from_value::<MediaItem>(json!({
      "id": "v1",
      "name": "v1.mp4",
      "filePath": "C:/Media/v1.mp4",
      "mediaUrl": "media://local/v1.mp4",
      "kind": "video",
      "collections": [],
      "sizeBytes": 0,
      "codecStatus": "native",
      "isOutsideMediaFolder": false,
      "missingOnDisk": false,
      "addedAt": ""
    }))
    .unwrap(),
  ];
  ctl.status_message = "X".to_string();
  ctl
}

fn vitem() -> ServiceItem {
  serde_json::from_value(json!({
    "id": "i-vid",
    "kind": "media",
    "title": "Clip",
    "mediaKind": "video",
    "mediaId": "v1",
    "mediaSrc": "media://local/old-clip.mp4"
  }))
  .unwrap()
}

fn live(ctl: &ControlState) -> Option<VideoPlaybackState> {
  ctl.output.output_state.video_playback.clone().flatten()
}

fn run_transport_sequence(be: &FakeBackend, ctl: &mut ControlState) {
  ctl.video_present(be, &vitem());
  assert_eq!(ctl.output.output_state.rev, 1);

  ctl.video_set_duration(be, 60.0);
  assert_eq!(ctl.output.output_state.rev, 2);

  ctl.now_ms = T + 2500;
  ctl.video_pause(be);
  let pb = live(ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Paused);
  assert_eq!(pb.position_sec, 2.5);
  assert_eq!(pb.sent_at, (T + 2500) as f64);

  ctl.now_ms = T + 4000;
  ctl.video_play(be);
  let pb = live(ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(pb.position_sec, 2.5);
  assert_eq!(pb.sent_at, (T + 4000) as f64);
  assert_eq!(pb.seek_rev, 0);

  ctl.now_ms = T + 5000;
  ctl.video_seek(be, 30.0);
  let pb = live(ctl).unwrap();
  assert_eq!(pb.position_sec, 30.0);
  assert_eq!(pb.seek_rev, 1);

  ctl.video_seek(be, 999.0);
  let pb = live(ctl).unwrap();
  assert_eq!(pb.position_sec, 60.0);
  assert_eq!(pb.seek_rev, 2);

  ctl.video_seek(be, -4.0);
  let pb = live(ctl).unwrap();
  assert_eq!(pb.position_sec, 0.0);
  assert_eq!(pb.seek_rev, 3);

  ctl.video_set_loop(be, true);
  assert!(live(ctl).unwrap().loop_playback);

  ctl.video_set_volume(be, 1.5);
  assert_eq!(live(ctl).unwrap().volume, 1.0);
  assert_eq!(ctl.video_volume, 1.0);

  ctl.video_set_volume(be, f64::NAN);
  assert_eq!(live(ctl).unwrap().volume, 0.0);
  assert_eq!(ctl.video_volume, 0.0);

  ctl.video_set_volume(be, 0.25);
  assert_eq!(live(ctl).unwrap().volume, 0.25);
  assert_eq!(ctl.video_volume, 0.25);

  ctl.video_set_muted(be, true);
  assert!(live(ctl).unwrap().muted);

  ctl.now_ms = T + 5500;
  ctl.video_report_time(be, 12.5);
  let pb = live(ctl).unwrap();
  assert_eq!(pb.position_sec, 12.5);
  assert_eq!(pb.sent_at, (T + 5500) as f64);

  ctl.video_set_duration(be, 90.0);
  assert_eq!(live(ctl).unwrap().duration_sec, 90.0);

  ctl.video_set_duration(be, -1.0);
  assert_eq!(live(ctl).unwrap().duration_sec, 90.0);
  assert_eq!(ctl.output.output_state.rev, 15);
}

#[test]
fn control_vid_present() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();
  let item = vitem();

  ctl.output_locked = true;
  ctl.video_present(&be, &item);
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to play video"
  );
  assert_eq!(ctl.video_error, None);
  assert_eq!(live(&ctl), None);
  assert_eq!(ctl.output.output_state.rev, 0);

  ctl.output_locked = false;
  ctl.status_message = "X".to_string();
  ctl.media_items[0].missing_on_disk = true;
  ctl.video_present(&be, &item);
  assert_eq!(
    ctl.video_error,
    Some("Video file is missing: Clip".to_string())
  );
  assert_eq!(ctl.status_message, "X");
  assert_eq!(ctl.output.output_state.rev, 0);

  ctl.media_items[0].missing_on_disk = false;
  let no_src: ServiceItem = serde_json::from_value(json!({
    "id": "i2",
    "kind": "media",
    "title": "Clip",
    "mediaKind": "video"
  }))
  .unwrap();
  ctl.video_present(&be, &no_src);
  assert_eq!(
    ctl.video_error,
    Some("Video has no source: Clip".to_string())
  );
  assert_eq!(ctl.output.output_state.rev, 0);

  ctl.video_volume = 0.5;
  ctl.video_error = Some("old".to_string());
  ctl.video_present(&be, &item);
  assert_eq!(
    live(&ctl),
    Some(VideoPlaybackState {
      src: "media://local/v1.mp4".to_string(),
      status: VideoPlaybackStatus::Playing,
      position_sec: 0.0,
      sent_at: 1_766_200_000_000.0,
      duration_sec: 0.0,
      loop_playback: false,
      volume: 0.5,
      muted: false,
      seek_rev: 0,
    })
  );
  assert_eq!(ctl.video_error, None);
  assert_eq!(ctl.status_message, "Playing Video: Clip");
  assert_eq!(ctl.output.output_state.rev, 1);
  assert_eq!(ctl.output.output_state.idle_output, Some(None));

  ctl.video_seek(&be, 0.0);
  assert_eq!(live(&ctl).unwrap().seek_rev, 1);
  assert_eq!(ctl.output.output_state.rev, 2);

  ctl.video_present(&be, &item);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 0.0);
  assert_eq!(pb.seek_rev, 2);
  assert_eq!(ctl.output.output_state.rev, 3);
  assert_eq!(ctl.status_message, "Playing Video: Clip");
}

#[test]
fn control_vid_transport() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();
  run_transport_sequence(&be, &mut ctl);
}

#[test]
fn control_vid_ended() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();
  run_transport_sequence(&be, &mut ctl);

  ctl.now_ms = T + 6200;
  ctl.video_ended(&be);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(pb.position_sec, 0.0);
  assert_eq!(pb.sent_at, (T + 6200) as f64);
  assert_eq!(pb.seek_rev, 4);
  assert_eq!(ctl.output.output_state.rev, 16);

  ctl.video_set_loop(&be, false);
  assert_eq!(ctl.output.output_state.rev, 17);

  ctl.now_ms = T + 6300;
  ctl.video_ended(&be);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Ended);
  assert_eq!(pb.position_sec, 90.0);
  assert_eq!(pb.sent_at, (T + 6300) as f64);
  assert_eq!(ctl.output.output_state.rev, 18);

  ctl.video_ended(&be);
  assert_eq!(ctl.output.output_state.rev, 18);

  ctl.now_ms = T + 6400;
  ctl.video_pause(&be);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Ended);
  assert_eq!(pb.position_sec, 90.0);
  assert_eq!(pb.sent_at, (T + 6300) as f64);
  assert_eq!(ctl.output.output_state.rev, 19);

  ctl.now_ms = T + 6500;
  ctl.video_play(&be);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(pb.position_sec, 0.0);
  assert_eq!(pb.sent_at, (T + 6500) as f64);
  assert_eq!(pb.seek_rev, 5);
  assert_eq!(ctl.output.output_state.rev, 20);

  ctl.video_pause(&be);
  assert_eq!(ctl.output.output_state.rev, 21);
  ctl.video_ended(&be);
  assert_eq!(ctl.output.output_state.rev, 21);
}

#[test]
fn control_vid_no_live() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();

  ctl.video_play(&be);
  ctl.video_pause(&be);
  ctl.video_seek(&be, 5.0);
  ctl.video_set_loop(&be, true);
  ctl.video_set_muted(&be, true);
  ctl.video_report_time(&be, 3.0);
  ctl.video_set_duration(&be, 9.0);
  ctl.video_ended(&be);
  ctl.video_stop(&be);
  assert_eq!(ctl.output.output_state.rev, 0);
  assert_eq!(live(&ctl), None);

  ctl.video_set_volume(&be, 0.4);
  assert_eq!(ctl.video_volume, 0.4);
  assert_eq!(ctl.output.output_state.rev, 0);
}

#[test]
fn control_vid_fail_stop() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();
  let item = vitem();

  ctl.video_fail(&be, "boom");
  assert_eq!(ctl.video_error, Some("boom".to_string()));
  assert_eq!(ctl.status_message, "boom");
  assert_eq!(ctl.output.output_state.rev, 0);

  ctl.video_present(&be, &item);
  assert_eq!(ctl.output.output_state.rev, 1);

  ctl.video_fail(&be, "bad codec");
  assert_eq!(ctl.video_error, Some("bad codec".to_string()));
  assert_eq!(ctl.status_message, "bad codec");
  assert_eq!(ctl.output.output_state.video_playback, Some(None));
  assert_eq!(ctl.output.output_state.rev, 2);

  ctl.video_present(&be, &item);
  assert_eq!(ctl.status_message, "Playing Video: Clip");
  assert_eq!(ctl.output.output_state.rev, 3);

  ctl.video_stop(&be);
  assert_eq!(ctl.output.output_state.video_playback, Some(None));
  assert_eq!(ctl.output.output_state.rev, 4);
  assert_eq!(ctl.video_error, None);
  assert_eq!(ctl.status_message, "Playing Video: Clip");

  ctl.video_stop(&be);
  assert_eq!(ctl.output.output_state.rev, 4);
}

#[test]
fn control_vid_shortcut() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();

  assert!(!ctl.handle_video_shortcut(&be, " ", "Space"));
  assert_eq!(ctl.output.output_state.rev, 0);

  ctl.video_present(&be, &vitem());
  assert_eq!(ctl.output.output_state.rev, 1);
  ctl.video_set_duration(&be, 60.0);

  ctl.now_ms = T + 10_000;
  assert!(ctl.handle_video_shortcut(&be, " ", "Space"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Paused);
  assert_eq!(pb.position_sec, 10.0);

  ctl.now_ms = T + 11_000;
  assert!(ctl.handle_video_shortcut(&be, "a", "Space"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(pb.position_sec, 10.0);
  assert_eq!(pb.sent_at, (T + 11_000) as f64);
  assert_eq!(pb.seek_rev, 0);

  ctl.now_ms = T + 13_000;
  assert!(ctl.handle_video_shortcut(&be, "ArrowRight", "ArrowRight"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 17.0);
  assert_eq!(pb.seek_rev, 1);

  ctl.now_ms = T + 13_500;
  assert!(ctl.handle_video_shortcut(&be, "ArrowLeft", "ArrowLeft"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 12.5);
  assert_eq!(pb.seek_rev, 2);

  let rev_before = ctl.output.output_state.rev;
  assert!(!ctl.handle_video_shortcut(&be, "a", "KeyA"));
  assert_eq!(ctl.output.output_state.rev, rev_before);
}

#[test]
fn control_vid_shortcut_seek() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();

  ctl.video_present(&be, &vitem());
  ctl.video_set_duration(&be, 60.0);
  ctl.now_ms = T;

  assert!(ctl.handle_video_shortcut(&be, "ArrowLeft", "ArrowLeft"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 0.0);
  assert_eq!(pb.seek_rev, 1);

  assert!(ctl.handle_video_shortcut(&be, "ArrowRight", "ArrowRight"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 5.0);
  assert_eq!(pb.seek_rev, 2);

  ctl.now_ms = T + 3000;
  ctl.video_seek(&be, 7.0);
  assert_eq!(live(&ctl).unwrap().seek_rev, 3);

  assert!(ctl.handle_video_shortcut(&be, "ArrowLeft", "ArrowLeft"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 2.0);
  assert_eq!(pb.seek_rev, 4);

  assert!(ctl.handle_video_shortcut(&be, "ArrowLeft", "ArrowLeft"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.position_sec, 0.0);
  assert_eq!(pb.seek_rev, 5);

  ctl.video_ended(&be);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Ended);
  assert_eq!(pb.position_sec, 60.0);

  assert!(ctl.handle_video_shortcut(&be, "ArrowRight", "ArrowRight"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Paused);
  assert_eq!(pb.position_sec, 60.0);
  assert_eq!(pb.seek_rev, 6);

  assert!(ctl.handle_video_shortcut(&be, " ", "Space"));
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(pb.position_sec, 60.0);
  assert_eq!(pb.seek_rev, 6);
}
