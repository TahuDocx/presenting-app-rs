#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItemKind, Song};
use presenting_core::service::ServicePlaylist;
use presenting_core::settings::CrossItemNext;
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundPriority, BackgroundSpec, InitialOutputMode,
};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

fn new_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl
}

fn names(be: &FakeBackend) -> Vec<String> {
  be.call_names()
}

fn playlist() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "sunday-1",
    "name": "Sunday",
    "createdAt": "2026-12-13T00:00:00.000Z",
    "updatedAt": "2026-12-13T00:00:00.000Z",
    "items": [
      { "id": "item-1", "kind": "song", "title": "Amazing Grace", "songSlug": "amazing-grace" },
      {
        "id": "item-2",
        "kind": "song",
        "title": "How Great Thou Art",
        "songSlug": "how-great",
        "subtitle": "Key of A"
      }
    ]
  }))
  .unwrap()
}

fn spec(kind: BackgroundKind, src: &str) -> BackgroundSpec {
  BackgroundSpec {
    kind,
    src: src.to_string(),
    fit: Some(BackgroundFit::Contain),
    muted: Some(true),
    loop_playback: Some(true),
  }
}

fn grace() -> Song {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "tags": [],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nAmazing grace",
    "sections": [{
      "id": "v1",
      "label": "Verse 1",
      "type": "verse",
      "slides": [
        {"id": "s1", "lines": ["Amazing grace"]},
        {"id": "s2", "lines": ["How sweet"]}
      ]
    }]
  }))
  .unwrap()
}

#[test]
fn control_settings_apply_empty() {
  let be = FakeBackend::new();
  let mut ctl = new_ctl();

  let ok = ctl.apply_settings_update(&be, &json!({}), &json!({}));

  assert!(ok);
  assert_eq!(ctl.status_message, "Settings saved");
  assert!(be.call_names().is_empty());
}

#[test]
fn control_settings_apply_safe_area() {
  let be = FakeBackend::new();
  be.ok("saveMachineSettings", json!({"safeAreaPct": 7}));
  let mut ctl = new_ctl();

  let ok = ctl.apply_settings_update(&be, &json!({"safeAreaPct": 7}), &json!({}));

  assert!(ok);
  assert_eq!(ctl.status_message, "Settings saved");
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(7.0));
  assert_eq!(
    be.calls_to("saveMachineSettings"),
    vec![json!([{"safeAreaPct": 7}])]
  );
  assert_eq!(names(&be), vec!["saveMachineSettings", "broadcastOutput"]);

  let be2 = FakeBackend::new();
  be2.ok("saveMachineSettings", json!({"safeAreaPct": 20}));
  let mut ctl2 = new_ctl();
  assert!(ctl2.apply_settings_update(&be2, &json!({"safeAreaPct": 20}), &json!({})));
  assert_eq!(ctl2.output.output_state.safe_area_pct, Some(15.0));
}

#[test]
fn control_settings_apply_machine_fail() {
  let be = FakeBackend::new();
  be.fail("saveMachineSettings", "IO_ERROR", "disk full");
  let mut ctl = new_ctl();

  let ok = ctl.apply_settings_update(
    &be,
    &json!({"safeAreaPct": 3}),
    &json!({"crossItemNext": "blank"}),
  );

  assert!(!ok);
  assert_eq!(ctl.status_message, "S0");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "disk full");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(names(&be), vec!["saveMachineSettings", "logError"]);
  assert_eq!(
    ctl.settings.library.cross_item_next,
    CrossItemNext::NextItem
  );
}

