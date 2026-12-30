//! Validation of phone commands and queries.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_remote_server::messages::RemoteQuery;
use presenting_remote_server::protocol::*;
use serde_json::{Value, json};

/// Parsed command back as JSON, so each case reads like the React test.
fn command(raw: Value) -> Option<Value> {
  parse_remote_command(&raw).map(|c| serde_json::to_value(c).unwrap())
}

#[test]
fn wsparse_basic_commands() {
  for same in [
    json!({"type": "nextSlide"}),
    json!({"type": "prevSlide"}),
    json!({"type": "nextGroup"}),
    json!({"type": "clearAll"}),
    json!({"type": "jumpToSection", "index": 3}),
    json!({"type": "presentSlide", "index": 0}),
    json!({"type": "presentSlide", "index": 9999}),
    json!({"type": "setShowState", "showState": "black"}),
    json!({"type": "clearLayer", "layer": "bg"}),
  ] {
    assert_eq!(command(same.clone()), Some(same));
  }
  assert_eq!(
    command(json!({"type": "presentSlide", "index": 3.0})),
    Some(json!({"type": "presentSlide", "index": 3}))
  );
  for bad in [
    json!({"type": "jumpToSection", "index": -1}),
    json!({"type": "jumpToSection", "index": 1.5}),
    json!({"type": "presentSlide", "index": 10_000}),
    json!({"type": "presentSlide", "index": -1}),
    json!({"type": "presentSlide", "index": 2.5}),
    json!({"type": "presentSlide", "index": "3"}),
    json!({"type": "presentSlide"}),
    json!({"type": "setShowState", "showState": "invalid"}),
    json!({"type": "clearLayer", "layer": "bogus"}),
    json!({"type": "dropDatabase"}),
    json!(null),
    json!("nextSlide"),
    json!(["nextSlide"]),
  ] {
    assert_eq!(command(bad.clone()), None, "{bad}");
  }
}

#[test]
fn wsparse_service_and_timer_commands() {
  for same in [
    json!({"type": "triggerServiceItem", "itemId": "item-1"}),
    json!({"type": "addSong", "slug": "amazing-grace"}),
    json!({"type": "timerStartPause", "timerId": "timer-countdown"}),
    json!({"type": "timerReset", "timerId": "timer-countdown"}),
    json!({"type": "messageToggle"}),
  ] {
    assert_eq!(command(same.clone()), Some(same));
  }
  assert_eq!(
    command(json!({"type": "addPassage", "translationId": "kjv", "reference": " John 3:16-18 "})),
    Some(json!({"type": "addPassage", "translationId": "kjv", "reference": "John 3:16-18"}))
  );
  for bad in [
    json!({"type": "triggerServiceItem"}),
    json!({"type": "addSong", "slug": ""}),
    json!({"type": "addSong", "slug": 42}),
    json!({"type": "addSong", "slug": "x".repeat(201)}),
    json!({"type": "addSong", "slug": "a\u{7}b"}),
    json!({"type": "addPassage", "translationId": "kjv", "reference": "   "}),
    json!({"type": "addPassage", "translationId": "kjv", "reference": "J".repeat(81)}),
    json!({"type": "addPassage", "translationId": "../kjv", "reference": "John 3:16"}),
    json!({"type": "timerReset", "timerId": ""}),
  ] {
    assert_eq!(command(bad.clone()), None, "{bad}");
  }
}

#[test]
fn wsparse_song_arrangement() {
  let with = |arrangement: Value| {
    command(
      json!({"type": "setSongArrangement", "slug": "amazing-grace", "arrangement": arrangement}),
    )
  };
  assert_eq!(
    with(json!([" Chorus ", "Verse 1", "Chorus"])),
    Some(
      json!({"type": "setSongArrangement", "slug": "amazing-grace", "arrangement": ["Chorus", "Verse 1", "Chorus"]})
    )
  );
  assert_eq!(
    with(Value::Null),
    Some(json!({"type": "setSongArrangement", "slug": "amazing-grace", "arrangement": null}))
  );
  for bad in [
    json!([]),
    json!("Chorus"),
    json!(["   "]),
    json!(vec!["Chorus"; 101]),
  ] {
    assert_eq!(with(bad.clone()), None, "{bad}");
  }
  assert_eq!(
    command(json!({"type": "setSongArrangement", "slug": "", "arrangement": null})),
    None
  );
  assert_eq!(
    command(json!({"type": "setSongArrangement", "slug": "amazing-grace"})),
    None
  );
}

#[test]
fn wsparse_queries() {
  let search = |text: &str| parse_remote_query(&json!({"kind": "searchSongs", "text": text}));
  assert_eq!(
    search(" grace "),
    Some(RemoteQuery::SearchSongs {
      text: "grace".to_string()
    })
  );
  assert_eq!(
    search(""),
    Some(RemoteQuery::SearchSongs {
      text: String::new()
    })
  );
  assert_eq!(search(&"g".repeat(81)), None);
  assert_eq!(
    parse_remote_query(&json!({"kind": "listTranslations"})),
    Some(RemoteQuery::ListTranslations)
  );
  assert_eq!(
    parse_remote_query(
      &json!({"kind": "lookupPassage", "translationId": "kjv", "reference": "John 3:16"})
    ),
    Some(RemoteQuery::LookupPassage {
      translation_id: "kjv".to_string(),
      reference: "John 3:16".to_string()
    })
  );
  for bad in [
    json!({"kind": "lookupPassage", "translationId": "kjv", "reference": ""}),
    json!({"kind": "deleteSongs"}),
    json!(null),
  ] {
    assert_eq!(parse_remote_query(&bad), None, "{bad}");
  }
}

#[test]
fn wsparse_safe_integers() {
  assert_eq!(read_safe_integer(Some(&json!(7))), Some(7));
  assert_eq!(read_safe_integer(Some(&json!(1.5))), None);
  assert_eq!(
    read_safe_integer(Some(&json!(9_007_199_254_740_992_i64))),
    None
  );
  assert_eq!(read_safe_integer(None), None);
}
