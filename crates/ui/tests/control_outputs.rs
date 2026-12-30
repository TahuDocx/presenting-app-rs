//! The second audience output in the state: opening and closing with the main one, its look, its display (M12).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::media::MediaItem;
use presenting_core::screens::SECOND_SCREEN_ID;
use presenting_core::settings::{MachineSettings, ScreenBackground, ScreenSettings};
use presenting_core::types::default_template;
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json, to_value};
use support::FakeBackend;

fn stream(change: impl FnOnce(&mut ScreenSettings)) -> ScreenSettings {
  let mut screen = ScreenSettings::new(SECOND_SCREEN_ID, "Livestream");
  change(&mut screen);
  screen
}

/// A state with this second output and the templates `default-song` and `lower-third`.
fn state_with(screen: ScreenSettings) -> ControlState {
  let mut ctl = ControlState::new();
  ctl.settings.machine.screens = vec![screen];
  let mut lower = default_template();
  lower.id = "lower-third".into();
  ctl.templates = vec![default_template(), lower];
  ctl
}

fn open(ctl: &ControlState) -> (bool, bool) {
  (ctl.outputs_open.output, ctl.outputs_open.second)
}

/// One toggle of the outputs; `replies` are what the backend tells about the windows.
fn toggle(ctl: &mut ControlState, replies: &[Value]) -> Vec<Value> {
  let be = FakeBackend::new();
  for reply in replies {
    be.ok("toggleWindow", reply.clone());
  }
  ctl.toggle_outputs(&be);
  be.calls_to("toggleWindow")
}

#[test]
fn one_button_opens_and_closes_all_outputs_that_are_on() {
  let mut ctl = state_with(stream(|_| {}));
  let opened = [json!({ "second": true }), json!({ "output": true })];
  // The second one first: it takes only the display chosen for it, and the main one keeps off that.
  assert_eq!(
    toggle(&mut ctl, &opened),
    [json!(["second"]), json!(["output"])]
  );
  assert_eq!(open(&ctl), (true, true));
  let closed = [json!({ "second": false }), json!({ "output": false })];
  assert_eq!(toggle(&mut ctl, &closed).len(), 2);
  assert_eq!(open(&ctl), (false, false));

  // One of them is open: the button is lit and closes it.
  ctl.outputs_open.second = true;
  assert!(ctl.is_output_open());
  assert_eq!(
    toggle(&mut ctl, &[json!({ "second": false })]),
    [json!(["second"])]
  );
  assert!(!ctl.is_output_open());
}

#[test]
fn an_output_that_is_off_or_missing_stays_closed() {
  for screens in [vec![], vec![stream(|screen| screen.enabled = false)]] {
    let mut ctl = ControlState::new();
    ctl.settings.machine.screens = screens;
    assert_eq!(
      toggle(&mut ctl, &[json!({ "output": true })]),
      [json!(["output"])]
    );
    assert_eq!(open(&ctl), (true, false));
    assert_eq!(
      toggle(&mut ctl, &[json!({ "output": false })]),
      [json!(["output"])]
    );
  }
}

#[test]
fn a_second_output_that_cannot_open_does_not_hold_the_main_one() {
  let mut ctl = state_with(stream(|_| {}));
  let be = FakeBackend::new();
  be.fail("toggleWindow", "INTERNAL", "");
  be.ok("toggleWindow", json!({ "output": true }));
  ctl.toggle_outputs(&be);
  assert_eq!(open(&ctl), (true, false));
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "Failed to toggle the Livestream window"
  );
}

/// Saves `screens` as the Settings dialog does; gives the toggled windows.
fn save(ctl: &mut ControlState, screens: Vec<ScreenSettings>) -> Vec<Value> {
  let be = FakeBackend::new();
  let machine = MachineSettings {
    screens: screens.clone(),
    ..ctl.settings.machine.clone()
  };
  be.ok("saveMachineSettings", to_value(machine).unwrap());
  be.ok(
    "toggleWindow",
    json!({ "second": !ctl.outputs_open.second }),
  );
  assert!(ctl.apply_settings_update(&be, &json!({ "screens": screens }), &json!({})));
  be.calls_to("toggleWindow")
}

#[test]
fn the_window_follows_the_switch_in_the_settings() {
  let mut ctl = state_with(stream(|screen| screen.enabled = false));
  let on = vec![stream(|_| {})];
  let off = vec![stream(|screen| screen.enabled = false)];
  assert_eq!(
    save(&mut ctl, on.clone()),
    [] as [Value; 0],
    "nothing is open"
  );
  save(&mut ctl, off.clone());
  ctl.outputs_open.output = true;
  assert_eq!(save(&mut ctl, on.clone()), [json!(["second"])]);
  assert_eq!(open(&ctl), (true, true));

  // Another change leaves the window alone, also one that the user closed.
  let renamed = vec![stream(|screen| screen.name = "OBS".into())];
  assert_eq!(save(&mut ctl, renamed.clone()), [] as [Value; 0]);
  ctl.outputs_open.second = false;
  assert_eq!(save(&mut ctl, on), [] as [Value; 0]);
  ctl.outputs_open.second = true;
  assert_eq!(save(&mut ctl, off), [json!(["second"])]);
  assert_eq!(open(&ctl), (true, false));
  ctl.outputs_open.second = true;
  assert_eq!(save(&mut ctl, vec![]), [json!(["second"])], "removed");
}

