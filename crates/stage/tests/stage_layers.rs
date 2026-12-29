//! Visible layers per state; expected rows printed by React's OutputView (`tools/node/stage/probe-page.tsx`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::output_diff::diff_output_state;
use presenting_core::types::{
  BackgroundKind, BackgroundPriority, BackgroundSpec, InitialOutputMode, LayoutElement,
  LayoutElementType, OutputState, ShowState, SlideContent, TextStyle, TickerMode, TickerPosition,
  TickerState, TransitionKind, VideoPlaybackState, VideoPlaybackStatus,
  create_initial_output_state,
};
use presenting_stage::layers::{
  LayerKeys, fade_duration_ms, foreground_elements, is_covered, plan_layers, safe_area,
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

/// Text element `id`, or a slide-owned background when `src` is given.
fn element(id: &str, z: f64, src: Option<&str>) -> LayoutElement {
  LayoutElement {
    id: id.to_string(),
    element_type: if src.is_some() {
      LayoutElementType::Shape
    } else {
      LayoutElementType::Content
    },
    x: 0.0,
    y: 0.0,
    w: 1.0,
    h: 1.0,
    z,
    rotation: None,
    opacity: None,
    fill: None,
    stroke: None,
    shadow: None,
    radius: None,
    src: src.map(str::to_string),
    is_background: src.map(|_| true),
    locked: None,
    hidden: None,
    style: TextStyle::default(),
    text: None,
  }
}

/// A live slide: played background, two texts, one hidden text, two slide backgrounds, a message.
fn live() -> OutputState {
  let hidden = LayoutElement {
    hidden: Some(true),
    ..element("off", 2.0, None)
  };
  OutputState {
    background: Some(image("played")),
    content: SlideContent {
      id: "s".to_string(),
      lines: vec!["x".to_string()],
      elements: Some(vec![
        element("fg", 3.0, None),
        element("low", 1.0, None),
        hidden,
        element("sb2", 1.0, Some("b")),
        element("sb1", 0.0, Some("a")),
      ]),
      ..SlideContent::default()
    },
    message: Some(TickerState {
      text: "m".to_string(),
      position: TickerPosition::Bottom,
      mode: TickerMode::Static,
      speed_px_per_sec: None,
      visible: true,
    }),
    ..create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0)
  }
}

fn video() -> Option<Option<VideoPlaybackState>> {
  Some(Some(VideoPlaybackState {
    src: "v.mp4".to_string(),
    status: VideoPlaybackStatus::Playing,
    position_sec: 0.0,
    sent_at: 0.0,
    duration_sec: 5.0,
    loop_playback: false,
    volume: 1.0,
    muted: false,
    seek_rev: 0,
  }))
}

/// `background | slide backgrounds | the other layers that show`.
fn row(state: &OutputState, is_thumbnail: bool) -> String {
  let plan = plan_layers(state, is_thumbnail);
  let slide: Vec<&str> = plan
    .slide_backgrounds
    .iter()
    .map(|el| el.id.as_str())
    .collect();
  let others: Vec<&str> = [
    (plan.video, "video"),
    (plan.content, "content"),
    (plan.message, "message"),
    (plan.overlays, "overlays"),
    (plan.logo, "logo"),
    (plan.black, "black"),
  ]
  .into_iter()
  .filter_map(|(shows, name)| shows.then_some(name))
  .collect();
  let background = plan.background.map_or("-", |spec| spec.src.as_str());
  format!("{background} | {} | {}", slide.join(" "), others.join(" "))
}

/// Checks the row of `live()` after `change`.
fn check(change: impl FnOnce(&mut OutputState), want: &str) {
  let mut state = live();
  change(&mut state);
  assert_eq!(row(&state, false), want);
}

const IDLE_LOGO: Option<Option<InitialOutputMode>> = Some(Some(InitialOutputMode::Logo));

#[test]
fn stage_layers_follow_the_show_state() {
  check(|_| {}, "played | sb1 sb2 | content message overlays");
  check(
    |s| s.show_state = ShowState::Clear,
    "played | sb1 sb2 | message overlays",
  );
  check(|s| s.show_state = ShowState::Black, "- |  | black");
  // Timers lie above the logo (D38).
  check(|s| s.show_state = ShowState::Logo, "- |  | overlays logo");
  check(
    |s| {
      s.show_state = ShowState::Logo;
      s.cleared.overlay = true;
    },
    "- |  | logo",
  );
}

#[test]
fn stage_layers_idle_logo_only_covers_program() {
  check(|s| s.idle_output = IDLE_LOGO, "- |  | overlays logo");
  check(
    |s| {
      s.idle_output = IDLE_LOGO;
      s.show_state = ShowState::Clear;
    },
    "played | sb1 sb2 | message overlays",
  );
  check(
    |s| {
      s.idle_output = IDLE_LOGO;
      s.show_state = ShowState::Black;
    },
    "- |  | black",
  );
  check(
    |s| s.idle_output = Some(Some(InitialOutputMode::Black)),
    "played | sb1 sb2 | content message overlays",
  );
  let thumbnail = OutputState {
    idle_output: IDLE_LOGO,
    ..live()
  };
  assert_eq!(
    row(&thumbnail, true),
    "played | sb1 sb2 | content message overlays"
  );
}

