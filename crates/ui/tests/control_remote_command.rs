#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::remote_model::RemoteCommand;
use presenting_core::service::{ServiceItemKind, ServicePlaylist};
use presenting_core::types::{ShowState, TimerStatus};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn cmd(raw: Value) -> RemoteCommand {
  serde_json::from_value::<RemoteCommand>(raw).unwrap()
}

fn pl_json(id: &str, name: &str, items: Value) -> Value {
  json!({
    "schemaVersion": 1,
    "id": id,
    "name": name,
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": items
  })
}

fn song_item(id: &str) -> Value {
  json!({
    "id": id,
    "kind": "song",
    "title": id.to_uppercase(),
    "subtitle": "x",
    "songSlug": id
  })
}

fn setup_backend() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok("savePlaylist", pl_json("pl-a", "A", json!([])));
  be.ok("listPlaylists", json!({"playlists": [], "corruptCount": 0}));
  be
}

fn fresh_state() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = 1_000_000;
  ctl.settings.library.autosave_interval_ms = 1500;
  ctl
}

fn state_with(items: Value) -> ControlState {
  let mut ctl = fresh_state();
  let playlist: ServicePlaylist = serde_json::from_value(pl_json("pl-a", "A", items)).unwrap();
  ctl.active_playlist = Some(playlist);
  ctl
}

fn base_state() -> ControlState {
  let mut ctl = state_with(json!([song_item("a"), song_item("b")]));
  ctl.active_service_item_id = Some("a".to_string());
  ctl
}

fn titles(ctl: &ControlState) -> Vec<String> {
  ctl
    .active_playlist
    .as_ref()
    .unwrap()
    .items
    .iter()
    .map(|item| item.title.clone())
    .collect()
}

fn calls(be: &FakeBackend) -> Vec<String> {
  be.call_names()
    .into_iter()
    .filter(|name| name != "broadcastOutput")
    .collect()
}

fn sum(slug: &str, title: &str) -> Value {
  json!({"slug": slug, "title": title, "tags": [], "collections": [], "slideCount": 2})
}

fn set_songs(ctl: &mut ControlState, songs: Value) {
  ctl.songs = serde_json::from_value(songs).unwrap();
}

fn expect_rejected(ctl: &ControlState, detail: &str) {
  assert_eq!(ctl.status_message, format!("Remote add rejected: {detail}"));
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "Remote add rejected");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some(detail));
}

#[test]
fn control_rcmd_trigger() {
  let be = setup_backend();
  let mut ctl = state_with(json!([
    {
      "id": "item-3",
      "kind": "media",
      "title": "Photo",
      "mediaKind": "image",
      "mediaSrc": "media://local/p.png"
    },
    {"id": "item-n", "kind": "note", "title": "Remember"}
  ]));
  ctl.status_message = "X".to_string();

  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "triggerServiceItem", "itemId": "item-3"})),
  );
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-3"));
  assert_eq!(ctl.status_message, "X");
  assert_eq!(
    serde_json::to_value(ctl.output.output_state.background.as_ref().unwrap()).unwrap(),
    json!({"kind": "image", "src": "media://local/p.png", "fit": "cover", "muted": true, "loop": true})
  );

  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "triggerServiceItem", "itemId": "item-n"})),
  );
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-n"));
  assert_eq!(ctl.status_message, "Note: Remember");

  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "triggerServiceItem", "itemId": "zzz"})),
  );
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-n"));
  assert_eq!(ctl.status_message, "Note: Remember");

  let be2 = setup_backend();
  let mut none = fresh_state();
  none.status_message = "X".to_string();
  none.active_playlist = None;
  none.active_service_item_id = None;
  none.handle_remote_command(
    &be2,
    &cmd(json!({"type": "triggerServiceItem", "itemId": "item-3"})),
  );
  assert_eq!(none.active_service_item_id, None);
  assert_eq!(none.status_message, "X");
}

