//! core::remote_model -- Phone remote service snapshot, insert slot, and local countdown math.
//! Layer: core  Rank: 3 (imports core::service, core::service_plan, core::types)
//! Invariant: phone adds land after the live item, else at the end; countdown time is computed locally.

use serde::{Deserialize, Serialize};

use crate::content::DeckItemKind;
use crate::service::{ServiceItem, ServiceItemKind, ServicePlaylist};
use crate::service_plan::reorder_list;
use crate::types::{OutputLayer, ShowState, TimerKind, TimerState, TimerStatus};

/// One service plan row as the phone remote sees it (`RemoteServiceItem` in TS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteServiceItem {
  /// Row id.
  pub id: String,
  /// Row kind.
  pub kind: ServiceItemKind,
  /// Row title.
  pub title: String,
  /// Secondary line; omitted when empty.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub subtitle: Option<String>,
}

/// Service plan snapshot Control publishes to phone remotes (`RemoteServiceSnapshot` in TS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteServiceSnapshot {
  /// Playlist name, `null` when no playlist is open.
  pub playlist_name: Option<String>,
  /// Rows in order.
  pub items: Vec<RemoteServiceItem>,
  /// Live row id, `null` when none (or unknown).
  pub active_item_id: Option<String>,
  /// Index the next phone add lands at (after the live item, else the end).
  pub insert_index: usize,
}

/// Tab of the phone remote app (`RemoteTab` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemoteTab {
  /// Slide control.
  Control,
  /// Lyrics / verses / slides of the live deck.
  Lyrics,
  /// Service plan.
  Service,
  /// Song search.
  Song,
  /// Bible lookup.
  Bible,
}

/// Index a phone add lands at: right after the live item, else the end.
/// `None`, an empty id, or an unknown id gives `items.len()`.
#[must_use]
pub fn resolve_remote_insert_index(items: &[ServiceItem], active_item_id: Option<&str>) -> usize {
  let active_index = active_item_id
    .filter(|id| !id.is_empty())
    .and_then(|id| items.iter().position(|item| item.id == id));
  match active_index {
    Some(index) => index + 1,
    None => items.len(),
  }
}

/// Build the snapshot sent to phone remotes: display fields only (no notes, verses, or media paths).
/// An unknown or empty `active_item_id` becomes `None`; an empty subtitle is dropped.
#[must_use]
pub fn build_remote_service_snapshot(
  playlist: Option<&ServicePlaylist>,
  active_item_id: Option<&str>,
) -> RemoteServiceSnapshot {
  let raw: &[ServiceItem] = playlist.map_or(&[], |p| p.items.as_slice());
  let known_active = active_item_id
    .filter(|id| !id.is_empty())
    .filter(|id| raw.iter().any(|item| item.id == *id));
  let items = raw
    .iter()
    .map(|item| RemoteServiceItem {
      id: item.id.clone(),
      kind: item.kind,
      title: item.title.clone(),
      subtitle: item.subtitle.clone().filter(|s| !s.is_empty()),
    })
    .collect();
  RemoteServiceSnapshot {
    playlist_name: playlist.map(|p| p.name.clone()),
    items,
    active_item_id: known_active.map(str::to_string),
    insert_index: resolve_remote_insert_index(raw, known_active),
  }
}

/// `AFTER NN` (1-based live row, two digits) or `AT END`.
/// `AT END` for no snapshot, `insert_index` 0, or `insert_index` at or past the item count.
#[must_use]
pub fn format_insert_slot_label(snapshot: Option<&RemoteServiceSnapshot>) -> String {
  match snapshot {
    Some(s) if s.insert_index > 0 && s.insert_index < s.items.len() => {
      format!("AFTER {:02}", s.insert_index)
    }
    _ => "AT END".to_string(),
  }
}