#[test]
fn control_settings_apply_displays() {
  let be = FakeBackend::new();
  be.ok("saveMachineSettings", json!({}));
  be.ok("setOutputDisplay", json!({"outputMonitor": "display-2"}));
  be.ok("setStageDisplay", json!({}));
  be.ok(
    "setConfidenceDisplay",
    json!({"confidenceMonitor": "display-3"}),
  );
  be.ok(
    "getRemoteStatus",
    json!({"enabled":true,"running":true,"port":4545,"pin":"123456","pinLength":6,"selectedAddress":null,"url":"http://192.168.1.5:4545","qrSvg":null,"interfaces":[],"connectedClients":[],"maxFailedAttempts":5,"lockoutSeconds":60}),
  );
  let mut ctl = new_ctl();

  let ok = ctl.apply_settings_update(
    &be,
    &json!({"outputMonitor":"display-2","stageMonitor":null,"confidenceMonitor":"display-3","remote":{"enabled":true,"port":4545}}),
    &json!({}),
  );

  assert!(ok);
  assert_eq!(
    names(&be),
    vec![
      "saveMachineSettings",
      "setOutputDisplay",
      "setStageDisplay",
      "setConfidenceDisplay",
      "getRemoteStatus"
    ]
  );
  assert_eq!(be.calls_to("setOutputDisplay"), vec![json!(["display-2"])]);
  assert_eq!(be.calls_to("setStageDisplay"), vec![json!([null])]);
  assert_eq!(
    be.calls_to("setConfidenceDisplay"),
    vec![json!(["display-3"])]
  );
  assert_eq!(ctl.remote_status.as_ref().unwrap().port, 4545);
  assert_eq!(
    ctl.settings.machine.confidence_monitor.as_deref(),
    Some("display-3")
  );

  let be_b = FakeBackend::new();
  be_b.ok("saveMachineSettings", json!({}));
  be_b.ok(
    "getRemoteStatus",
    json!({"enabled":true,"running":true,"port":4545,"pin":"123456","pinLength":6,"selectedAddress":null,"url":"http://192.168.1.5:4545","qrSvg":null,"interfaces":[],"connectedClients":[],"maxFailedAttempts":5,"lockoutSeconds":60}),
  );
  let mut ctl_b = new_ctl();
  assert!(ctl_b.apply_settings_update(&be_b, &json!({"pinLength": 6}), &json!({})));
  assert_eq!(names(&be_b), vec!["saveMachineSettings", "getRemoteStatus"]);

  let be_c = FakeBackend::new();
  be_c.ok("saveMachineSettings", json!({}));
  be_c.ok("setOutputDisplay", json!({}));
  let mut ctl_c = new_ctl();
  assert!(ctl_c.apply_settings_update(&be_c, &json!({"outputMonitor": "x"}), &json!({})));
  assert_eq!(
    names(&be_c),
    vec!["saveMachineSettings", "setOutputDisplay"]
  );

  let be_d = FakeBackend::new();
  be_d.ok("saveMachineSettings", json!({}));
  be_d.fail("setOutputDisplay", "IO_ERROR", "no display");
  let mut ctl_d = new_ctl();
  assert!(ctl_d.apply_settings_update(&be_d, &json!({"outputMonitor": "display-9"}), &json!({})));
  assert_eq!(ctl_d.status_message, "Settings saved");
  assert_eq!(ctl_d.toasts.toasts[0].title, "no display");
  assert_eq!(ctl_d.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(
    names(&be_d),
    vec!["saveMachineSettings", "setOutputDisplay", "logError"]
  );
}

#[test]
fn control_settings_apply_background() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = new_ctl();

  ctl.output.reset_output();
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"backgroundPriority": "media"})));
  assert_eq!(
    ctl.output.output_state.background_priority,
    BackgroundPriority::Media
  );
  assert_eq!(ctl.output.output_state.rev, 1);
  assert_eq!(names(&be), vec!["saveLibrarySettings", "broadcastOutput"]);

  ctl.output.reset_output();
  assert!(ctl.apply_settings_update(
    &be,
    &json!({}),
    &json!({"emptyBackground": {"mode": "logo"}, "logoMedia": "logo.png"})
  ));
  let image = spec(BackgroundKind::Image, "logo.png");
  assert_eq!(
    ctl.output.output_state.empty_background,
    Some(image.clone())
  );
  assert_eq!(ctl.output.output_state.logo_media, Some(Some(image)));
  assert_eq!(ctl.output.output_state.rev, 2);

  ctl.output.reset_output();
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"logoMedia": "clip.mp4"})));
  let video = spec(BackgroundKind::Video, "clip.mp4");
  assert_eq!(
    ctl.output.output_state.empty_background,
    Some(video.clone())
  );
  assert_eq!(
    ctl.output.output_state.logo_media,
    Some(Some(video.clone()))
  );

  ctl.output.reset_output();
  assert!(ctl.apply_settings_update(
    &be,
    &json!({}),
    &json!({"emptyBackground": {"mode": "black"}})
  ));
  assert_eq!(ctl.output.output_state.empty_background, None);
  assert_eq!(
    ctl.output.output_state.logo_media,
    Some(Some(video.clone()))
  );

  ctl.output.reset_output();
  assert!(ctl.apply_settings_update(
    &be,
    &json!({}),
    &json!({"emptyBackground": {"mode": "media", "media": {"kind": "image", "src": "bg.jpg", "fit": "cover"}}})
  ));
  assert_eq!(
    ctl.output.output_state.empty_background,
    Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: "bg.jpg".to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: None,
      loop_playback: None,
    })
  );
  assert_eq!(ctl.output.output_state.logo_media, Some(Some(video)));
}

#[test]
fn control_settings_apply_idle_output() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = new_ctl();
  ctl.output.reset_output();
  assert_eq!(
    ctl.output.output_state.idle_output,
    Some(Some(InitialOutputMode::Black))
  );
  ctl.output.set_idle_output(&be, None);
  let rev = ctl.output.output_state.rev;

  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"initialOutput": "logo"})));
  assert_eq!(ctl.output.output_state.idle_output, Some(None));
  assert_eq!(ctl.output.output_state.rev, rev);

  ctl
    .output
    .set_idle_output(&be, Some(InitialOutputMode::Black));
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"initialOutput": "logo"})));
  assert_eq!(
    ctl.output.output_state.idle_output,
    Some(Some(InitialOutputMode::Logo))
  );
}

