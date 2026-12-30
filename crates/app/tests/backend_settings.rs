//! `AppBackend` settings, section types, shortcuts and output mirror.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::messages::SavedMessage;
use presenting_core::ports::messages::MessagesPort;
use presenting_core::ports::output::OutputPort;
use presenting_core::ports::settings::SettingsPort;
use presenting_core::shortcuts::ShortcutArrowPreset;
use presenting_core::types::BackgroundPriority;
use serde_json::json;
use support::{Fixture, assert_locked};

#[test]
fn appsettings_library_defaults_reach_the_output() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  assert_eq!(be.get_output_state().unwrap().rev, 0);

  be.save_library_settings(&json!({ "accent": "#112233" }))
    .unwrap();
  assert_eq!(be.get_settings().unwrap().library.accent, "#112233");
  assert_eq!(be.get_output_state().unwrap().rev, 0);

  be.save_library_settings(&json!({ "backgroundPriority": "media" }))
    .unwrap();
  let output = be.get_output_state().unwrap();
  assert_eq!(output.rev, 1);
  assert_eq!(output.background_priority, BackgroundPriority::Media);

  let logo = json!({ "logoMedia": "C:/logo.png", "emptyBackground": { "mode": "logo" } });
  be.save_library_settings(&logo).unwrap();
  let output = be.get_output_state().unwrap();
  assert_eq!(output.rev, 2);
  assert_eq!(output.empty_background.unwrap().src, "C:/logo.png");
}

#[test]
fn appsettings_machine_patch_and_output_mirror() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let machine = be
    .save_machine_settings(&json!({ "safeAreaPct": 7 }))
    .unwrap();
  assert!((machine.safe_area_pct - 7.0).abs() < f64::EPSILON);
  assert!(
    be.save_machine_settings(&json!({ "safeAreaPct": 99 }))
      .is_err()
  );
  assert_eq!(be.get_settings().unwrap().machine, machine);

  let mut output = be.get_output_state().unwrap();
  output.rev = 41;
  assert_eq!(be.broadcast_output(&output).unwrap(), output);
  assert_eq!(be.get_output_state().unwrap(), output);
}

#[test]
fn appsettings_section_types_and_shortcuts() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let types = be.get_section_types().unwrap();
  assert_eq!(be.save_section_types(&types).unwrap(), types);
  let up_down = be
    .reset_shortcuts(Some(ShortcutArrowPreset::UpDown))
    .unwrap();
  assert_eq!(be.get_shortcuts().unwrap(), up_down);
  let left_right = be.reset_shortcuts(None).unwrap();
  assert_ne!(left_right, up_down);
  assert_eq!(be.save_shortcuts(&up_down).unwrap(), up_down);
  assert_eq!(be.list_messages().unwrap(), []);
  let messages = vec![SavedMessage::new("msg-1")];
  assert_eq!(be.save_messages(&messages).unwrap(), messages);
  assert_eq!(be.list_messages().unwrap(), messages);
}

#[test]
fn appsettings_locked_library_refuses_library_writes() {
  let fx = Fixture::locked();
  let be = &*fx.backend;
  assert_locked(be.save_library_settings(&json!({ "accent": "#112233" })));
  assert_locked(be.save_section_types(&[]));
  assert_locked(be.save_messages(&[]));
  assert_locked(be.save_shortcuts(&be.get_shortcuts().unwrap()));
  assert_locked(be.reset_shortcuts(None));
  be.save_machine_settings(&json!({ "safeAreaPct": 7 }))
    .unwrap();
}
