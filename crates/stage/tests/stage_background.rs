//! Background fades; expected opacities printed by Chromium (`tools/node/stage/probe-page.tsx`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::types::{BackgroundKind, BackgroundSpec};
use presenting_stage::background::{BackgroundFade, Cover};

const OPEN: Cover = Cover {
  now: false,
  before: false,
};

fn image(src: &str) -> BackgroundSpec {
  BackgroundSpec {
    kind: BackgroundKind::Image,
    src: src.to_string(),
    fit: None,
    muted: None,
    loop_playback: None,
  }
}

/// Compares the drawn `(src, opacity)` list, bottom first, within 0.001.
fn assert_view(fade: &BackgroundFade, want: &[(&str, f32)]) {
  let got: Vec<(&str, f32)> = fade
    .view()
    .map(|(spec, opacity)| (spec.src.as_str(), opacity))
    .collect();
  let same = got.len() == want.len()
    && got
      .iter()
      .zip(want)
      .all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 0.001);
  assert!(same, "{got:?}, wanted {want:?}");
}

#[test]
fn stage_background_waits_for_the_picture_then_fades_over_the_old_one() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  assert!(!fade.is_animating());
  assert_view(&fade, &[("a", 1.0)]);

  fade.set(Some((1, &image("b"))), 300.0, OPEN);
  fade.advance(1000, false);
  fade.advance(1200, false);
  assert_view(&fade, &[("a", 1.0), ("b", 0.0)]);
  assert!(fade.is_animating());

  fade.advance(1210, true);
  assert_view(&fade, &[("a", 1.0), ("b", 0.0)]);
  fade.advance(1330, true);
  assert_view(&fade, &[("a", 1.0), ("b", 0.5709)]);
  fade.advance(1510, true);
  assert_view(&fade, &[("a", 1.0), ("b", 1.0)]);
  fade.advance(1540, true);
  assert_view(&fade, &[("b", 1.0)]);
  assert!(!fade.is_animating());
}

#[test]
fn stage_background_waits_at_most_500_ms() {
  let mut fade = BackgroundFade::new(None);
  assert_view(&fade, &[]);
  fade.set(Some((1, &image("slow"))), 300.0, OPEN);
  fade.advance(0, false);
  fade.advance(499, false);
  assert_view(&fade, &[("slow", 0.0)]);
  fade.advance(500, false);
  fade.advance(620, false);
  assert_view(&fade, &[("slow", 0.5709)]);
}

#[test]
fn stage_background_third_picture_goes_over_the_second() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  fade.set(Some((1, &image("b"))), 300.0, OPEN);
  fade.advance(0, true);
  fade.advance(120, true);
  fade.set(Some((2, &image("c"))), 300.0, OPEN);
  fade.advance(120, false);
  assert_view(&fade, &[("b", 0.5709), ("c", 0.0)]);
  // The second picture finishes its own fade below the third.
  fade.advance(300, false);
  assert_view(&fade, &[("b", 1.0), ("c", 0.0)]);
}

#[test]
fn stage_background_drops_a_picture_that_was_never_visible() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  fade.set(Some((1, &image("b"))), 300.0, OPEN);
  fade.advance(0, false);
  fade.set(Some((2, &image("c"))), 300.0, OPEN);
  assert_view(&fade, &[("a", 1.0), ("c", 0.0)]);
}

#[test]
fn stage_background_fades_out_and_turns_back() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  fade.set(None, 300.0, OPEN);
  assert_view(&fade, &[("a", 1.0)]);
  fade.advance(0, true);
  fade.advance(120, true);
  assert_view(&fade, &[("a", 0.4291)]);

  // A new picture arrives: the old one goes back to opaque in 300 * 0.5709 = 171 ms.
  fade.set(Some((1, &image("b"))), 300.0, OPEN);
  fade.advance(120, false);
  assert_view(&fade, &[("a", 0.4291), ("b", 0.0)]);
  fade.advance(292, false);
  assert_view(&fade, &[("a", 1.0), ("b", 0.0)]);
}

#[test]
fn stage_background_clears_while_fading_in() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  fade.set(Some((1, &image("b"))), 300.0, OPEN);
  fade.advance(0, true);
  fade.advance(120, true);
  fade.set(None, 300.0, OPEN);
  fade.advance(120, true);
  assert_view(&fade, &[("b", 0.5709)]);
  fade.advance(292, true);
  assert_view(&fade, &[("b", 0.0)]);
  fade.advance(450, true);
  assert_view(&fade, &[]);
  assert!(!fade.is_animating());
}

#[test]
fn stage_background_holds_under_a_cover_and_returns_at_once() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  let covering = Cover {
    now: true,
    before: false,
  };
  fade.set(None, 300.0, covering);
  fade.advance(0, true);
  fade.advance(299, true);
  assert_view(&fade, &[("a", 1.0)]);
  fade.advance(330, true);
  assert_view(&fade, &[]);

  let uncovered = Cover {
    now: false,
    before: true,
  };
  fade.set(Some((0, &image("a"))), 300.0, uncovered);
  assert_view(&fade, &[("a", 1.0)]);
  fade.advance(400, false);
  assert_view(&fade, &[("a", 1.0)]);
}

#[test]
fn stage_background_without_a_duration_is_instant() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  fade.set(Some((1, &image("b"))), 0.0, OPEN);
  assert_view(&fade, &[("b", 1.0)]);
  assert!(!fade.is_animating());
  fade.set(None, 0.0, OPEN);
  assert_view(&fade, &[]);
}

#[test]
fn stage_background_same_key_takes_new_settings_without_a_fade() {
  let mut fade = BackgroundFade::new(Some((0, &image("a"))));
  let looping = BackgroundSpec {
    loop_playback: Some(true),
    ..image("a")
  };
  fade.set(Some((0, &looping)), 300.0, OPEN);
  assert!(!fade.is_animating());
  assert_eq!(fade.view().next().unwrap().0.loop_playback, Some(true));
}