#[test]
fn control_rcmd_add_song() {
  let grace_bad = json!([
    sum("grace", "Grace"),
    {"slug": "bad", "title": "Bad", "tags": [], "collections": [], "slideCount": 2, "corrupt": true}
  ]);

  // found
  let be = setup_backend();
  let mut ctl = base_state();
  set_songs(&mut ctl, grace_bad.clone());
  ctl.handle_remote_command(&be, &cmd(json!({"type": "addSong", "slug": "grace"})));
  assert_eq!(titles(&ctl), vec!["A", "Grace", "B"]);
  assert_eq!(ctl.status_message, "Added to service: Grace");
  assert_eq!(calls(&be), vec!["savePlaylist"]);

  // corrupt, slug is in the list: no reload
  let be = setup_backend();
  let mut ctl = base_state();
  set_songs(&mut ctl, grace_bad);
  ctl.handle_remote_command(&be, &cmd(json!({"type": "addSong", "slug": "bad"})));
  assert_eq!(titles(&ctl), vec!["A", "B"]);
  expect_rejected(&ctl, "Unknown song \"bad\"");
  assert!(calls(&be).is_empty());

  // stale list: reload finds it
  let be = setup_backend();
  be.ok(
    "listSongs",
    json!({"songs": [sum("grace", "Grace"), sum("newone", "New One")], "corruptCount": 0}),
  );
  let mut ctl = base_state();
  set_songs(&mut ctl, json!([sum("grace", "Grace")]));
  ctl.handle_remote_command(&be, &cmd(json!({"type": "addSong", "slug": "newone"})));
  assert_eq!(titles(&ctl), vec!["A", "New One", "B"]);
  assert_eq!(calls(&be), vec!["listSongs", "savePlaylist"]);
  assert!(ctl.toasts.toasts.is_empty());

  // unknown after reload
  let be = setup_backend();
  be.ok(
    "listSongs",
    json!({"songs": [sum("grace", "Grace")], "corruptCount": 0}),
  );
  let mut ctl = base_state();
  set_songs(&mut ctl, json!([sum("grace", "Grace")]));
  ctl.handle_remote_command(&be, &cmd(json!({"type": "addSong", "slug": "nope"})));
  assert_eq!(titles(&ctl), vec!["A", "B"]);
  expect_rejected(&ctl, "Unknown song \"nope\"");
  assert_eq!(calls(&be), vec!["listSongs"]);

  // no playlist
  let be = setup_backend();
  be.ok(
    "createPlaylist",
    pl_json("pl-n", "Sunday Service", json!([])),
  );
  let mut ctl = fresh_state();
  ctl.active_playlist = None;
  ctl.active_service_item_id = None;
  set_songs(&mut ctl, json!([sum("grace", "Grace")]));
  ctl.handle_remote_command(&be, &cmd(json!({"type": "addSong", "slug": "grace"})));
  let created = be.calls_to("createPlaylist");
  assert_eq!(created.len(), 1);
  assert_eq!(created[0][0], json!("Sunday Service"));
  let items = created[0][1].as_array().unwrap();
  assert_eq!(items.len(), 1);
  assert_eq!(items[0]["title"], json!("Grace"));
  assert_eq!(items[0]["songSlug"], json!("grace"));
  assert_eq!(ctl.status_message, "Created service: Sunday Service");
}

fn verse(n: u32, text: &str) -> Value {
  json!({"bookId": 43, "bookName": "John", "chapter": 3, "verse": n, "text": text})
}

#[test]
fn control_rcmd_add_passage() {
  let command =
    cmd(json!({"type": "addPassage", "translationId": "kjv", "reference": "John 3:16-17"}));

  let be = setup_backend();
  be.ok(
    "lookupBibleReference",
    json!({
      "translationId": "kjv",
      "translationAbbreviation": "KJV",
      "reference": {
        "bookId": 43, "bookName": "John", "chapter": 3, "verseStart": 16, "verseEnd": 17,
        "wholeChapter": false, "normalizedRef": "John 3:16-17"
      },
      "verses": [verse(16, "For God so loved"), verse(17, "For God sent not")]
    }),
  );
  let mut ctl = base_state();
  ctl.handle_remote_command(&be, &command);
  assert_eq!(
    be.calls_to("lookupBibleReference"),
    vec![json!(["kjv", "John 3:16-17"])]
  );
  assert_eq!(titles(&ctl), vec!["A", "John 3:16-17", "B"]);
  let item = &ctl.active_playlist.as_ref().unwrap().items[1];
  assert_eq!(item.kind, ServiceItemKind::Verse);
  assert_eq!(item.subtitle.as_deref(), Some("KJV \u{b7} 2 verses"));
  assert_eq!(ctl.status_message, "Added to service: John 3:16-17 (KJV)");

  let be = setup_backend();
  be.ok(
    "lookupBibleReference",
    json!({
      "translationId": "kjv",
      "translationAbbreviation": "KJV",
      "reference": {
        "bookId": 43, "bookName": "John", "chapter": 99, "verseStart": 1, "verseEnd": 1,
        "wholeChapter": false, "normalizedRef": "John 99:1"
      },
      "verses": []
    }),
  );
  let mut ctl = base_state();
  let empty_command =
    cmd(json!({"type": "addPassage", "translationId": "kjv", "reference": "John 99:1"}));
  ctl.handle_remote_command(&be, &empty_command);
  assert_eq!(titles(&ctl), vec!["A", "B"]);
  expect_rejected(&ctl, "No verses for \"John 99:1\"");

  let be = setup_backend();
  be.fail("lookupBibleReference", "INVALID_INPUT", "Unknown book");
  let mut ctl = base_state();
  ctl.handle_remote_command(&be, &command);
  assert_eq!(titles(&ctl), vec!["A", "B"]);
  expect_rejected(&ctl, "Unknown book");
}

