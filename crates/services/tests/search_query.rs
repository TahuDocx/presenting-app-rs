#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::content::SongSummary;
use presenting_core::search::{RemoteSongHit, SearchItemKind};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::search::{query_search_index, rebuild_search_index, search_remote_songs};

fn write_song(paths: &DataPaths, slug: &str, meta_json: &str, lyrics: &str) {
  let dir = paths.songs_dir.join(slug);
  fs::create_dir_all(&dir).unwrap();
  fs::write(dir.join("song.json"), meta_json).unwrap();
  fs::write(dir.join("lyrics.txt"), lyrics).unwrap();
}

fn write_pres(paths: &DataPaths, slug: &str, json: &str) {
  let dir = paths.presentations_dir.join(slug);
  fs::create_dir_all(&dir).unwrap();
  fs::write(dir.join("presentation.json"), json).unwrap();
}

fn seed_two_songs(paths: &DataPaths) {
  write_song(
    paths,
    "kasih-setia",
    r#"{"schemaVersion":1,"title":"Kásih Setia","author":"Wira Negara","tags":["Penyembahan"],"collections":[]}"#,
    "[Verse 1]\nTuhan sungguh baik\nDalam hidupku",
  );
  write_song(
    paths,
    "amazing-grace",
    r#"{"schemaVersion":1,"title":"Amazing Grace","author":"John Newton","tags":["Hymn"],"collections":[]}"#,
    "[Verse 1]\nAmazing grace how sweet the sound\n[Chorus]\nKasih Tuhan kekal selamanya",
  );
}

#[test]
fn search_query_folds_and_ranks() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  seed_two_songs(&paths);

  let stats = rebuild_search_index(&paths).unwrap();
  assert_eq!(stats.songs_indexed, 2);
  assert_eq!(stats.presentations_indexed, 0);

  let kasih_res = query_search_index(&paths, "kasih", Some(SearchItemKind::Song)).unwrap();
  assert_eq!(kasih_res.song_slugs, vec!["kasih-setia", "amazing-grace"]);
  assert_eq!(kasih_res.hits[0].kind, SearchItemKind::Song);

  let accented_res =
    query_search_index(&paths, "ka\u{301}sih", Some(SearchItemKind::Song)).unwrap();
  assert_eq!(
    accented_res.song_slugs,
    vec!["kasih-setia", "amazing-grace"]
  );

  let lyric_res =
    query_search_index(&paths, "sweet the sound", Some(SearchItemKind::Song)).unwrap();
  assert_eq!(lyric_res.song_slugs, vec!["amazing-grace"]);

  assert_eq!(
    query_search_index(&paths, "Newton", Some(SearchItemKind::Song))
      .unwrap()
      .song_slugs,
    vec!["amazing-grace"]
  );
  assert_eq!(
    query_search_index(&paths, "penyembahan", Some(SearchItemKind::Song))
      .unwrap()
      .song_slugs,
    vec!["kasih-setia"]
  );
}

#[test]
fn search_query_ignores_markup() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  write_song(
    &paths,
    "clean-lyrics-test",
    r#"{"schemaVersion":1,"title":"Clean Lyrics Test","tags":[],"collections":[]}"#,
    "[Bridge]\n@note: Whisper softly here\n@dwell: 4500\n\\[LiteralAtSign]\nThrough [G]many dangers [D]toils and snares",
  );

  let _ = rebuild_search_index(&paths).unwrap();

  assert_eq!(
    query_search_index(&paths, "Whisper", Some(SearchItemKind::Song))
      .unwrap()
      .song_slugs,
    Vec::<String>::new()
  );
  assert_eq!(
    query_search_index(&paths, "Bridge", Some(SearchItemKind::Song))
      .unwrap()
      .song_slugs,
    Vec::<String>::new()
  );
  assert_eq!(
    query_search_index(&paths, "many dangers toils", Some(SearchItemKind::Song))
      .unwrap()
      .song_slugs,
    vec!["clean-lyrics-test"]
  );
}