#[test]
fn control_settings_apply_song_empty_slide() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = new_ctl();

  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"defaultSongEmptySlide": "both"})));
  let deck = ctl.active_deck.as_ref().unwrap();
  assert_eq!(deck.id, "demo-amazing-grace");
  assert_eq!(deck.sections.len(), 4);

  ctl.active_song = Some(grace());
  ctl.active_song_slug = Some("grace".to_string());
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"defaultSongEmptySlide": "both"})));
  let deck = ctl.active_deck.as_ref().unwrap();
  assert_eq!(deck.id, "grace");
  assert_eq!(deck.kind, DeckItemKind::Song);
  let ids: Vec<&str> = deck.sections.iter().map(|s| s.id.as_str()).collect();
  assert_eq!(
    ids,
    vec!["sec-blank-start-grace", "v1", "sec-blank-end-grace"]
  );
  let labels: Vec<&str> = deck.sections.iter().map(|s| s.label.as_str()).collect();
  assert_eq!(labels, vec!["Blank", "Verse 1", "Blank"]);
  let lines: Vec<Vec<Vec<String>>> = deck
    .sections
    .iter()
    .map(|s| s.slides.iter().map(|sl| sl.lines.clone()).collect())
    .collect();
  assert_eq!(
    lines,
    vec![
      vec![Vec::<String>::new()],
      vec![
        vec!["Amazing grace".to_string()],
        vec!["How sweet".to_string()]
      ],
      vec![Vec::<String>::new()]
    ]
  );

  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"defaultSongEmptySlide": "start"})));
  let deck = ctl.active_deck.as_ref().unwrap();
  let ids: Vec<&str> = deck.sections.iter().map(|s| s.id.as_str()).collect();
  assert_eq!(ids, vec!["sec-blank-start-grace", "v1"]);
}

#[test]
fn control_settings_apply_media_folder() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  be.ok(
    "listMedia",
    json!({"items": [], "collections": ["Backgrounds"], "mediaFolder": "D:/media"}),
  );
  let mut ctl = new_ctl();

  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"mediaFolder": "D:/media"})));

  assert_eq!(ctl.media_folder, "D:/media");
  assert_eq!(ctl.media_collections, vec!["Backgrounds"]);
  assert_eq!(names(&be), vec!["saveLibrarySettings", "listMedia"]);
}

#[test]
fn control_settings_apply_cross_item() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = new_ctl();
  ctl.active_playlist = Some(playlist());
  ctl.active_service_item_id = Some("item-1".to_string());

  ctl.active_slide_index = None;
  let rev = ctl.output.output_state.rev;
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"crossItemNext": "nextItem"})));
  assert_eq!(ctl.output.output_state.rev, rev);

  ctl.active_slide_index = Some(5);
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"crossItemNext": "nextItem"})));
  let out = &ctl.output.output_state;
  let preview = out.next_preview.as_ref().unwrap();
  assert_eq!(preview.id, "next-item-item-2");
  assert_eq!(preview.title.as_deref(), Some("How Great Thou Art"));
  assert_eq!(preview.section_label.as_deref(), Some("Next Item"));
  assert_eq!(preview.section_type.as_deref(), Some("other"));
  assert_eq!(preview.lines, vec!["How Great Thou Art", "Key of A"]);
  assert_eq!(preview.is_next_item_preview, Some(true));
  assert_eq!(out.next_item_title.as_deref(), Some("How Great Thou Art"));

  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"crossItemNext": "blank"})));
  assert!(ctl.output.output_state.next_preview.is_none());
  assert!(ctl.output.output_state.next_item_title.is_none());

  ctl.active_slide_index = Some(1);
  assert!(ctl.apply_settings_update(&be, &json!({}), &json!({"crossItemNext": "nextItem"})));
  let out = &ctl.output.output_state;
  assert_eq!(
    out.next_preview.as_ref().unwrap().section_label.as_deref(),
    Some("Chorus")
  );
  assert_eq!(out.next_item_title.as_deref(), Some("How Great Thou Art"));
}

#[test]
fn control_settings_apply_library_fail() {
  let be = FakeBackend::new();
  be.fail("saveLibrarySettings", "IO_ERROR", "ro fs");
  let mut ctl = new_ctl();

  let ok = ctl.apply_settings_update(
    &be,
    &json!({}),
    &json!({"crossItemNext": "blank", "mediaFolder": "Z"}),
  );

  assert!(!ok);
  assert_eq!(ctl.status_message, "S0");
  assert_eq!(ctl.toasts.toasts[0].title, "ro fs");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(names(&be), vec!["saveLibrarySettings", "logError"]);
}

#[test]
fn control_settings_apply_both() {
  let be = FakeBackend::new();
  be.ok("saveMachineSettings", json!({"safeAreaPct": 2}));
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = new_ctl();

  let ok = ctl.apply_settings_update(
    &be,
    &json!({"safeAreaPct": 2}),
    &json!({"backgroundPriority": "media"}),
  );

  assert!(ok);
  assert_eq!(
    names(&be),
    vec![
      "saveMachineSettings",
      "broadcastOutput",
      "saveLibrarySettings",
      "broadcastOutput"
    ]
  );
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(2.0));
  assert_eq!(
    ctl.output.output_state.background_priority,
    BackgroundPriority::Media
  );
}
