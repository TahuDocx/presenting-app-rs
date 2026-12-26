#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::group_colors::SectionTypeDef;
use presenting_core::settings::{EmptyBackground, LibrarySettings};
use presenting_core::shortcuts::{
  ShortcutArrowPreset, apply_arrow_preset_to_shortcuts, create_default_shortcuts_config,
};
use presenting_core::types::{BackgroundFit, BackgroundKind, BackgroundSpec};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

#[test]
fn control_shortcuts_load_save() {
  let def = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
  let up = apply_arrow_preset_to_shortcuts(&def, ShortcutArrowPreset::UpDown);
  let def_json = serde_json::to_value(&def).unwrap();
  let up_json = serde_json::to_value(&up).unwrap();

  assert_eq!(up_json["arrowPreset"], "upDown");
  assert_eq!(
    up_json["bindings"]["nextSlide"],
    json!(["Space", "ArrowDown"])
  );
  assert_eq!(up_json["bindings"]["prevSlide"], json!(["ArrowUp"]));
  assert_eq!(up_json["bindings"]["nextGroup"], json!(["ArrowRight"]));
  assert_eq!(up_json["bindings"]["prevGroup"], json!(["ArrowLeft"]));

  let mut ctl = ControlState::new();
  assert_eq!(ctl.shortcuts.arrow_preset, ShortcutArrowPreset::LeftRight);
  assert_eq!(ctl.last_shortcut, "None");
  assert!(!ctl.shortcuts_modal_open);

  let be = FakeBackend::new();
  be.ok("getShortcuts", up_json);
  ctl.load_shortcuts(&be);
  assert_eq!(ctl.shortcuts.arrow_preset, ShortcutArrowPreset::UpDown);
  assert!(ctl.toasts.toasts.is_empty());
  assert_eq!(be.call_names(), vec!["getShortcuts"]);

  let be_load_fail = FakeBackend::new();
  be_load_fail.fail("getShortcuts", "IO_ERROR", "cannot read");
  ctl.shortcuts = def.clone();
  ctl.load_shortcuts(&be_load_fail);
  assert_eq!(ctl.shortcuts, def);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "cannot read");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(be_load_fail.call_names(), vec!["getShortcuts", "logError"]);

  let mut ctl_save = ControlState::new();
  ctl_save.shortcuts = up.clone();
  let be_save = FakeBackend::new();
  be_save.ok("saveShortcuts", def_json);
  ctl_save.save_shortcuts(&be_save, &def);
  assert_eq!(
    ctl_save.shortcuts.arrow_preset,
    ShortcutArrowPreset::LeftRight
  );
  assert_eq!(
    be_save.calls_to("saveShortcuts")[0][0]["arrowPreset"],
    "leftRight"
  );

  let mut ctl_save_fail = ControlState::new();
  let be_save_fail = FakeBackend::new();
  be_save_fail.fail("saveShortcuts", "IO_ERROR", "disk full");
  ctl_save_fail.save_shortcuts(&be_save_fail, &up);
  assert_eq!(
    ctl_save_fail.shortcuts.arrow_preset,
    ShortcutArrowPreset::LeftRight
  );
  assert_eq!(ctl_save_fail.toasts.toasts.len(), 1);
  assert_eq!(ctl_save_fail.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl_save_fail.toasts.toasts[0].title, "disk full");
  assert_eq!(
    ctl_save_fail.toasts.toasts[0].detail.as_deref(),
    Some("[IO_ERROR]")
  );
  assert_eq!(be_save_fail.call_names(), vec!["saveShortcuts", "logError"]);
}