/// Only the duration countdown timers (`TimerKind::Countdown`) the phone can start, pause, and reset.
#[must_use]
pub fn list_remote_countdowns(timers: &[TimerState]) -> Vec<TimerState> {
  timers
    .iter()
    .filter(|timer| timer.kind == TimerKind::Countdown)
    .cloned()
    .collect()
}

/// Remaining milliseconds of a duration countdown at `now_epoch_ms`; held at 0 unless `allow_overrun`.
/// Base is `paused_remaining_ms`, else `duration_ms`, else 0. A running timer with a start time subtracts
/// `now_epoch_ms - started_at_epoch_ms`. A `Done` timer is 0. A negative result is 0 unless `allow_overrun == Some(true)`.
#[must_use]
pub fn compute_countdown_remaining_ms(timer: &TimerState, now_epoch_ms: i64) -> f64 {
  let base_ms = timer
    .paused_remaining_ms
    .or(timer.duration_ms)
    .unwrap_or(0.0);
  let raw_ms = match (timer.status, timer.started_at_epoch_ms) {
    (TimerStatus::Running, Some(started)) => base_ms - (now_epoch_ms - started) as f64,
    _ => base_ms,
  };
  if timer.status == TimerStatus::Done {
    return 0.0;
  }
  if raw_ms < 0.0 && timer.allow_overrun != Some(true) {
    0.0
  } else {
    raw_ms
  }
}

/// `MM:SS` (`H:MM:SS` from one hour), with a `-` prefix when `ms` is negative.
#[must_use]
pub fn format_countdown_text(ms: f64) -> String {
  let total_seconds = (ms.abs() / 1000.0).floor() as u64;
  let hours = total_seconds / 3600;
  let minutes = (total_seconds % 3600) / 60;
  let seconds = total_seconds % 60;
  let sign = if ms < 0.0 { "-" } else { "" };
  if hours > 0 {
    format!("{sign}{hours}:{minutes:02}:{seconds:02}")
  } else {
    format!("{sign}{minutes:02}:{seconds:02}")
  }
}

/// Copy of `items` with the entry at `from_index` moved to `to_index`; out-of-range moves return an unchanged copy.
/// Calls `crate::service_plan::reorder_list`.
#[must_use]
pub fn reorder_remote_list<T: Clone>(items: &[T], from_index: isize, to_index: isize) -> Vec<T> {
  reorder_list(items, from_index, to_index)
}

/// One LAN interface the remote server can bind (`RemoteInterfaceInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInterfaceInfo {
  /// Interface name.
  pub name: String,
  /// IPv4 address.
  pub address: String,
  /// Remote URL on this interface.
  pub url: String,
}

/// One connected phone (`RemoteConnectedClient`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteConnectedClient {
  /// Session id.
  pub id: String,
  /// Client IP.
  pub ip: String,
  /// Display label.
  pub label: String,
  /// ISO-8601 connect time.
  pub connected_at: String,
}

/// Remote server state shown in the popover (`RemoteServerStatus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteServerStatus {
  /// Remote enabled in settings.
  pub enabled: bool,
  /// Server listening.
  pub running: bool,
  /// TCP port.
  pub port: u16,
  /// Current PIN.
  pub pin: String,
  /// PIN digit count.
  pub pin_length: u32,
  /// Chosen interface address.
  pub selected_address: Option<String>,
  /// Remote URL.
  pub url: Option<String>,
  /// QR code SVG markup.
  pub qr_svg: Option<String>,
  /// Bindable interfaces.
  pub interfaces: Vec<RemoteInterfaceInfo>,
  /// Connected phones.
  pub connected_clients: Vec<RemoteConnectedClient>,
  /// Failed PIN attempts before lockout.
  pub max_failed_attempts: u32,
  /// Lockout length in seconds.
  pub lockout_seconds: u32,
  /// Last server error; React `error?: string | null` (absent and null both read `None`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error: Option<String>,
}