#[test]
fn search_query_presentations() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  write_pres(
    &paths,
    "sunday-announcements",
    r#"{"schemaVersion":1,"slug":"sunday-announcements","title":"Sunday Announcements","tags":["Announcements","Youth"],"collections":[],"sections":[{"id":"sec-1","label":"Slide 1","type":"other","slides":[{"id":"s1","lines":["Youth Camp Registration closes Friday"]}]}],"createdAt":"","updatedAt":""}"#,
  );

  let stats = rebuild_search_index(&paths).unwrap();
  assert_eq!(stats.presentations_indexed, 1);

  let by_slide = query_search_index(
    &paths,
    "Youth Camp Registration",
    Some(SearchItemKind::Presentation),
  )
  .unwrap();
  assert_eq!(by_slide.presentation_slugs, vec!["sunday-announcements"]);

  let by_tag =
    query_search_index(&paths, "announcements", Some(SearchItemKind::Presentation)).unwrap();
  assert_eq!(by_tag.presentation_slugs, vec!["sunday-announcements"]);
}

#[test]
fn search_query_blank_and_missing_db() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  seed_two_songs(&paths);

  let blank = query_search_index(&paths, "  ", None).unwrap();
  assert_eq!(blank.query, "  ");
  assert!(blank.song_slugs.is_empty());
  assert!(blank.presentation_slugs.is_empty());
  assert!(blank.hits.is_empty());

  assert!(!paths.library_db.exists());
  let found = query_search_index(&paths, "kasih", Some(SearchItemKind::Song)).unwrap();
  assert_eq!(found.song_slugs, vec!["kasih-setia", "amazing-grace"]);
}

#[test]
fn search_query_recovers_from_corrupt_db() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  write_song(
    &paths,
    "resilient-song",
    r#"{"schemaVersion":1,"title":"Resilient Song","tags":[],"collections":[]}"#,
    "Unbreakable hope",
  );
  let _ = rebuild_search_index(&paths).unwrap();

  fs::write(&paths.library_db, "not-a-valid-sqlite-database").unwrap();

  let res = query_search_index(&paths, "Unbreakable", Some(SearchItemKind::Song)).unwrap();
  assert_eq!(res.song_slugs, vec!["resilient-song"]);
}

#[test]
fn search_query_remote_songs() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  write_song(
    &paths,
    "blessed-assurance",
    r#"{"schemaVersion":1,"title":"Blessed Assurance","author":"Fanny Crosby","key":"D","tags":[],"collections":[]}"#,
    "[Chorus]\nThis is my story this is my song\nPraising my Savior all the day long",
  );
  let _ = rebuild_search_index(&paths).unwrap();

  let summary = SongSummary {
    slug: "blessed-assurance".to_string(),
    title: "Blessed Assurance".to_string(),
    author: Some("Fanny Crosby".to_string()),
    key: Some("D".to_string()),
    ccli: None,
    tags: vec![],
    collections: vec![],
    slide_count: 1,
    last_presented_at: None,
    corrupt: None,
    error_message: None,
  };
  let corrupt_summary = SongSummary {
    slug: "corrupt-song".to_string(),
    title: "Blessed Corrupt".to_string(),
    author: None,
    key: None,
    ccli: None,
    tags: vec![],
    collections: vec![],
    slide_count: 0,
    last_presented_at: None,
    corrupt: Some(true),
    error_message: Some("bad json".to_string()),
  };
  let expected = vec![RemoteSongHit {
    slug: "blessed-assurance".to_string(),
    title: "Blessed Assurance".to_string(),
    author: Some("Fanny Crosby".to_string()),
    key: Some("D".to_string()),
  }];

  let hits = search_remote_songs(
    &paths,
    &[summary.clone(), corrupt_summary.clone()],
    "Savior all the day",
    30,
  )
  .unwrap();
  assert_eq!(hits, expected);

  let blank_hits = search_remote_songs(&paths, &[summary, corrupt_summary], "  ", 30).unwrap();
  assert_eq!(blank_hits, expected);
}
