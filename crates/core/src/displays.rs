//! displays -- Output display selection, windowed 16:9 bounds, and session close guard.
//! Layer: core  Rank: 0 (pure logic; no fs, db, gpu, or ui deps)
//! Invariant: `pick_output_display` never returns a primary display; windowed bounds stay inside `work_area`.

use serde::{Deserialize, Serialize};

/// Axis-aligned rectangle in logical screen pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenRect {
  /// Left edge coordinate.
  pub x: i32,
  /// Top edge coordinate.
  pub y: i32,
  /// Rectangle width in pixels.
  pub width: i32,
  /// Rectangle height in pixels.
  pub height: i32,
}

/// A connected display as reported by the platform windowing layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
  /// Stable display identifier string.
  pub id: String,
  /// Human-readable display label.
  pub label: String,
  /// Full display bounds in logical pixels.
  pub bounds: ScreenRect,
  /// Usable work area excluding OS panels/taskbars.
  pub work_area: ScreenRect,
  /// True when this is the OS primary display.
  pub is_primary: bool,
}

const WINDOWED_MAX_WIDTH: i32 = 960;
const WINDOWED_WORK_AREA_SHARE: f64 = 0.6;

fn js_round(value: f64) -> i32 {
  (value + 0.5).floor() as i32
}

/// Pick the display for a fullscreen audience output.
///
/// Uses `output_monitor` when connected (returning `None` if it is primary),
/// otherwise returns the first non-primary display whose `id` is not in `excluded_ids`.
#[must_use]
pub fn pick_output_display<'a>(
  displays: &'a [DisplayInfo],
  output_monitor: Option<&str>,
  excluded_ids: &[&str],
) -> Option<&'a DisplayInfo> {
  let chosen = output_monitor.and_then(|id| displays.iter().find(|item| item.id == id));
  if let Some(display) = chosen {
    return if display.is_primary {
      None
    } else {
      Some(display)
    };
  }
  displays
    .iter()
    .find(|item| !item.is_primary && !excluded_ids.contains(&item.id.as_str()))
}

/// Centered 16:9 bounds for a windowed secondary display, capped at 960 px wide and 60% of `work_area`.
///
/// Applies `offset_px` to cascade multiple windowed displays while clamping inside `work_area`.
#[must_use]
pub fn compute_windowed_output_bounds(work_area: ScreenRect, offset_px: i32) -> ScreenRect {
  let width = WINDOWED_MAX_WIDTH.min(js_round(
    f64::from(work_area.width) * WINDOWED_WORK_AREA_SHARE,
  ));
  let height = js_round((f64::from(width) * 9.0) / 16.0);
  let centered_x = work_area.x + js_round(f64::from(work_area.width - width) / 2.0);
  let centered_y = work_area.y + js_round(f64::from(work_area.height - height) / 2.0);
  let max_x = work_area.x + 0.max(work_area.width - width);
  let max_y = work_area.y + 0.max(work_area.height - height);
  ScreenRect {
    x: max_x.min(work_area.x.max(centered_x + offset_px)),
    y: max_y.min(work_area.y.max(centered_y + offset_px)),
    width,
    height,
  }
}

/// Action to take when the Control window receives a close request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCloseAction {
  /// Block the close and prompt the user to confirm.
  Prompt,
  /// Allow the window to close immediately.
  Allow,
}

/// Tracks expected vs unexpected session exits for the Control window close flow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CloseGuard {
  expected_close: bool,
  programmatic_quit: bool,
  unexpected_exit: bool,
}

impl CloseGuard {
  /// Decide whether a Control window close event should prompt the user or proceed immediately.
  #[must_use]
  pub fn handle_window_close(&self, renderer_alive: bool) -> WindowCloseAction {
    if self.expected_close || self.programmatic_quit || self.unexpected_exit || !renderer_alive {
      WindowCloseAction::Allow
    } else {
      WindowCloseAction::Prompt
    }
  }

  /// Record that the user explicitly confirmed closing via the in-app prompt.
  pub fn confirm_expected_close(&mut self) {
    self.expected_close = true;
  }

  /// Allow programmatic quit to close windows without marking an expected close.
  pub fn mark_programmatic_quit(&mut self) {
    self.programmatic_quit = true;
  }

  /// Record an unexpected termination (OS shutdown, crash, signal) so recovery is preserved.
  pub fn mark_unexpected_exit(&mut self) {
    self.unexpected_exit = true;
  }

  /// True only when the user explicitly confirmed closing via the prompt.
  #[must_use]
  pub fn is_expected_close(&self) -> bool {
    self.expected_close
  }

  /// True when session recovery data should be deleted on exit (expected close only).
  #[must_use]
  pub fn should_clear_recovery_on_exit(&self) -> bool {
    self.expected_close
  }

  /// True when auto close-backup should run on exit (expected close only).
  #[must_use]
  pub fn should_run_auto_backup_on_exit(&self) -> bool {
    self.expected_close
  }