#[test]
fn control_shortcuts_preset_reset() {
  let def = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
  let up = apply_arrow_preset_to_shortcuts(&def, ShortcutArrowPreset::UpDown);
  let def_json = serde_json::to_value(&def).unwrap();
  let up_json = serde_json::to_value(&up).unwrap();

  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  be.ok("saveShortcuts", up_json.clone());
  ctl.set_shortcut_arrow_preset(&be, ShortcutArrowPreset::UpDown);
  assert_eq!(be.calls_to("saveShortcuts"), vec![json!([up_json])]);
  assert_eq!(ctl.shortcuts.arrow_preset, ShortcutArrowPreset::UpDown);

  let be_reset = FakeBackend::new();
  be_reset.ok("resetShortcuts", def_json);
  ctl.shortcuts = up.clone();
  ctl.reset_shortcuts(&be_reset);
  assert_eq!(ctl.shortcuts.arrow_preset, ShortcutArrowPreset::LeftRight);
  assert_eq!(
    be_reset.calls_to("resetShortcuts"),
    vec![json!(["leftRight"])]
  );

  let mut ctl_fail = ControlState::new();
  ctl_fail.shortcuts = up.clone();
  let be_fail = FakeBackend::new();
  be_fail.fail("resetShortcuts", "IO_ERROR", "no reset");
  ctl_fail.reset_shortcuts(&be_fail);
  assert_eq!(ctl_fail.shortcuts, up);
  assert_eq!(ctl_fail.toasts.toasts.len(), 1);
  assert_eq!(ctl_fail.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl_fail.toasts.toasts[0].title, "no reset");
  assert_eq!(
    ctl_fail.toasts.toasts[0].detail.as_deref(),
    Some("[IO_ERROR]")
  );
  assert_eq!(be_fail.call_names(), vec!["resetShortcuts", "logError"]);
}

#[test]
fn control_shortcuts_flags() {
  let mut ctl = ControlState::new();
  assert!(!ctl.shortcuts_modal_open);
  assert_eq!(ctl.last_shortcut, "None");

  ctl.set_shortcuts_modal_open(true);
  assert!(ctl.shortcuts_modal_open);
  ctl.set_shortcuts_modal_open(false);
  assert!(!ctl.shortcuts_modal_open);

  ctl.set_last_shortcut("Ctrl+K");
  assert_eq!(ctl.last_shortcut, "Ctrl+K");
}

#[test]
fn control_shortcuts_section_types() {
  let mut ctl = ControlState::new();
  let initial_ids: Vec<&str> = ctl.section_types.iter().map(|t| t.id.as_str()).collect();
  assert_eq!(
    initial_ids,
    vec![
      "verse",
      "chorus",
      "bridge",
      "pre-chorus",
      "tag",
      "intro",
      "outro",
      "other"
    ]
  );

  let st = json!([
    {"id": "verse", "label": "Verse", "colorToken": "--section-verse"},
    {"id": "x", "label": "Custom", "colorToken": "--section-other", "customColor": "#ff0000"}
  ]);
  let st_defs: Vec<SectionTypeDef> = serde_json::from_value(st.clone()).unwrap();

  let be = FakeBackend::new();
  be.ok("getSectionTypes", st.clone());
  ctl.load_section_types(&be);
  assert_eq!(ctl.section_types, st_defs);
  assert!(ctl.toasts.toasts.is_empty());
  assert_eq!(be.call_names(), vec!["getSectionTypes"]);

  let mut ctl_fail = ControlState::new();
  let be_fail = FakeBackend::new();
  be_fail.fail("getSectionTypes", "IO_ERROR", "no types");
  ctl_fail.load_section_types(&be_fail);
  assert_eq!(ctl_fail.section_types.len(), 8);
  assert_eq!(ctl_fail.toasts.toasts.len(), 1);
  assert_eq!(ctl_fail.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl_fail.toasts.toasts[0].title, "no types");
  assert_eq!(
    ctl_fail.toasts.toasts[0].detail.as_deref(),
    Some("[IO_ERROR]")
  );
  assert_eq!(be_fail.call_names(), vec!["getSectionTypes", "logError"]);

  let mut ctl_save = ControlState::new();
  let be_save = FakeBackend::new();
  be_save.ok("saveSectionTypes", json!([st[1].clone()]));
  ctl_save.save_section_types(&be_save, &st_defs);
  assert_eq!(ctl_save.section_types, vec![st_defs[1].clone()]);
  assert_eq!(be_save.calls_to("saveSectionTypes"), vec![json!([st])]);

  let mut ctl_save_fail = ControlState::new();
  let before = ctl_save_fail.section_types.clone();
  let be_save_fail = FakeBackend::new();
  be_save_fail.fail("saveSectionTypes", "IO_ERROR", "no save");
  ctl_save_fail.save_section_types(&be_save_fail, &st_defs);
  assert_eq!(ctl_save_fail.section_types, before);
  assert_eq!(ctl_save_fail.toasts.toasts.len(), 1);
  assert_eq!(ctl_save_fail.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl_save_fail.toasts.toasts[0].title, "no save");
  assert_eq!(
    ctl_save_fail.toasts.toasts[0].detail.as_deref(),
    Some("[IO_ERROR]")
  );
  assert_eq!(
    be_save_fail.call_names(),
    vec!["saveSectionTypes", "logError"]
  );
}