fn timer_status(ctl: &ControlState, id: &str) -> TimerStatus {
  ctl.timers.iter().find(|t| t.id == id).unwrap().status
}

#[test]
fn control_rcmd_timers() {
  let be = FakeBackend::new();
  let mut ctl = fresh_state();
  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "timerStartPause", "timerId": "timer-elapsed"})),
  );
  assert_eq!(timer_status(&ctl, "timer-elapsed"), TimerStatus::Running);
  assert_eq!(ctl.status_message, "Sermon: Running");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let timers_before = ctl.timers.clone();
  let status_before = ctl.status_message.clone();
  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "timerStartPause", "timerId": "zzz"})),
  );
  assert_eq!(ctl.timers, timers_before);
  assert_eq!(ctl.status_message, status_before);

  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "timerReset", "timerId": "timer-elapsed"})),
  );
  assert_eq!(timer_status(&ctl, "timer-elapsed"), TimerStatus::Idle);
  assert_eq!(ctl.status_message, "Timer reset");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  ctl.status_message = "X".to_string();
  ctl.handle_remote_command(&be, &cmd(json!({"type": "timerReset", "timerId": "zzz"})));
  assert_eq!(ctl.status_message, "X");
}

fn grace_song(arrangement: Option<Value>) -> Value {
  let mut song = json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "tags": [],
    "collections": [],
    "lyricsRaw": "",
    "sections": [
      {"id": "s1", "label": "Verse 1", "type": "verse", "slides": [{"id": "g1", "lines": ["a"]}]},
      {"id": "s2", "label": "Chorus", "type": "chorus", "slides": [{"id": "g2", "lines": ["b"]}]}
    ]
  });
  if let Some(arr) = arrangement {
    song["arrangement"] = arr;
  }
  song
}

fn arrangement_calls(
  slug: &str,
  arrangement: Value,
  read_only: bool,
  with_song: bool,
) -> Vec<Value> {
  let be = FakeBackend::new();
  be.ok(
    "setSongArrangement",
    grace_song(Some(json!(["Chorus", "Verse 1"]))),
  );
  let mut ctl = fresh_state();
  if with_song {
    ctl.active_song = Some(serde_json::from_value(grace_song(None)).unwrap());
  }
  ctl.library_lock.read_only = read_only;
  ctl.handle_remote_command(
    &be,
    &cmd(json!({"type": "setSongArrangement", "slug": slug, "arrangement": arrangement})),
  );
  be.calls_to("setSongArrangement")
}

#[test]
fn control_rcmd_arrangement() {
  assert_eq!(
    arrangement_calls("grace", json!([" chorus ", "VERSE 1"]), false, true),
    vec![json!(["grace", ["Chorus", "Verse 1"]])]
  );
  assert_eq!(
    arrangement_calls("grace", json!(null), false, true),
    vec![json!(["grace", null])]
  );
  assert_eq!(
    arrangement_calls("grace", json!(["Verse 1", "Bridge"]), false, true).len(),
    0
  );
  assert_eq!(arrangement_calls("grace", json!([]), false, true).len(), 0);
  assert_eq!(
    arrangement_calls("other", json!(["Verse 1"]), false, true).len(),
    0
  );
  assert_eq!(
    arrangement_calls("grace", json!(["Verse 1"]), true, true).len(),
    0
  );
  assert_eq!(
    arrangement_calls("grace", json!(["Verse 1"]), false, false).len(),
    0
  );
}

