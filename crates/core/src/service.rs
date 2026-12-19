//! core::service -- Service Plan item, playlist, and summary types shared with presenting-app.
//! Layer: core  Rank: 1 (imports core::bible and core::media types)
//! Invariant: JSON keys are camelCase exactly as `shared/types.ts`; optional fields are omitted when `None`.

use serde::{Deserialize, Serialize};

use crate::bible::BibleVerse;
use crate::media::MediaKind;

/// Kind of a Service Plan row (`ServiceItemKind` in TS).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceItemKind {
  /// A song.
  #[default]
  Song,
  /// A presentation deck.
  Presentation,
  /// A scripture passage.
  Verse,
  /// A media background.
  Media,
  /// An audio clip.
  Audio,
  /// A countdown.
  Countdown,
  /// An operator-only note (never presented).
  Note,
}

/// Scripture stored inside a `verse` service item (`ServiceBiblePayload` in TS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceBiblePayload {
  /// Translation id.
  pub translation_id: String,
  /// Translation abbreviation.
  pub translation_abbreviation: String,
  /// Reference text, e.g. `John 3:16`.
  pub reference: String,
  /// The verses.
  pub verses: Vec<BibleVerse>,
}

/// One row of a Service Plan (`ServiceItem` in TS).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceItem {
  /// Client-generated id, e.g. `svc-1a2b3c4d`.
  pub id: String,
  /// Row kind.
  pub kind: ServiceItemKind,
  /// Row title.
  pub title: String,
  /// Secondary line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub subtitle: Option<String>,
  /// Operator note text.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
  /// Song slug for `song` rows.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub song_slug: Option<String>,
  /// Presentation slug for `presentation` rows.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub presentation_slug: Option<String>,
  /// Scripture payload for `verse` rows.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bible_ref: Option<ServiceBiblePayload>,
  /// Media id for `media` and `audio` rows.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub media_id: Option<String>,
  /// Media kind for `media` and `audio` rows.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub media_kind: Option<MediaKind>,
  /// Media source URL.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub media_src: Option<String>,
  /// Media display name.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub media_name: Option<String>,
  /// Duration in seconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub duration_sec: Option<f64>,
}

/// A saved Service Plan (`ServicePlaylist` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicePlaylist {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Playlist id.
  pub id: String,
  /// Playlist name.
  pub name: String,
  /// ISO creation time.
  pub created_at: String,
  /// ISO last-save time.
  pub updated_at: String,
  /// Ordered rows.
  pub items: Vec<ServiceItem>,
}

/// One entry of the playlist list (`ServicePlaylistSummary` in TS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicePlaylistSummary {
  /// Playlist id.
  pub id: String,
  /// Playlist name.
  pub name: String,
  /// Number of rows.
  pub item_count: u32,
  /// ISO last-save time.
  pub updated_at: String,
  /// True when the file could not be read.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub corrupt: Option<bool>,
  /// Read error text for a corrupt file.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error_message: Option<String>,
}

/// Result of listing playlists (`PlaylistListResult` in TS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistListResult {
  /// Readable and corrupt summaries.
  pub playlists: Vec<ServicePlaylistSummary>,
  /// Number of corrupt files.
  pub corrupt_count: u32,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde::de::DeserializeOwned;
  use serde_json::Value;

  /// Parse `raw` into `T`, serialize it back, and require the same JSON value.
  fn roundtrip<T: DeserializeOwned + Serialize>(raw: &str) {
    let parsed: T = serde_json::from_str(raw).unwrap();
    let expected: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), expected);
  }

  #[test]
  fn types_item_roundtrip_for_each_kind() {
    roundtrip::<ServiceItem>(
      r#"{"id":"a","kind":"song","title":"Way Maker","subtitle":"Key E · 6 slides","songSlug":"way-maker"}"#,
    );
    roundtrip::<ServiceItem>(
      r#"{"id":"b","kind":"verse","title":"John 3:16","subtitle":"KJV · 1 verse","bibleRef":{"translationId":"kjv","translationAbbreviation":"KJV","reference":"John 3:16","verses":[{"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":"For God so loved the world, that he gave his only begotten Son."}]}}"#,
    );
    roundtrip::<ServiceItem>(
      r#"{"id":"d","kind":"media","title":"Loop","mediaId":"m1","mediaKind":"video","mediaSrc":"media://m1","mediaName":"Amber Particles Loop.mp4","durationSec":12.5}"#,
    );
    roundtrip::<ServiceItem>(
      r#"{"id":"c","kind":"note","title":"Offering","note":"Pass the plates"}"#,
    );
    roundtrip::<ServiceItem>(
      r#"{"id":"e","kind":"presentation","title":"Sermon","presentationSlug":"sunday-sermon"}"#,
    );
  }

  #[test]
  fn types_playlist_and_summaries_roundtrip() {
    roundtrip::<ServicePlaylist>(
      r#"{"schemaVersion":1,"id":"pl-1","name":"Sunday Service","createdAt":"2026-12-14T00:00:00.000Z","updatedAt":"2026-12-14T00:00:00.000Z","items":[{"id":"a","kind":"song","title":"Way Maker","subtitle":"Key E · 6 slides","songSlug":"way-maker"},{"id":"c","kind":"note","title":"Offering","note":"Pass the plates"}]}"#,
    );
    roundtrip::<PlaylistListResult>(
      r#"{"playlists":[{"id":"pl-1","name":"Sunday Service","itemCount":3,"updatedAt":"2026-12-14T00:00:00.000Z"},{"id":"pl-2","name":"Broken","itemCount":0,"updatedAt":"2026-12-14T00:00:00.000Z","corrupt":true,"errorMessage":"Unexpected token"}],"corruptCount":1}"#,
    );
  }

  #[test]
  fn types_kind_strings_match_typescript() {
    let pairs = [
      (ServiceItemKind::Song, "song"),
      (ServiceItemKind::Presentation, "presentation"),
      (ServiceItemKind::Verse, "verse"),
      (ServiceItemKind::Media, "media"),
      (ServiceItemKind::Audio, "audio"),
      (ServiceItemKind::Countdown, "countdown"),
      (ServiceItemKind::Note, "note"),
    ];
    for (kind, text) in pairs {
      assert_eq!(serde_json::to_value(kind).unwrap(), Value::from(text));
    }
  }
}