#[test]
fn control_shortcuts_logo() {
  let mut ctl = ControlState::new();
  ctl.settings.library.empty_background = EmptyBackground::Logo;
  ctl.status_message = "X".to_string();

  let be = FakeBackend::new();
  be.ok(
    "saveLibrarySettings",
    serde_json::to_value(LibrarySettings::default()).unwrap(),
  );

  ctl.set_logo_media(&be, Some("media://local/logo.png"));
  assert_eq!(
    be.calls_to("saveLibrarySettings"),
    vec![json!([{"logoMedia": "media://local/logo.png"}])]
  );
  assert_eq!(
    ctl.settings.library.logo_media.as_deref(),
    Some("media://local/logo.png")
  );
  assert_eq!(ctl.status_message, "Logo media set");
  let image_spec = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "media://local/logo.png".to_string(),
    fit: Some(BackgroundFit::Contain),
    muted: Some(true),
    loop_playback: Some(true),
  };
  assert_eq!(
    ctl.output.output_state.logo_media,
    Some(Some(image_spec.clone()))
  );
  assert_eq!(ctl.output.output_state.empty_background, Some(image_spec));
  assert_eq!(ctl.output.output_state.rev, 2);

  ctl.set_logo_media(&be, None);
  assert_eq!(
    be.calls_to("saveLibrarySettings"),
    vec![
      json!([{"logoMedia": "media://local/logo.png"}]),
      json!([{"logoMedia": null}])
    ]
  );
  assert_eq!(ctl.settings.library.logo_media, None);
  assert_eq!(ctl.status_message, "Logo media cleared");
  assert_eq!(ctl.output.output_state.logo_media, Some(None));
  assert_eq!(ctl.output.output_state.empty_background, None);
  assert_eq!(ctl.output.output_state.rev, 4);

  let mut ctl_fail = ControlState::new();
  ctl_fail.status_message = "X".to_string();
  let be_fail = FakeBackend::new();
  be_fail.fail("saveLibrarySettings", "IO_ERROR", "no logo");
  ctl_fail.set_logo_media(&be_fail, Some("media://local/other.mp4"));
  assert_eq!(ctl_fail.toasts.toasts.len(), 1);
  assert_eq!(ctl_fail.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl_fail.toasts.toasts[0].title, "no logo");
  assert_eq!(
    ctl_fail.toasts.toasts[0].detail.as_deref(),
    Some("[IO_ERROR]")
  );
  assert_eq!(ctl_fail.status_message, "X");
  assert_eq!(ctl_fail.output.output_state.rev, 0);
  assert_eq!(ctl_fail.output.output_state.logo_media, Some(None));
  assert_eq!(
    be_fail.call_names(),
    vec!["saveLibrarySettings", "logError"]
  );

  let mut ctl_black = ControlState::new();
  let be_black = FakeBackend::new();
  be_black.ok(
    "saveLibrarySettings",
    serde_json::to_value(LibrarySettings::default()).unwrap(),
  );
  ctl_black.set_logo_media(&be_black, Some("media://local/clip.mp4"));
  let video_spec = BackgroundSpec {
    kind: BackgroundKind::Video,
    src: "media://local/clip.mp4".to_string(),
    fit: Some(BackgroundFit::Contain),
    muted: Some(true),
    loop_playback: Some(true),
  };
  assert_eq!(
    ctl_black.output.output_state.logo_media,
    Some(Some(video_spec))
  );
  assert_eq!(ctl_black.output.output_state.empty_background, None);
}
