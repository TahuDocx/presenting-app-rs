#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::settings::MachineSettings;
use presenting_core::workspace::{WindowKind, WindowsOpenPatch, WindowsOpenState};
use presenting_ui::state::control::ControlState;
use serde_json::{json, to_value};
use support::FakeBackend;

#[test]
fn control_windows_toggle() {
  let be = FakeBackend::new();
  be.ok("toggleWindow", json!({ "output": true }));
  be.ok("toggleWindow", json!({ "stage": true, "confidence": true }));
  be.ok("toggleWindow", json!({ "output": false }));

  let mut ctl = ControlState::new();
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: false,
      stage: false,
      confidence: false,
      ..WindowsOpenState::default()
    }
  );

  ctl.toggle_output_window(&be, WindowKind::Output);
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: true,
      stage: false,
      confidence: false,
      ..WindowsOpenState::default()
    }
  );

  ctl.toggle_output_window(&be, WindowKind::Stage);
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: true,
      stage: true,
      confidence: true,
      ..WindowsOpenState::default()
    }
  );

  ctl.toggle_output_window(&be, WindowKind::Output);
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: false,
      stage: true,
      confidence: true,
      ..WindowsOpenState::default()
    }
  );

  assert_eq!(
    be.calls_to("toggleWindow"),
    vec![json!(["output"]), json!(["stage"]), json!(["output"])]
  );
}

#[test]
fn control_windows_toggle_fail() {
  let mut ctl = ControlState::new();
  let cases = [
    (WindowKind::Output, "Failed to toggle the Output window"),
    (WindowKind::Stage, "Failed to toggle the Stage window"),
    (
      WindowKind::Confidence,
      "Failed to toggle the Confidence window",
    ),
  ];

  for (kind, expected_title) in cases {
    let be = FakeBackend::new();
    be.fail("toggleWindow", "INTERNAL", "");

    ctl.toggle_output_window(&be, kind);
    assert_eq!(
      ctl.outputs_open,
      WindowsOpenState {
        output: false,
        stage: false,
        confidence: false,
        ..WindowsOpenState::default()
      }
    );
    assert_eq!(ctl.toasts.toasts.len(), 1);
    assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
    assert_eq!(ctl.toasts.toasts[0].title, expected_title);
    ctl.toasts.clear_toasts();
  }

  let be = FakeBackend::new();
  be.fail("toggleWindow", "INTERNAL", "no window");
  ctl.toggle_output_window(&be, WindowKind::Output);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "no window");
}

#[test]
fn control_windows_handle_state() {
  let mut ctl = ControlState::new();
  ctl.outputs_open = WindowsOpenState {
    output: false,
    stage: true,
    confidence: true,
    ..WindowsOpenState::default()
  };

  ctl.handle_windows_state(WindowsOpenPatch::default());
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: false,
      stage: true,
      confidence: true,
      ..WindowsOpenState::default()
    }
  );

  ctl.handle_windows_state(WindowsOpenPatch {
    confidence: Some(false),
    ..WindowsOpenPatch::default()
  });
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: false,
      stage: true,
      confidence: false,
      ..WindowsOpenState::default()
    }
  );

  ctl.handle_windows_state(WindowsOpenPatch {
    output: Some(false),
    stage: Some(false),
    confidence: None,
    ..WindowsOpenPatch::default()
  });
  assert_eq!(
    ctl.outputs_open,
    WindowsOpenState {
      output: false,
      stage: false,
      confidence: false,
      ..WindowsOpenState::default()
    }
  );
}

#[test]
fn control_windows_displays() {
  let be = FakeBackend::new();
  be.ok(
    "setOutputDisplay",
    to_value(MachineSettings {
      output_monitor: Some("d2".into()),
      ..MachineSettings::default()
    })
    .unwrap(),
  );
  be.ok(
    "setStageDisplay",
    to_value(MachineSettings {
      stage_monitor: Some("d3".into()),
      ..MachineSettings::default()
    })
    .unwrap(),
  );
  be.ok(
    "setConfidenceDisplay",
    to_value(MachineSettings {
      confidence_monitor: Some("d4".into()),
      ..MachineSettings::default()
    })
    .unwrap(),
  );

  let mut ctl = ControlState::new();
  ctl.set_output_display(&be, Some("d2"));
  assert_eq!(ctl.settings.machine.output_monitor.as_deref(), Some("d2"));
  assert_eq!(be.calls_to("setOutputDisplay"), vec![json!(["d2"])]);

  ctl.set_stage_display(&be, Some("d3"));
  assert_eq!(ctl.settings.machine.stage_monitor.as_deref(), Some("d3"));
  assert_eq!(be.calls_to("setStageDisplay"), vec![json!(["d3"])]);

  ctl.set_confidence_display(&be, None);
  assert_eq!(
    ctl.settings.machine.confidence_monitor.as_deref(),
    Some("d4")
  );
  assert_eq!(be.calls_to("setConfidenceDisplay"), vec![json!([null])]);
}

#[test]
fn control_windows_displays_fail() {
  let mut ctl = ControlState::new();
  let initial_machine = ctl.settings.machine.clone();

  let be_output = FakeBackend::new();
  be_output.fail("setOutputDisplay", "INTERNAL", "");
  ctl.set_output_display(&be_output, Some("d2"));
  assert_eq!(ctl.settings.machine, initial_machine);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "Failed to set the Output display"
  );
  ctl.toasts.clear_toasts();

  let be_stage = FakeBackend::new();
  be_stage.fail("setStageDisplay", "INTERNAL", "");
  ctl.set_stage_display(&be_stage, Some("d3"));
  assert_eq!(ctl.settings.machine, initial_machine);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "Failed to set the Stage display"
  );
  ctl.toasts.clear_toasts();

  let be_confidence = FakeBackend::new();
  be_confidence.fail("setConfidenceDisplay", "INTERNAL", "");
  ctl.set_confidence_display(&be_confidence, Some("d4"));
  assert_eq!(ctl.settings.machine, initial_machine);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "Failed to set the Confidence display"
  );
}
