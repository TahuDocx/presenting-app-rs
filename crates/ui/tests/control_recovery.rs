#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::DeckItemKind;
use presenting_core::recovery::{RecoveryDeckKind, RecoverySessionSnapshot};
use presenting_core::service::ServicePlaylist;
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundPriority, BackgroundSource, BackgroundSpec,
  LayerClearedFlags, ShowState, SlideContent,
};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

/// React `GRACE` fixture of `control_songs_select.rs`.
fn grace_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "tags": ["Hymn"],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nAmazing grace",
    "sections": [
      {
        "id": "v1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [
          { "id": "s1", "lines": ["Amazing grace"] },
          { "id": "s2", "lines": ["How sweet"] }
        ]
      }
    ],
    "lastPresentedAt": null
  })
}

/// React `pres(slug, title)` fixture of `control_presentations_core.rs`.
fn pres(slug: &str, title: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": [],
    "sections": [{
      "id": "sec-1",
      "label": "Main",
      "type": "other",
      "slides": [
        { "id": "p1", "lines": ["Hello"] },
        { "id": "p2", "lines": ["World"] }
      ]
    }],
    "createdAt": "2026-12-20T00:00:00.000Z",
    "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

fn playlist() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "pl1",
    "name": "Sunday",
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": []
  }))
  .unwrap()
}

fn fresh() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl
}

/// Snapshot of the live output with the given deck fields.
fn snapshot(
  ctl: &ControlState,
  kind: Option<RecoveryDeckKind>,
  slug: Option<&str>,
) -> RecoverySessionSnapshot {
  RecoverySessionSnapshot {
    schema_version: 1,
    saved_at: "2026-12-20T10:00:00.000Z".to_string(),
    active_playlist_id: Some("pl1".to_string()),
    active_service_item_id: Some("item-2".to_string()),
    active_deck_kind: kind,
    active_deck_slug: slug.map(str::to_string),
    active_slide_index: Some(1),
    output_state: ctl.output.output_state.clone(),
  }
}

fn bg(src: &str) -> BackgroundSpec {
  BackgroundSpec {
    kind: BackgroundKind::Image,
    src: src.to_string(),
    fit: Some(BackgroundFit::Cover),
    muted: None,
    loop_playback: None,
  }
}

#[test]
fn control_recovery_save_guards() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.has_checked_recovery = false;
  ctl.save_recovery_snapshot_now(&be);
  assert!(be.call_names().is_empty());

  ctl.has_checked_recovery = true;
  ctl.recovery_snapshot = Some(snapshot(&ctl, Some(RecoveryDeckKind::Song), Some("grace")));
  ctl.save_recovery_snapshot_now(&be);
  assert!(be.call_names().is_empty());
}