#[test]
fn stage_layers_video_replaces_background_and_slide() {
  check(
    |s| s.video_playback = video(),
    "- |  | video message overlays",
  );
  check(
    |s| {
      s.video_playback = video();
      s.show_state = ShowState::Clear;
    },
    "- |  | video message overlays",
  );
  check(
    |s| {
      s.video_playback = video();
      s.show_state = ShowState::Black;
    },
    "- |  | video black",
  );
  check(
    |s| {
      s.video_playback = video();
      s.idle_output = IDLE_LOGO;
    },
    "- |  | overlays logo",
  );
  check(
    |s| s.video_playback = Some(None),
    "played | sb1 sb2 | content message overlays",
  );
}

#[test]
fn stage_layers_follow_the_clear_flags() {
  check(
    |s| s.cleared.bg = true,
    "played |  | content message overlays",
  );
  check(|s| s.cleared.content = true, "played |  | message overlays");
  check(
    |s| s.cleared.message = true,
    "played | sb1 sb2 | content overlays",
  );
  check(
    |s| s.cleared.overlay = true,
    "played | sb1 sb2 | content message",
  );
}

#[test]
fn stage_layers_pick_the_background() {
  let media = BackgroundPriority::Media;
  check(
    |s| s.background_priority = media,
    "played |  | content message overlays",
  );
  check(
    |s| {
      s.background_priority = media;
      s.background = None;
    },
    "- | sb1 sb2 | content message overlays",
  );
  check(
    |s| {
      s.background_priority = media;
      s.background = None;
      s.empty_background = Some(image("empty"));
    },
    "empty | sb1 sb2 | content message overlays",
  );
  // The slide's own background plays on the background layer already.
  check(
    |s| s.background = Some(image("a")),
    "a | sb2 | content message overlays",
  );
  // A slide background without a source stays when nothing is played.
  check(
    |s| {
      s.background = None;
      s.content.elements.as_mut().unwrap()[3].src = None;
    },
    "- | sb1 sb2 | content message overlays",
  );
}

#[test]
fn stage_layers_need_something_to_show() {
  check(
    |s| s.message.as_mut().unwrap().visible = false,
    "played | sb1 sb2 | content overlays",
  );
  check(|s| s.message = None, "played | sb1 sb2 | content overlays");
  check(
    |s| s.content.elements = Some(vec![element("sb1", 0.0, Some("a"))]),
    "played | sb1 | message overlays",
  );
  // Without own elements the slide uses the template's.
  check(
    |s| s.content.elements = None,
    "played |  | content message overlays",
  );
}

#[test]
fn stage_layers_sort_the_visible_elements() {
  let state = live();
  let ids: Vec<&str> = foreground_elements(&state)
    .iter()
    .map(|el| el.id.as_str())
    .collect();
  assert_eq!(ids, ["low", "fg"]);
}

#[test]
fn stage_layers_safe_area_is_limited() {
  for (pct, want) in [
    (None, (0.0, 0.0, 1920.0, 1080.0)),
    (Some(5.0), (96.0, 54.0, 1728.0, 972.0)),
    (Some(40.0), (288.0, 162.0, 1344.0, 756.0)),
    (Some(-3.0), (0.0, 0.0, 1920.0, 1080.0)),
  ] {
    let state = OutputState {
      safe_area_pct: pct,
      ..live()
    };
    assert_eq!(safe_area(&state), want, "{pct:?}");
  }
}

#[test]
fn stage_layers_cover_and_fade_time() {
  let mut state = live();
  assert!(!is_covered(&state, false));
  state.idle_output = IDLE_LOGO;
  assert!(is_covered(&state, false));
  assert!(!is_covered(&state, true));
  for (show, covered) in [
    (ShowState::Black, true),
    (ShowState::Logo, true),
    (ShowState::Clear, false),
  ] {
    state.show_state = show;
    assert_eq!(is_covered(&state, true), covered);
  }

  assert_eq!(fade_duration_ms(&state, false, false), 300.0);
  assert_eq!(fade_duration_ms(&state, true, false), 0.0);
  assert_eq!(fade_duration_ms(&state, false, true), 0.0);
  state.template.transition.transition_type = TransitionKind::None;
  assert_eq!(fade_duration_ms(&state, false, false), 0.0);
}

#[test]
fn stage_layers_keys_count_only_changed_layers() {
  let first = live();
  let mut second = live();
  second.content.id = "s2".to_string();
  let mut keys = LayerKeys::default();
  keys.bump(&diff_output_state(Some(&first), &second));
  assert_eq!(
    keys,
    LayerKeys {
      content: 1,
      ..LayerKeys::default()
    }
  );

  let mut third = second.clone();
  third.background = None;
  third.message = None;
  third.cleared.bg = true;
  third.cleared.overlay = true;
  keys.bump(&diff_output_state(Some(&second), &third));
  assert_eq!(
    keys,
    LayerKeys {
      background: 1,
      slide_background: 1,
      content: 1,
      message: 1,
      overlays: 1,
    }
  );
}