#[test]
fn the_look_follows_settings_and_templates() {
  let be = FakeBackend::new();
  let mut ctl = state_with(stream(|screen| {
    screen.template_id = Some("lower-third".into())
  }));
  let look = |ctl: &ControlState| {
    let looks = ctl.output.output_state.screen_overrides.as_ref();
    looks.map(|looks| looks[SECOND_SCREEN_ID].clone())
  };
  ctl.sync_screen_look(&be);
  assert_eq!(look(&ctl).unwrap().template.unwrap().id, "lower-third");
  let rev = ctl.output.output_state.rev;
  ctl.sync_screen_look(&be);
  assert_eq!(ctl.output.output_state.rev, rev, "nothing changed");

  // An edited template shows at once; so does another setting.
  ctl.templates[1].name = "Edited".into();
  ctl.sync_screen_look(&be);
  assert_eq!(look(&ctl).unwrap().template.unwrap().name, "Edited");
  ctl.settings.machine.screens[0].background = Some(ScreenBackground::Black);
  ctl.sync_screen_look(&be);
  assert_eq!(look(&ctl).unwrap().background, Some(None));

  // A recovered session brings an old look along.
  ctl.output.output_state.screen_overrides = None;
  ctl.sync_screen_look(&be);
  assert!(look(&ctl).is_some());

  ctl.settings.machine.screens[0].enabled = false;
  ctl.sync_screen_look(&be);
  assert_eq!(look(&ctl), None);
  assert_eq!(ctl.toasts.toasts.len(), 0);
}

fn clip(url: &str, is_missing: bool) -> MediaItem {
  serde_json::from_value(json!({
    "id": url, "name": url, "kind": "video", "filePath": url, "collections": [], "sizeBytes": 1,
    "codecStatus": "native", "addedAt": "2026-01-01T00:00:00.000Z",
    "mediaUrl": url, "isOutsideMediaFolder": false, "missingOnDisk": is_missing
  }))
  .unwrap()
}

#[test]
fn what_no_longer_exists_counts_as_the_main_output_with_one_warning() {
  let be = FakeBackend::new();
  let media = json!({ "kind": "video", "src": "media://loop.mp4" });
  let mut ctl = state_with(stream(|screen| {
    screen.template_id = Some("gone".into());
    screen.background = Some(ScreenBackground::Media { media });
  }));
  ctl.media_items = vec![clip("media://loop.mp4", true)];
  for _ in 0..3 {
    ctl.sync_screen_look(&be);
  }
  let look = ctl.output.output_state.screen_overrides.as_ref().unwrap()[SECOND_SCREEN_ID].clone();
  assert_eq!((look.template, look.background), (None, None));
  let toasts: Vec<_> = ctl.toasts.toasts.iter().collect();
  assert_eq!(toasts.len(), 1);
  assert_eq!(toasts[0].title, "Livestream looks like the main output");
  let detail = toasts[0].detail.as_deref().unwrap();
  assert_eq!(detail, "Its template and its background no longer exist.");

  // Back again: no warning any more, and a new one when it goes once more.
  ctl.media_items = vec![clip("media://loop.mp4", false)];
  ctl.settings.machine.screens[0].template_id = None;
  ctl.sync_screen_look(&be);
  let looks = ctl.output.output_state.screen_overrides.as_ref().unwrap();
  assert!(looks[SECOND_SCREEN_ID].background.is_some());
  assert_eq!(ctl.toasts.toasts.len(), 1);
  ctl.media_items.clear();
  ctl.sync_screen_look(&be);
  assert_eq!(ctl.toasts.toasts.len(), 2);
  assert_eq!(
    ctl.toasts.toasts[1].detail.as_deref(),
    Some("Its background no longer exists.")
  );
}

#[test]
fn the_display_of_the_second_output_is_saved_with_the_others_left_alone() {
  let be = FakeBackend::new();
  let hall = ScreenSettings::new("output-3", "Hall");
  let mut ctl = state_with(stream(|_| {}));
  ctl.settings.machine.screens.push(hall.clone());
  let chosen = stream(|screen| screen.monitor = Some("d2".into()));
  let machine = MachineSettings {
    screens: vec![chosen.clone(), hall.clone()],
    ..MachineSettings::default()
  };
  be.ok("saveMachineSettings", to_value(machine).unwrap());
  ctl.set_second_display(&be, Some("d2"));
  let sent = be.calls_to("saveMachineSettings");
  assert_eq!(sent, [json!([{ "screens": [chosen, hall] }])]);
  assert_eq!(
    ctl.settings.machine.screens[0].monitor.as_deref(),
    Some("d2")
  );
}

#[test]
fn the_preview_shows_the_second_output_only_while_it_is_on() {
  let mut ctl = state_with(stream(|_| {}));
  assert_eq!(ctl.preview_screen(), "output-1");
  ctl.preview_shows_second = true;
  assert_eq!(ctl.preview_screen(), "output-2");
  ctl.settings.machine.screens[0].enabled = false;
  assert_eq!(ctl.preview_screen(), "output-1");
}

#[test]
fn closing_the_app_names_the_second_output() {
  let mut ctl = state_with(stream(|_| {}));
  ctl.outputs_open.output = true;
  ctl.outputs_open.second = true;
  ctl.request_app_close_prompt();
  let question = ctl.pending_confirm.as_ref().unwrap().description.clone();
  assert!(
    question.starts_with("Audience Output, Livestream are"),
    "{question}"
  );
}