  /// True when late recovery saves must be ignored because an expected close is underway.
  #[must_use]
  pub fn should_ignore_recovery_save(&self) -> bool {
    self.expected_close
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn display(id: &str, is_primary: bool, x: i32) -> DisplayInfo {
    let bounds = ScreenRect {
      x,
      y: 0,
      width: 1920,
      height: 1080,
    };
    DisplayInfo {
      id: id.to_string(),
      label: format!("Display {id}"),
      bounds,
      work_area: ScreenRect {
        height: 1040,
        ..bounds
      },
      is_primary,
    }
  }

  #[test]
  fn display_pick_cases() {
    let primary = display("1", true, 0);
    let projector = display("2", false, 1920);
    let stream = display("3", false, 3840);
    let all = [primary.clone(), projector.clone(), stream];
    let two = [primary.clone(), projector];
    let one = [primary];

    assert_eq!(
      pick_output_display(&all, None, &[]).map(|d| d.id.as_str()),
      Some("2")
    );
    assert_eq!(
      pick_output_display(&all, Some("3"), &[]).map(|d| d.id.as_str()),
      Some("3")
    );
    assert_eq!(
      pick_output_display(&two, Some("3"), &[]).map(|d| d.id.as_str()),
      Some("2")
    );
    assert_eq!(
      pick_output_display(&one, None, &[]).map(|d| d.id.as_str()),
      None
    );
    assert_eq!(
      pick_output_display(&two, Some("1"), &[]).map(|d| d.id.as_str()),
      None
    );
    assert_eq!(
      pick_output_display(&all, None, &["2"]).map(|d| d.id.as_str()),
      Some("3")
    );
    assert_eq!(
      pick_output_display(&two, None, &["2"]).map(|d| d.id.as_str()),
      None
    );
    assert_eq!(
      pick_output_display(&all, None, &["2", "3"]).map(|d| d.id.as_str()),
      None
    );
    assert_eq!(
      pick_output_display(&all, Some("2"), &["2"]).map(|d| d.id.as_str()),
      Some("2")
    );
  }

  #[test]
  fn display_windowed_bounds() {
    let large = ScreenRect {
      x: 0,
      y: 0,
      width: 1920,
      height: 1040,
    };
    assert_eq!(
      compute_windowed_output_bounds(large, 0),
      ScreenRect {
        x: 480,
        y: 250,
        width: 960,
        height: 540,
      }
    );
    assert_eq!(
      compute_windowed_output_bounds(large, 36),
      ScreenRect {
        x: 516,
        y: 286,
        width: 960,
        height: 540,
      }
    );
    let small = ScreenRect {
      x: 100,
      y: 20,
      width: 1000,
      height: 600,
    };
    assert_eq!(
      compute_windowed_output_bounds(small, 0),
      ScreenRect {
        x: 300,
        y: 151,
        width: 600,
        height: 338,
      }
    );
    assert_eq!(
      compute_windowed_output_bounds(large, 5000),
      ScreenRect {
        x: 960,
        y: 500,
        width: 960,
        height: 540,
      }
    );
  }

  #[test]
  fn display_close_guard_confirm() {
    let mut guard = CloseGuard::default();

    assert!(!guard.is_expected_close());
    assert!(!guard.should_clear_recovery_on_exit());
    assert!(!guard.should_run_auto_backup_on_exit());
    assert!(!guard.should_ignore_recovery_save());

    assert_eq!(guard.handle_window_close(true), WindowCloseAction::Prompt);
    assert!(!guard.is_expected_close());

    guard.confirm_expected_close();
    assert_eq!(guard.handle_window_close(true), WindowCloseAction::Allow);
    assert!(guard.is_expected_close());
    assert!(guard.should_clear_recovery_on_exit());
    assert!(guard.should_run_auto_backup_on_exit());
    assert!(guard.should_ignore_recovery_save());
  }

  #[test]
  fn display_close_guard_crash_and_os() {
    let crashed_guard = CloseGuard::default();
    assert_eq!(
      crashed_guard.handle_window_close(false),
      WindowCloseAction::Allow
    );
    assert!(!crashed_guard.is_expected_close());
    assert!(!crashed_guard.should_clear_recovery_on_exit());
    assert!(!crashed_guard.should_run_auto_backup_on_exit());

    let mut os_shutdown_guard = CloseGuard::default();
    os_shutdown_guard.mark_unexpected_exit();
    assert_eq!(
      os_shutdown_guard.handle_window_close(true),
      WindowCloseAction::Allow
    );
    assert!(!os_shutdown_guard.is_expected_close());
    assert!(!os_shutdown_guard.should_clear_recovery_on_exit());
  }

  #[test]
  fn display_close_guard_programmatic() {
    let mut guard = CloseGuard::default();
    guard.mark_programmatic_quit();
    assert_eq!(guard.handle_window_close(true), WindowCloseAction::Allow);
    assert!(!guard.is_expected_close());
    assert!(!guard.should_clear_recovery_on_exit());

    let mut confirmed_guard = CloseGuard::default();
    confirmed_guard.confirm_expected_close();
    confirmed_guard.mark_programmatic_quit();
    confirmed_guard.mark_unexpected_exit();
    assert!(confirmed_guard.is_expected_close());
    assert!(confirmed_guard.should_clear_recovery_on_exit());
  }

  #[test]
  fn display_info_serializes_camel_case() {
    let value = serde_json::to_value(display("1", true, 0)).unwrap();
    let obj = value.as_object().unwrap();
    assert!(obj.contains_key("workArea"));
    assert!(obj.contains_key("isPrimary"));
  }
}
