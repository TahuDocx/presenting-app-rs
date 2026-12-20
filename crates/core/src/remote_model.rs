//! core::remote_model -- Phone remote service snapshot, insert slot, and local countdown math.
//! Layer: core  Rank: 3 (imports core::service, core::service_plan, core::types)
//! Invariant: phone adds land after the live item, else at the end; countdown time is computed locally.

use serde::{Deserialize, Serialize};

use crate::service::{ServiceItem, ServiceItemKind, ServicePlaylist};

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
}
