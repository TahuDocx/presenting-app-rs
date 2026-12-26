//! Cross-dissolve of one layer; expected opacities printed by Chromium (`tools/node/stage/probe-page.tsx`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_stage::dissolve::{Dissolve, DissolveOptions, Ramp, ease_out};

const PLAIN: DissolveOptions = DissolveOptions {
  hold: false,
  instant: false,
};

/// Compares `(outgoing payload, outgoing opacity, active opacity)` within 0.001.
fn assert_view(layer: &Dissolve<&'static str>, outgoing: Option<(&str, f32)>, active: Option<f32>) {
  let view = layer.view();
  let near = |a: f32, b: f32| (a - b).abs() < 0.001;
  let same_out = match (view.outgoing, outgoing) {
    (Some((name, opacity)), Some((want, value))) => *name == want && near(opacity, value),
    (None, None) => true,
    _ => false,
  };
  let same_in = match (view.active, active) {
    (Some(opacity), Some(value)) => near(opacity, value),
    (None, None) => true,
    _ => false,
  };
  assert!(
    same_out && same_in,
    "{view:?}, wanted {outgoing:?} {active:?}"
  );
}

#[test]
fn stage_dissolve_eases_like_chromium() {
  for (at, want) in [
    (0.0, 0.0),
    (30.0, 0.160_572),
    (75.0, 0.378_138),
    (100.0, 0.488_349),
    (120.0, 0.570_88),
    (150.0, 0.684_643),
    (180.0, 0.785_139),
    (225.0, 0.906_535),
    (270.0, 0.982_973),
    (300.0, 1.0),
  ] {
    let got = ease_out(at / 300.0);
    assert!((got - want).abs() < 0.0001, "{at} ms: {got}, wanted {want}");
  }
}

#[test]
fn stage_dissolve_ramp_turns_back_in_less_time() {
  let mut ramp = Ramp::between(0.0, 1.0, 300.0);
  ramp.advance(1000);
  assert_eq!(ramp.value(), 0.0);
  ramp.advance(1120);
  assert!((ramp.value() - 0.5709).abs() < 0.001);
  // Back to 0 takes 300 * 0.5709 = 171 ms, counted from the next advance.
  ramp.retarget(0.0, 300.0);
  ramp.advance(1200);
  assert!((ramp.value() - 0.5709).abs() < 0.001);
  ramp.advance(1370);
  assert!(!ramp.is_done());
  ramp.advance(1372);
  assert!(ramp.is_done());
  assert_eq!(ramp.value(), 0.0);
}

#[test]
fn stage_dissolve_fades_both_slides_together() {
  let mut layer = Dissolve::new(Some(1), &"one");
  assert!(!layer.is_animating());
  assert_view(&layer, None, Some(1.0));

  layer.set(Some(1), &"same key", 300.0, PLAIN);
  assert!(!layer.is_animating());

  layer.set(Some(2), &"two", 300.0, PLAIN);
  assert!(layer.is_animating());
  assert_view(&layer, Some(("one", 1.0)), Some(0.0));
  layer.advance(5000);
  assert_view(&layer, Some(("one", 1.0)), Some(0.0));
  layer.advance(5120);
  assert_view(&layer, Some(("one", 0.4291)), Some(0.5709));
  layer.advance(5300);
  assert_view(&layer, Some(("one", 0.0)), Some(1.0));
  assert!(layer.is_animating());
  layer.advance(5330);
  assert_view(&layer, None, Some(1.0));
  assert!(!layer.is_animating());
}

#[test]
fn stage_dissolve_third_slide_restarts_from_the_second() {
  let mut layer = Dissolve::new(Some(1), &"one");
  layer.set(Some(2), &"two", 300.0, PLAIN);
  layer.advance(0);
  layer.advance(120);
  layer.set(Some(3), &"three", 300.0, PLAIN);
  assert_view(&layer, Some(("two", 1.0)), Some(0.0));
  layer.advance(200);
  layer.advance(320);
  assert_view(&layer, Some(("two", 0.4291)), Some(0.5709));
}

#[test]
fn stage_dissolve_clears_and_shows_the_next_slide() {
  let mut layer = Dissolve::new(Some(1), &"one");
  layer.set(None, &"", 300.0, PLAIN);
  layer.advance(0);
  layer.advance(120);
  assert_view(&layer, Some(("one", 0.4291)), None);

  // The old slide keeps fading out; it never gets brighter again.
  layer.set(Some(2), &"two", 300.0, PLAIN);
  layer.advance(120);
  assert_view(&layer, Some(("one", 0.4291)), Some(0.0));
  layer.advance(300);
  assert_view(&layer, Some(("one", 0.0)), Some(0.7851));
  layer.advance(450);
  assert_view(&layer, None, Some(1.0));
  assert!(!layer.is_animating());

  // Nothing to nothing changes nothing.
  layer.set(None, &"", 300.0, PLAIN);
  layer.advance(1000);
  layer.advance(1330);
  layer.set(None, &"", 300.0, PLAIN);
  assert!(!layer.is_animating());
  assert_view(&layer, None, None);
}

#[test]
fn stage_dissolve_holds_under_a_cover_and_returns_at_once() {
  let mut layer = Dissolve::new(Some(1), &"one");
  let hold = DissolveOptions {
    hold: true,
    instant: false,
  };
  layer.set(None, &"", 300.0, hold);
  layer.advance(0);
  layer.advance(299);
  assert_view(&layer, Some(("one", 1.0)), None);
  layer.advance(330);
  assert_view(&layer, None, None);

  let instant = DissolveOptions {
    hold: false,
    instant: true,
  };
  layer.set(Some(2), &"two", 300.0, instant);
  assert_view(&layer, None, Some(1.0));
  assert!(!layer.is_animating());
}

#[test]
fn stage_dissolve_without_a_duration_is_instant() {
  let mut layer = Dissolve::new(Some(1), &"one");
  layer.set(Some(2), &"two", 0.0, PLAIN);
  assert_view(&layer, None, Some(1.0));
  assert!(!layer.is_animating());
}