#[test]
fn control_rcmd_transport() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  ctl.handle_remote_command(&be, &cmd(json!({"type": "nextSlide"})));
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");

  ctl.handle_remote_command(&be, &cmd(json!({"type": "nextGroup"})));
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.status_message, "Live: Slide 3/6");

  ctl.handle_remote_command(&be, &cmd(json!({"type": "prevSlide"})));
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Live: Slide 2/6");

  ctl.handle_remote_command(&be, &cmd(json!({"type": "presentSlide", "index": 4})));
  assert_eq!(ctl.active_slide_index, Some(4));
  assert_eq!(ctl.status_message, "Live: Slide 5/6");

  ctl.handle_remote_command(&be, &cmd(json!({"type": "jumpToSection", "index": 1})));
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Live: Slide 2/6");

  ctl.handle_remote_command(&be, &cmd(json!({"type": "presentSlide", "index": 99})));
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Live: Slide 2/6");

  ctl.handle_remote_command(&be, &cmd(json!({"type": "presentSlide", "index": -1})));
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Live: Slide 2/6");
}

fn show_row(ctl: &ControlState) -> (ShowState, Option<bool>, u64) {
  let out = &ctl.output.output_state;
  (out.show_state, out.clear_held, out.rev)
}

fn set_show(ctl: &mut ControlState, be: &FakeBackend, show_state: &str) {
  ctl.handle_remote_command(
    be,
    &cmd(json!({"type": "setShowState", "showState": show_state})),
  );
}

#[test]
fn control_rcmd_show_state() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  set_show(&mut ctl, &be, "black");
  assert_eq!(show_row(&ctl), (ShowState::Black, Some(false), 1));
  set_show(&mut ctl, &be, "black");
  assert_eq!(show_row(&ctl), (ShowState::Program, Some(false), 2));
  set_show(&mut ctl, &be, "logo");
  assert_eq!(show_row(&ctl), (ShowState::Logo, Some(false), 3));
  set_show(&mut ctl, &be, "clear");
  assert_eq!(show_row(&ctl), (ShowState::Logo, Some(true), 4));
  set_show(&mut ctl, &be, "clear");
  assert_eq!(show_row(&ctl), (ShowState::Logo, Some(false), 5));
  set_show(&mut ctl, &be, "black");
  assert_eq!(show_row(&ctl), (ShowState::Black, Some(false), 6));
  set_show(&mut ctl, &be, "program");
  assert_eq!(show_row(&ctl), (ShowState::Program, Some(false), 7));

  let mut second = ControlState::new();
  set_show(&mut second, &be, "program");
  assert_eq!(show_row(&second), (ShowState::Program, Some(false), 1));
}

fn flags(ctl: &ControlState) -> [bool; 5] {
  let c = &ctl.output.output_state.cleared;
  [c.bg, c.content, c.message, c.overlay, c.audio]
}

fn clear_layer(ctl: &mut ControlState, be: &FakeBackend, layer: &str) {
  ctl.handle_remote_command(be, &cmd(json!({"type": "clearLayer", "layer": layer})));
}

#[test]
fn control_rcmd_clear() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.handle_remote_command(&be, &cmd(json!({"type": "presentSlide", "index": 1})));
  assert_eq!(ctl.output.output_state.rev, 1);

  clear_layer(&mut ctl, &be, "content");
  assert_eq!(flags(&ctl), [false, true, false, false, false]);
  assert_eq!(ctl.output.output_state.rev, 2);
  clear_layer(&mut ctl, &be, "message");
  assert_eq!(flags(&ctl), [false, true, true, false, false]);
  assert_eq!(ctl.output.output_state.rev, 3);
  clear_layer(&mut ctl, &be, "bg");
  assert_eq!(ctl.output.output_state.rev, 4);
  clear_layer(&mut ctl, &be, "overlay");
  assert_eq!(ctl.output.output_state.rev, 5);
  clear_layer(&mut ctl, &be, "audio");
  assert_eq!(flags(&ctl), [true; 5]);
  assert_eq!(ctl.output.output_state.rev, 6);

  let mut fresh = ControlState::new();
  set_show(&mut fresh, &be, "black");
  let rev = fresh.output.output_state.rev;
  fresh.handle_remote_command(&be, &cmd(json!({"type": "clearAll"})));
  assert_eq!(fresh.output.output_state.show_state, ShowState::Program);
  assert_eq!(fresh.output.output_state.clear_held, Some(false));
  assert_eq!(flags(&fresh), [true; 5]);
  assert_eq!(fresh.output.output_state.rev, rev + 2);
  fresh.handle_remote_command(&be, &cmd(json!({"type": "clearAll"})));
  assert_eq!(fresh.output.output_state.rev, rev + 3);
}