#[test]
fn control_recovery_save() {
  let be = FakeBackend::new();
  be.ok("saveRecoverySession", Value::Null);
  let mut ctl = fresh();
  ctl.has_checked_recovery = true;
  ctl.now_ms = 1_000_000;
  ctl.active_song_slug = Some("grace".to_string());
  ctl.active_presentation_slug = Some("pres".to_string());
  ctl.active_playlist = Some(playlist());
  ctl.active_service_item_id = Some("item-2".to_string());
  ctl.active_slide_index = Some(1);

  ctl.save_recovery_snapshot_now(&be);

  assert_eq!(be.call_names(), vec!["saveRecoverySession"]);
  let arg = &be.calls_to("saveRecoverySession")[0][0];
  assert_eq!(arg["schemaVersion"], json!(1));
  assert_eq!(arg["savedAt"], json!("1970-01-01T00:16:40.000Z"));
  assert_eq!(arg["activePlaylistId"], json!("pl1"));
  assert_eq!(arg["activeServiceItemId"], json!("item-2"));
  assert_eq!(arg["activeDeckKind"], json!("song"));
  assert_eq!(arg["activeDeckSlug"], json!("grace"));
  assert_eq!(arg["activeSlideIndex"], json!(1));
  assert_eq!(
    arg["outputState"],
    serde_json::to_value(&ctl.output.output_state).unwrap()
  );

  // Presentation deck.
  let be = FakeBackend::new();
  be.ok("saveRecoverySession", Value::Null);
  ctl.active_deck.as_mut().unwrap().kind = DeckItemKind::Presentation;
  ctl.save_recovery_snapshot_now(&be);
  let arg = &be.calls_to("saveRecoverySession")[0][0];
  assert_eq!(arg["activeDeckKind"], json!("presentation"));
  assert_eq!(arg["activeDeckSlug"], json!("pres"));

  // Bible deck.
  let be = FakeBackend::new();
  be.ok("saveRecoverySession", Value::Null);
  ctl.active_deck.as_mut().unwrap().kind = DeckItemKind::Bible;
  ctl.save_recovery_snapshot_now(&be);
  let arg = &be.calls_to("saveRecoverySession")[0][0];
  assert_eq!(arg["activeDeckKind"], json!("bible"));
  assert_eq!(arg["activeDeckSlug"], Value::Null);

  // Everything empty.
  let be = FakeBackend::new();
  be.ok("saveRecoverySession", Value::Null);
  ctl.active_deck = None;
  ctl.active_playlist = None;
  ctl.active_service_item_id = None;
  ctl.active_slide_index = None;
  ctl.save_recovery_snapshot_now(&be);
  let arg = &be.calls_to("saveRecoverySession")[0][0];
  assert_eq!(arg["activeDeckKind"], Value::Null);
  assert_eq!(arg["activeDeckSlug"], Value::Null);
  assert_eq!(arg["activePlaylistId"], Value::Null);
  assert_eq!(arg["activeServiceItemId"], Value::Null);
  assert_eq!(arg["activeSlideIndex"], Value::Null);

  // A failed save is ignored.
  let be = FakeBackend::new();
  be.fail("saveRecoverySession", "IO_ERROR", "x");
  ctl.save_recovery_snapshot_now(&be);
  assert!(ctl.toasts.toasts.is_empty());
  assert_eq!(be.call_names(), vec!["saveRecoverySession"]);
}

#[test]
fn control_recovery_dismiss() {
  let be = FakeBackend::new();
  be.ok("clearRecoverySession", Value::Null);
  let mut ctl = fresh();
  ctl.recovery_snapshot = Some(snapshot(&ctl, Some(RecoveryDeckKind::Song), Some("grace")));

  ctl.dismiss_recovery_session(&be);

  assert!(ctl.recovery_snapshot.is_none());
  assert_eq!(ctl.status_message, "Crash recovery dismissed");
  assert_eq!(be.call_names(), vec!["clearRecoverySession"]);
}

#[test]
fn control_recovery_resume_none() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.recovery_snapshot = None;

  ctl.resume_recovered_session(&be);

  assert!(be.call_names().is_empty());
  assert_eq!(ctl.status_message, "S0");
}

