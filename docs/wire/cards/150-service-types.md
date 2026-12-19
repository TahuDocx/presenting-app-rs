# Card 150: Service Plan types
Milestone: M5 (Service Plan; shared types used by playlist helpers, remote snapshot, and later services)
Tier: small
Size: large
Crate: presenting-core
Filter: service::tests::types_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\service.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Needs cards 151 (`core::media::MediaKind`) and 152 (`core::bible::BibleVerse`) done.

## Goal

`presenting_core::service` holds `ServiceItemKind`, `ServiceBiblePayload`, `ServiceItem`,
`ServicePlaylist`, `ServicePlaylistSummary`, `PlaylistListResult`, serializing to the same JSON as
`shared/types.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 466-512: the types

## Rust shape (copy exactly; type card, so there are no function bodies to write)

The whole of `service.rs` above `#[cfg(test)]` is this (types only):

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

## Tests

Step 3: create `service.rs` with the banner and only the test module below, add `pub mod service;` to
`lib.rs`; `red` fails to compile = expected red. Step 4: add the types above the tests. Test module
(`#[cfg(test)]`, `#[allow(clippy::unwrap_used, clippy::expect_used)]`; `use super::*;`,
`use serde::de::DeserializeOwned;`, `use serde_json::Value;`) with this helper:

    /// Parse `raw` into `T`, serialize it back, and require the same JSON value.
    fn roundtrip<T: DeserializeOwned + Serialize>(raw: &str) {
      let parsed: T = serde_json::from_str(raw).unwrap();
      let expected: Value = serde_json::from_str(raw).unwrap();
      assert_eq!(serde_json::to_value(&parsed).unwrap(), expected);
    }

- `types_item_roundtrip_for_each_kind`: five `roundtrip::<ServiceItem>(...)` calls:
  `r#"{"id":"a","kind":"song","title":"Way Maker","subtitle":"Key E · 6 slides","songSlug":"way-maker"}"#`;
  `r#"{"id":"b","kind":"verse","title":"John 3:16","subtitle":"KJV · 1 verse","bibleRef":{"translationId":"kjv","translationAbbreviation":"KJV","reference":"John 3:16","verses":[{"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":"For God so loved the world, that he gave his only begotten Son."}]}}"#`;
  `r#"{"id":"d","kind":"media","title":"Loop","mediaId":"m1","mediaKind":"video","mediaSrc":"media://m1","mediaName":"Amber Particles Loop.mp4","durationSec":12.5}"#`;
  `r#"{"id":"c","kind":"note","title":"Offering","note":"Pass the plates"}"#`;
  `r#"{"id":"e","kind":"presentation","title":"Sermon","presentationSlug":"sunday-sermon"}"#`
- `types_playlist_and_summaries_roundtrip`:
  `roundtrip::<ServicePlaylist>(r#"{"schemaVersion":1,"id":"pl-1","name":"Sunday Service","createdAt":"2026-12-14T00:00:00.000Z","updatedAt":"2026-12-14T00:00:00.000Z","items":[{"id":"a","kind":"song","title":"Way Maker","subtitle":"Key E · 6 slides","songSlug":"way-maker"},{"id":"c","kind":"note","title":"Offering","note":"Pass the plates"}]}"#)`;
  `roundtrip::<PlaylistListResult>(r#"{"playlists":[{"id":"pl-1","name":"Sunday Service","itemCount":3,"updatedAt":"2026-12-14T00:00:00.000Z"},{"id":"pl-2","name":"Broken","itemCount":0,"updatedAt":"2026-12-14T00:00:00.000Z","corrupt":true,"errorMessage":"Unexpected token"}],"corruptCount":1}"#)`
- `types_kind_strings_match_typescript`: for each pair, `serde_json::to_value(kind).unwrap() == Value::from(text)`:
  (`Song`, `"song"`), (`Presentation`, `"presentation"`), (`Verse`, `"verse"`), (`Media`, `"media"`),
  (`Audio`, `"audio"`), (`Countdown`, `"countdown"`), (`Note`, `"note"`)

Vectors verified: the song and note items come from `ITEMS` in `tests/renderer/lib/remote-service.test.ts`
(vitest: `Tests  3 passed (3)`); every sample typed against `shared/types.ts` with `node_modules/typescript/bin/tsc --noEmit
--strict` and printed with `JSON.stringify` (node 26), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18 (the tests also pass against the given types).

## Port notes

- `ServiceItem` and `ServiceItemKind` derive `Default` so later tests can write `ServiceItem { id: ..., ..Default::default() }`; the default kind is `Song` and carries no TS meaning.
- `reference` is a plain `String` here; the parsed reference type lives in `core::bible`.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod service;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Playlist helpers (card 030), the remote snapshot types (card 034), Cargo.toml.