/// Command sent by a phone remote (`RemoteCommand`, tagged by `type`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
  tag = "type",
  rename_all = "camelCase",
  rename_all_fields = "camelCase"
)]
pub enum RemoteCommand {
  /// Next slide.
  NextSlide,
  /// Previous slide.
  PrevSlide,
  /// Next group.
  NextGroup,
  /// Jump to section by index.
  JumpToSection {
    /// Section index.
    index: i64,
  },
  /// Present slide by flat index.
  PresentSlide {
    /// Flat slide index.
    index: i64,
  },
  /// Set the show state.
  SetShowState {
    /// New show state.
    show_state: ShowState,
  },
  /// Clear one layer.
  ClearLayer {
    /// Layer to clear.
    layer: OutputLayer,
  },
  /// Clear all layers.
  ClearAll,
  /// Trigger a service item.
  TriggerServiceItem {
    /// Service item id.
    item_id: String,
  },
  /// Add a song to the service.
  AddSong {
    /// Song slug.
    slug: String,
  },
  /// Add a Bible passage to the service.
  AddPassage {
    /// Translation id.
    translation_id: String,
    /// Reference text.
    reference: String,
  },
  /// Start or pause a timer.
  TimerStartPause {
    /// Timer id.
    timer_id: String,
  },
  /// Reset a timer.
  TimerReset {
    /// Timer id.
    timer_id: String,
  },
  /// Show the last message again, or hide it (M14; React has no such command).
  MessageToggle,
  /// Set or clear a song arrangement.
  SetSongArrangement {
    /// Song slug.
    slug: String,
    /// Section labels in order, or `None` to clear.
    arrangement: Option<Vec<String>>,
  },
}

/// One slide row in the phone slide list (`RemoteDeckSlide`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDeckSlide {
  /// Playback-order index (the value `presentSlide` fires).
  pub flat_index: usize,
  /// Slide text lines.
  pub lines: Vec<String>,
}

/// One section card in playback order (`RemoteDeckGroup`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDeckGroup {
  /// Group index in playback order.
  pub group_index: usize,
  /// Section id.
  pub section_id: String,
  /// Section label.
  pub section_label: String,
  /// Section type id.
  pub section_type: String,
  /// Section colour as CSS.
  pub color_css: String,
  /// Slides in this group.
  pub slides: Vec<RemoteDeckSlide>,
}

/// Active deck published to phone remotes (`RemoteDeckSnapshot`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDeckSnapshot {
  /// Deck id.
  pub deck_id: String,
  /// Deck title.
  pub title: String,
  /// Deck kind.
  pub kind: DeckItemKind,
  /// Live flat slide index.
  pub active_slide_index: Option<usize>,
  /// Section groups in playback order.
  pub groups: Vec<RemoteDeckGroup>,
}

/// Tab label for the active deck: `Lyrics` (song), `Verses` (bible), else `Slides`.
#[must_use]
pub fn format_remote_deck_label(kind: Option<DeckItemKind>) -> &'static str {
  match kind {
    Some(DeckItemKind::Song) => "Lyrics",
    Some(DeckItemKind::Bible) => "Verses",
    _ => "Slides",
  }
}