#[test]
fn control_recovery_resume_song() {
  let be = FakeBackend::new();
  be.ok("readSong", grace_json());
  be.ok("clearRecoverySession", Value::Null);
  let mut ctl = fresh();
  let rev_before = ctl.output.output_state.rev;
  let safe_area_before = ctl.output.output_state.safe_area_pct;
  let priority_before = ctl.output.output_state.background_priority;

  let mut snap = snapshot(&ctl, Some(RecoveryDeckKind::Song), Some("grace"));
  {
    let out = &mut snap.output_state;
    out.show_state = ShowState::Clear;
    out.clear_held = Some(true);
    out.idle_output = Some(None);
    out.background = Some(bg("bg.jpg"));
    out.background_source = Some(BackgroundSource::Media);
    out.content = SlideContent {
      id: "c1".to_string(),
      title: Some("T".to_string()),
      lines: vec!["Recovered line".to_string()],
      ..SlideContent::default()
    };
    out.next_preview = Some(SlideContent {
      id: "n1".to_string(),
      lines: vec!["Next line".to_string()],
      ..SlideContent::default()
    });
    out.next_item_title = Some("Next Song".to_string());
    out.cleared = LayerClearedFlags {
      bg: true,
      content: false,
      message: true,
      overlay: false,
      audio: false,
    };
    out.template.id = "snap-tpl".to_string();
    out.empty_background = Some(bg("SHOULD-NOT-APPLY.jpg"));
    out.safe_area_pct = Some(9.0);
    out.background_priority = BackgroundPriority::Media;
  }
  ctl.recovery_snapshot = Some(snap.clone());

  ctl.resume_recovered_session(&be);

  assert!(ctl.recovery_snapshot.is_none());
  assert_eq!(ctl.active_song_slug.as_deref(), Some("grace"));
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-2"));
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Recovered previous live session");
  assert_eq!(
    be.call_names(),
    vec!["readSong", "broadcastOutput", "clearRecoverySession"]
  );
  let out = &ctl.output.output_state;
  assert_eq!(out.rev, rev_before + 1);
  assert_eq!(out.show_state, snap.output_state.show_state);
  assert_eq!(out.clear_held, snap.output_state.clear_held);
  assert_eq!(out.idle_output, snap.output_state.idle_output);
  assert_eq!(out.background, snap.output_state.background);
  assert_eq!(out.background_source, snap.output_state.background_source);
  assert_eq!(out.content, snap.output_state.content);
  assert_eq!(out.next_preview, snap.output_state.next_preview);
  assert_eq!(out.next_item_title, snap.output_state.next_item_title);
  assert_eq!(out.template, snap.output_state.template);
  assert_eq!(out.cleared, snap.output_state.cleared);
  assert_eq!(out.empty_background, None);
  assert_eq!(out.safe_area_pct, safe_area_before);
  assert_eq!(out.background_priority, priority_before);
}

#[test]
fn control_recovery_resume_kinds() {
  // Presentation kind.
  let be = FakeBackend::new();
  be.ok("readPresentation", pres("pres", "Pres"));
  be.ok("clearRecoverySession", Value::Null);
  let mut ctl = fresh();
  ctl.recovery_snapshot = Some(snapshot(
    &ctl,
    Some(RecoveryDeckKind::Presentation),
    Some("pres"),
  ));
  ctl.resume_recovered_session(&be);
  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("pres"));
  assert_eq!(
    be.call_names(),
    vec![
      "readPresentation",
      "broadcastOutput",
      "clearRecoverySession"
    ]
  );

  // Bible kind selects nothing.
  let be = FakeBackend::new();
  be.ok("clearRecoverySession", Value::Null);
  let mut ctl = fresh();
  ctl.recovery_snapshot = Some(snapshot(
    &ctl,
    Some(RecoveryDeckKind::Bible),
    Some("john-3"),
  ));
  ctl.resume_recovered_session(&be);
  assert_eq!(
    be.call_names(),
    vec!["broadcastOutput", "clearRecoverySession"]
  );
  assert!(ctl.recovery_snapshot.is_none());
  assert_eq!(ctl.active_slide_index, Some(1));

  // No kind, slug, slide or item.
  let be = FakeBackend::new();
  be.ok("clearRecoverySession", Value::Null);
  let mut ctl = fresh();
  ctl.active_slide_index = Some(4);
  let mut snap = snapshot(&ctl, None, None);
  snap.active_slide_index = None;
  snap.active_service_item_id = None;
  ctl.recovery_snapshot = Some(snap);
  ctl.resume_recovered_session(&be);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert_eq!(ctl.active_service_item_id, None);
  assert_eq!(
    be.call_names(),
    vec!["broadcastOutput", "clearRecoverySession"]
  );
}
