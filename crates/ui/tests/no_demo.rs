//! The demo content of the UI-only milestone is gone from the window sources.

const BIND: &str = include_str!("../src/bind/mod.rs");
const CONTROL: &str = include_str!("../src/control.rs");
const WINDOW: &str = include_str!("../ui/control_window.slint");
const BIN: &str = include_str!("../ui/panels/bottom_bin.slint");
const DATA: &str = include_str!("../src/mock_data.rs");
const TIMERS: &str = include_str!("../ui/panels/bin_timers.slint");

#[test]
fn no_demo_data_without_a_user_is_left() {
  for name in [
    "build_menubar_menus",
    "build_arrangement_chips",
    "build_section_rows",
    "build_demo_songs",
    "build_demo_decks",
    "build_demo_media",
  ] {
    assert!(!DATA.contains(name), "mock_data.rs still has {name}");
  }
  assert!(!TIMERS.contains("timer-renamed"), "bin_timers.slint");
}

#[test]
fn no_demo_slint_timer_callback_is_left() {
  assert!(!WINDOW.contains("timer-renamed"), "control_window.slint");
  assert!(!BIN.contains("timer-renamed"), "bottom_bin.slint");
  assert!(!BIN.contains("header-timer-running"), "bottom_bin.slint");
}

#[test]
fn no_demo_rust_hooks_are_left() {
  for word in ["show_mock_panels", "mock_data", "card 228"] {
    assert!(!BIND.contains(word), "bind/mod.rs still has {word}");
  }
  for word in ["set_timer_names", "mock_data"] {
    assert!(!CONTROL.contains(word), "control.rs still has {word}");
  }
}