/// Slide row text: lines joined by ` · `; empty reads `Slide NN` (presentation) or `(Empty slide)`.
#[must_use]
pub fn format_remote_slide_summary(
  kind: DeckItemKind,
  flat_index: usize,
  lines: &[String],
) -> String {
  if !lines.is_empty() {
    return lines.join(" \u{b7} ");
  }
  if kind == DeckItemKind::Presentation {
    format!("Slide {:02}", flat_index + 1)
  } else {
    "(Empty slide)".to_string()
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  fn playlist(items: serde_json::Value) -> ServicePlaylist {
    serde_json::from_value(json!({
      "schemaVersion": 1,
      "id": "pl-1",
      "name": "Sunday Service",
      "createdAt": "2026-12-14T00:00:00.000Z",
      "updatedAt": "2026-12-14T00:00:00.000Z",
      "items": items
    }))
    .unwrap()
  }

  fn react_items() -> serde_json::Value {
    json!([
      {"id": "a", "kind": "song", "title": "Way Maker", "subtitle": "Key E · 6 slides", "songSlug": "way-maker"},
      {"id": "b", "kind": "verse", "title": "John 3:16", "subtitle": "KJV · 1 verse"},
      {"id": "c", "kind": "note", "title": "Offering", "note": "Pass the plates"}
    ])
  }

  fn snapshot(insert_index: usize, count: usize) -> RemoteServiceSnapshot {
    RemoteServiceSnapshot {
      playlist_name: Some("Sunday".to_string()),
      items: (0..count)
        .map(|idx| RemoteServiceItem {
          id: format!("i{idx}"),
          kind: ServiceItemKind::Note,
          title: format!("Item {}", idx + 1),
          subtitle: None,
        })
        .collect(),
      active_item_id: None,
      insert_index,
    }
  }

  #[test]
  fn snapshot_insert_index_after_live_item_or_end() {
    let pl = playlist(react_items());
    let items = &pl.items;
    assert_eq!(resolve_remote_insert_index(items, Some("a")), 1);
    assert_eq!(resolve_remote_insert_index(items, Some("c")), 3);
    assert_eq!(resolve_remote_insert_index(items, None), 3);
    assert_eq!(resolve_remote_insert_index(items, Some("missing")), 3);
    assert_eq!(resolve_remote_insert_index(items, Some("")), 3);
    assert_eq!(resolve_remote_insert_index(&[], None), 0);
  }

  #[test]
  fn snapshot_has_only_display_fields() {
    let pl = playlist(react_items());
    let value = serde_json::to_value(build_remote_service_snapshot(Some(&pl), Some("b"))).unwrap();
    assert_eq!(
      value,
      json!({
        "playlistName": "Sunday Service",
        "items": [
          {"id": "a", "kind": "song", "title": "Way Maker", "subtitle": "Key E · 6 slides"},
          {"id": "b", "kind": "verse", "title": "John 3:16", "subtitle": "KJV · 1 verse"},
          {"id": "c", "kind": "note", "title": "Offering"}
        ],
        "activeItemId": "b",
        "insertIndex": 2
      })
    );

    let empty = serde_json::to_value(build_remote_service_snapshot(None, Some("b"))).unwrap();
    assert_eq!(
      empty,
      json!({"playlistName": null, "items": [], "activeItemId": null, "insertIndex": 0})
    );
  }

  #[test]
  fn snapshot_drops_unknown_active_and_empty_subtitle() {
    let pl = playlist(json!([
      {"id": "a", "kind": "song", "title": "A", "subtitle": ""},
      {"id": "b", "kind": "note", "title": "B", "note": "secret"}
    ]));
    let expected_items = json!([
      {"id": "a", "kind": "song", "title": "A"},
      {"id": "b", "kind": "note", "title": "B"}
    ]);
    let cases: [(Option<&str>, serde_json::Value, usize); 4] = [
      (Some("a"), json!("a"), 1),
      (Some("zz"), json!(null), 2),
      (None, json!(null), 2),
      (Some(""), json!(null), 2),
    ];
    for (active, active_json, insert) in cases {
      let value = serde_json::to_value(build_remote_service_snapshot(Some(&pl), active)).unwrap();
      assert_eq!(value["items"], expected_items);
      assert_eq!(value["activeItemId"], active_json);
      assert_eq!(value["insertIndex"], json!(insert));
    }

    let no_rows = playlist(json!([]));
    let value =
      serde_json::to_value(build_remote_service_snapshot(Some(&no_rows), Some("a"))).unwrap();
    assert_eq!(
      value,
      json!({"playlistName": "Sunday Service", "items": [], "activeItemId": null, "insertIndex": 0})
    );
  }

  #[test]
  fn snapshot_slot_label_after_live_item_or_at_end() {
    assert_eq!(format_insert_slot_label(Some(&snapshot(2, 4))), "AFTER 02");
    assert_eq!(format_insert_slot_label(Some(&snapshot(4, 4))), "AT END");
    assert_eq!(format_insert_slot_label(Some(&snapshot(0, 0))), "AT END");
    assert_eq!(format_insert_slot_label(None), "AT END");
    assert_eq!(format_insert_slot_label(Some(&snapshot(1, 3))), "AFTER 01");
    assert_eq!(format_insert_slot_label(Some(&snapshot(9, 12))), "AFTER 09");
    assert_eq!(
      format_insert_slot_label(Some(&snapshot(10, 12))),
      "AFTER 10"
    );
  }

  #[test]
  fn snapshot_tab_strings() {
    assert_eq!(
      serde_json::to_value(RemoteTab::Control).unwrap(),
      json!("control")
    );
    assert_eq!(
      serde_json::to_value(RemoteTab::Service).unwrap(),
      json!("service")
    );
    assert_eq!(
      serde_json::to_value(RemoteTab::Song).unwrap(),
      json!("song")
    );
    assert_eq!(
      serde_json::to_value(RemoteTab::Bible).unwrap(),
      json!("bible")
    );
    assert_eq!(
      serde_json::to_value(RemoteTab::Lyrics).unwrap(),
      json!("lyrics")
    );
    assert_eq!(
      serde_json::from_value::<RemoteTab>(json!("lyrics")).unwrap(),
      RemoteTab::Lyrics
    );
  }

  fn base_timer() -> TimerState {
    serde_json::from_value(json!({
      "id": "timer-countdown",
      "kind": "countdown",
      "status": "idle",
      "durationMs": 300_000,
      "showOnOutput": false,
      "showOnStage": true
    }))
    .unwrap()
  }

  #[test]
  fn phone_lists_only_duration_countdowns() {
    let timers = vec![
      base_timer(),
      TimerState {
        id: "timer-clock".to_string(),
        kind: TimerKind::Clock,
        ..base_timer()
      },
      TimerState {
        id: "timer-elapsed".to_string(),
        kind: TimerKind::Elapsed,
        ..base_timer()
      },
    ];
    let ids: Vec<String> = list_remote_countdowns(&timers)
      .into_iter()
      .map(|timer| timer.id)
      .collect();
    assert_eq!(ids, vec!["timer-countdown".to_string()]);
  }

  #[test]
  fn phone_countdown_remaining_for_idle_running_and_paused() {
    assert_eq!(
      compute_countdown_remaining_ms(&base_timer(), 1_000),
      300_000.0
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: Some(10_000),
          ..base_timer()
        },
        70_000,
      ),
      240_000.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: Some(10_000),
          paused_remaining_ms: Some(60_000.0),
          ..base_timer()
        },
        40_000,
      ),
      30_000.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Paused,
          paused_remaining_ms: Some(12_345.0),
          ..base_timer()
        },
        0,
      ),
      12_345.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: Some(0),
          ..base_timer()
        },
        400_000,
      ),
      0.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: Some(0),
          allow_overrun: Some(true),
          ..base_timer()
        },
        400_000,
      ),
      -100_000.0,
    );
  }

  #[test]
  fn phone_countdown_remaining_edge_cases() {
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Done,
          started_at_epoch_ms: Some(0),
          ..base_timer()
        },
        10,
      ),
      0.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          duration_ms: None,
          ..base_timer()
        },
        10,
      ),
      0.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: None,
          ..base_timer()
        },
        99_999,
      ),
      300_000.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Paused,
          paused_remaining_ms: Some(-5.0),
          ..base_timer()
        },
        0,
      ),
      0.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Paused,
          paused_remaining_ms: Some(-5.0),
          allow_overrun: Some(true),
          ..base_timer()
        },
        0,
      ),
      -5.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: Some(0),
          paused_remaining_ms: Some(0.0),
          ..base_timer()
        },
        10,
      ),
      0.0,
    );
    assert_eq!(
      compute_countdown_remaining_ms(
        &TimerState {
          status: TimerStatus::Running,
          started_at_epoch_ms: Some(0),
          ..base_timer()
        },
        300_000,
      ),
      0.0,
    );
  }

  #[test]
  fn phone_formats_countdown_text() {
    assert_eq!(format_countdown_text(300_000.0), "05:00");
    assert_eq!(format_countdown_text(59_400.0), "00:59");
    assert_eq!(format_countdown_text(-61_000.0), "-01:01");
    assert_eq!(format_countdown_text(3_725_000.0), "1:02:05");
    assert_eq!(format_countdown_text(-500.0), "-00:00");
    assert_eq!(format_countdown_text(0.0), "00:00");
    assert_eq!(format_countdown_text(3_600_000.0), "1:00:00");
    assert_eq!(format_countdown_text(59_999.0), "00:59");
    assert_eq!(format_countdown_text(-3_725_000.0), "-1:02:05");
    assert_eq!(format_countdown_text(36_000_000.0), "10:00:00");
    assert_eq!(format_countdown_text(999.0), "00:00");
    assert_eq!(format_countdown_text(60_000.0), "01:00");
    assert_eq!(format_countdown_text(3_599_999.0), "59:59");
    assert_eq!(format_countdown_text(-1_000.0), "-00:01");
    assert_eq!(format_countdown_text(-999.0), "-00:00");
  }

  #[test]
  fn phone_reorders_list_immutably_and_ignores_out_of_bounds() {
    let source = vec!["Verse 1", "Chorus", "Bridge"];
    assert_eq!(
      reorder_remote_list(&source, 0, 2),
      vec!["Chorus", "Bridge", "Verse 1"]
    );
    assert_eq!(
      reorder_remote_list(&source, 2, 0),
      vec!["Bridge", "Verse 1", "Chorus"]
    );
    assert_eq!(
      reorder_remote_list(&source, 1, 1),
      vec!["Verse 1", "Chorus", "Bridge"]
    );
    assert_eq!(
      reorder_remote_list(&source, -1, 1),
      vec!["Verse 1", "Chorus", "Bridge"]
    );
    assert_eq!(
      reorder_remote_list(&source, 0, 5),
      vec!["Verse 1", "Chorus", "Bridge"]
    );
    assert_eq!(source, vec!["Verse 1", "Chorus", "Bridge"]);
  }

  #[test]
  fn remote_status_cmd_status() {
    let input = json!({
      "enabled": true,
      "running": true,
      "port": 4317,
      "pin": "123456",
      "pinLength": 6,
      "selectedAddress": "192.168.1.5",
      "url": "http://192.168.1.5:4317",
      "qrSvg": null,
      "interfaces": [
        {"name": "Wi-Fi", "address": "192.168.1.5", "url": "http://192.168.1.5:4317"}
      ],
      "connectedClients": [
        {
          "id": "c1",
          "ip": "192.168.1.9",
          "label": "Phone",
          "connectedAt": "2026-12-20T10:00:00.000Z"
        }
      ],
      "maxFailedAttempts": 5,
      "lockoutSeconds": 60,
      "error": null
    });
    let status: RemoteServerStatus = serde_json::from_value(input).unwrap();
    assert_eq!(status.error, None);
    assert_eq!(
      status.connected_clients[0].connected_at,
      "2026-12-20T10:00:00.000Z"
    );
    let out = serde_json::to_value(&status).unwrap();
    assert!(out.get("error").is_none());
    assert_eq!(out["qrSvg"], json!(null));
  }

  #[test]
  fn remote_status_cmd_round_trip() {
    let cases = [
      (json!({"type": "nextSlide"}), RemoteCommand::NextSlide),
      (
        json!({"type": "jumpToSection", "index": 2}),
        RemoteCommand::JumpToSection { index: 2 },
      ),
      (
        json!({"type": "setShowState", "showState": "black"}),
        RemoteCommand::SetShowState {
          show_state: ShowState::Black,
        },
      ),
      (
        json!({"type": "clearLayer", "layer": "bg"}),
        RemoteCommand::ClearLayer {
          layer: OutputLayer::Bg,
        },
      ),
      (
        json!({"type": "triggerServiceItem", "itemId": "i1"}),
        RemoteCommand::TriggerServiceItem {
          item_id: "i1".to_string(),
        },
      ),
      (
        json!({"type": "addPassage", "translationId": "kjv", "reference": "John 3:16"}),
        RemoteCommand::AddPassage {
          translation_id: "kjv".to_string(),
          reference: "John 3:16".to_string(),
        },
      ),
      (
        json!({"type": "timerReset", "timerId": "t1"}),
        RemoteCommand::TimerReset {
          timer_id: "t1".to_string(),
        },
      ),
      (
        json!({"type": "setSongArrangement", "slug": "a", "arrangement": null}),
        RemoteCommand::SetSongArrangement {
          slug: "a".to_string(),
          arrangement: None,
        },
      ),
      (
        json!({"type": "setSongArrangement", "slug": "a", "arrangement": ["V1", "C"]}),
        RemoteCommand::SetSongArrangement {
          slug: "a".to_string(),
          arrangement: Some(vec!["V1".to_string(), "C".to_string()]),
        },
      ),
    ];
    for (raw, expected) in cases {
      let parsed: RemoteCommand = serde_json::from_value(raw.clone()).unwrap();
      assert_eq!(parsed, expected);
      assert_eq!(serde_json::to_value(&parsed).unwrap(), raw);
    }
    assert!(serde_json::from_value::<RemoteCommand>(json!({"type": "explode"})).is_err());
  }

  #[test]
  fn remote_deck_label() {
    assert_eq!(format_remote_deck_label(Some(DeckItemKind::Song)), "Lyrics");
    assert_eq!(
      format_remote_deck_label(Some(DeckItemKind::Bible)),
      "Verses"
    );
    assert_eq!(
      format_remote_deck_label(Some(DeckItemKind::Presentation)),
      "Slides"
    );
    assert_eq!(format_remote_deck_label(None), "Slides");
  }

  #[test]
  fn remote_deck_summary() {
    assert_eq!(
      format_remote_slide_summary(DeckItemKind::Song, 0, &["A".to_string(), "B".to_string()]),
      "A \u{00b7} B"
    );
    assert_eq!(
      format_remote_slide_summary(DeckItemKind::Song, 0, &[]),
      "(Empty slide)"
    );
    assert_eq!(
      format_remote_slide_summary(DeckItemKind::Bible, 4, &["For God".to_string()]),
      "For God"
    );
    assert_eq!(
      format_remote_slide_summary(DeckItemKind::Presentation, 2, &[]),
      "Slide 03"
    );
    assert_eq!(
      format_remote_slide_summary(DeckItemKind::Presentation, 2, &["Welcome".to_string()]),
      "Welcome"
    );
  }

  #[test]
  fn remote_deck_json() {
    let snap: RemoteDeckSnapshot = serde_json::from_value(json!({
      "deckId": "d",
      "title": "T",
      "kind": "song",
      "activeSlideIndex": null,
      "groups": [{
        "groupIndex": 0,
        "sectionId": "s",
        "sectionLabel": "Verse 1",
        "sectionType": "verse",
        "colorCss": "#2563eb",
        "slides": [{"flatIndex": 0, "lines": ["a"]}]
      }]
    }))
    .unwrap();
    assert_eq!(snap.active_slide_index, None);
    assert_eq!(snap.groups[0].slides[0].lines, vec!["a".to_string()]);
  }
}
