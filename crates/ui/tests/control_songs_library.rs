#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_ui::filters::LibrarySmartFilter;
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn song_summary(slug: &str, title: &str, collections: &[&str]) -> Value {
  json!({
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": collections,
    "slideCount": 2
  })
}

#[test]
fn control_songs_library_load() {
  let be = FakeBackend::new();
  be.ok(
    "listSongs",
    json!({
      "songs": [
        song_summary("grace", "Grace", &[]),
        song_summary("hope", "Hope", &["Old"])
      ],
      "corruptCount": 2
    }),
  )
  .fail("listSongs", "IO_ERROR", "Cannot list");

  let mut ctl = ControlState::new();
  ctl.load_songs(&be);

  let slugs: Vec<&str> = ctl.songs.iter().map(|s| s.slug.as_str()).collect();
  assert_eq!(slugs, vec!["grace", "hope"]);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Warning);
  assert_eq!(ctl.toasts.toasts[0].title, "2 song file(s) flagged");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("Corrupt song entries were skipped without blocking the library.")
  );

  ctl.load_songs(&be);

  assert_eq!(ctl.songs.len(), 2);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "Cannot list");
  assert_eq!(err_toast.detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_songs_library_collections() {
  let be = FakeBackend::new();
  be.ok(
    "listSongs",
    json!({
      "songs": [
        song_summary("grace", "Grace", &[]),
        song_summary("hope", "Hope", &[])
      ],
      "corruptCount": 0
    }),
  );
  be.ok(
    "setSongCollections",
    json!({
      "schemaVersion": 1,
      "slug": "hope",
      "title": "HOPE",
      "tags": [],
      "collections": ["Sunday", "Youth"],
      "lyricsRaw": "",
      "sections": []
    }),
  )
  .fail("setSongCollections", "NOT_FOUND", "Song not found: \"zz\"");

  let mut ctl = ControlState::new();
  ctl.load_songs(&be);

  let next = vec!["Sunday".to_string(), "Youth".to_string()];
  ctl.set_song_collections(&be, "hope", &next);

  assert_eq!(ctl.songs[0].collections, Vec::<String>::new());
  assert_eq!(ctl.songs[1].collections, vec!["Sunday", "Youth"]);
  assert_eq!(
    be.calls_to("setSongCollections"),
    vec![json!(["hope", ["Sunday", "Youth"]])]
  );

  ctl.set_song_collections(&be, "grace", &[String::from("Other")]);

  assert_eq!(ctl.songs[0].collections, Vec::<String>::new());
  assert_eq!(ctl.songs[1].collections, vec!["Sunday", "Youth"]);
  let err_toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(err_toast.tone, ToastTone::Error);
  assert_eq!(err_toast.title, "Song not found: \"zz\"");
  assert_eq!(err_toast.detail.as_deref(), Some("[NOT_FOUND]"));
}

#[test]
fn control_songs_library_filters() {
  let mut ctl = ControlState::new();
  ctl.set_library_smart_filter(LibrarySmartFilter::Tag("Hymn".to_string()));
  ctl.set_library_collection(Some("Sunday Worship".to_string()));

  assert_eq!(
    ctl.library_smart_filter,
    LibrarySmartFilter::Tag("Hymn".to_string())
  );
  assert_eq!(ctl.library_collection.as_deref(), Some("Sunday Worship"));

  ctl.set_library_collection(None);
  assert_eq!(ctl.library_collection, None);
}
