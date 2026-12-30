//! core::output_diff -- Per-layer OutputState diffing and slide/effective background rules (D21-D23).
//! Layer: core  Rank: 1 (imports core::types only)
//! Invariant: Lyric/content changes never trigger background or shared slide-background transitions (D21);
//! the effective background is `background` falling back to `empty_background` only when `background` is None (D23).

use crate::types::{
  BackgroundPriority, BackgroundSpec, LayoutElement, OutputState, TickerState,
  TimerOverlayPosition, TimerState,
};

/// Per-layer change flags between two `OutputState` snapshots (`OutputDiffResult` in TS).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OutputDiffResult {
  /// `show_state` differs.
  pub show_state_changed: bool,
  /// The effective background (`background` or `empty_background`) differs.
  pub background_changed: bool,
  /// The sorted set of slide-owned background srcs differs (D21).
  pub slide_background_changed: bool,
  /// Foreground content (slide, template, copyright, lines, spans, elements) differs.
  pub content_changed: bool,
  /// The message strip differs.
  pub message_changed: bool,
  /// The shown timers or their corners, alert, props, or the overlay clear flag differ.
  pub overlays_changed: bool,
}

/// Return the sorted `src` strings of all active slide/template elements with `is_background == true`.
///
/// Returns an empty list while `cleared.bg` is set, and skips hidden or src-less elements.
/// Pure; no side effects.
pub fn get_slide_background_srcs(state: &OutputState) -> Vec<String> {
  if state.cleared.bg {
    return Vec::new();
  }
  let mut srcs: Vec<String> = active_elements(state)
    .iter()
    .filter(|el| el.is_background == Some(true) && el.hidden != Some(true))
    .filter_map(|el| el.src.as_deref().filter(|src| !src.is_empty()))
    .map(str::to_string)
    .collect();
  srcs.sort();
  srcs
}

/// Resolve the background layer's effective spec (D23): `background`, else `empty_background`.
///
/// Ignores `show_state`; the Program-only gating and the pure-black fallback are render concerns.
/// Pure; no side effects.
pub fn resolve_effective_background(state: &OutputState) -> Option<&BackgroundSpec> {
  state
    .background
    .as_ref()
    .or(state.empty_background.as_ref())
}

/// Report whether slide-owned `is_background` elements must stay hidden (D22).
///
/// True only when `background_priority` is `Media` and a Media Bin background is active.
/// Pure; no side effects.
pub fn is_slide_background_hidden(state: &OutputState) -> bool {
  state.background_priority == BackgroundPriority::Media && state.background.is_some()
}

/// Compute per-layer change flags between two snapshots so unchanged layers keep their DOM nodes.
///
/// `prev == None` (first frame) marks every layer changed; the background flags are set only when
/// the next state actually has a background or slide-owned background.
/// Pure; no side effects.
pub fn diff_output_state(prev: Option<&OutputState>, next: &OutputState) -> OutputDiffResult {
  let Some(prev) = prev else {
    return OutputDiffResult {
      show_state_changed: true,
      background_changed: resolve_effective_background(next).is_some(),
      slide_background_changed: !get_slide_background_srcs(next).is_empty(),
      content_changed: true,
      message_changed: true,
      overlays_changed: true,
    };
  };

  let prev_fg = foreground_elements(prev);
  let next_fg = foreground_elements(next);

  let content_changed = prev.cleared.content != next.cleared.content
    || prev.template.id != next.template.id
    || prev.content.id != next.content.id
    || prev.content.copyright != next.content.copyright
    || prev.content.reference != next.content.reference
    || prev.content.lines != next.content.lines
    || prev.content.verse_spans.as_deref().unwrap_or(&[])
      != next.content.verse_spans.as_deref().unwrap_or(&[])
    || !layout_elements_equal(&prev_fg, &next_fg);

  let slide_background_changed = get_slide_background_srcs(prev) != get_slide_background_srcs(next);

  let message_changed =
    prev.cleared.message != next.cleared.message || !messages_equal(&prev.message, &next.message);

  let overlays_changed = prev.cleared.overlay != next.cleared.overlay
    || !shown_timers_equal(&prev.timers, &next.timers)
    || prev.alert != next.alert
    || slice_or_empty(&prev.props) != slice_or_empty(&next.props);

  OutputDiffResult {
    show_state_changed: prev.show_state != next.show_state,
    background_changed: !backgrounds_equal(
      resolve_effective_background(prev),
      resolve_effective_background(next),
    ),
    slide_background_changed,
    content_changed,
    message_changed,
    overlays_changed,
  }
}

/// Active element list: slide-owned elements when present, else the template's (`??` in TS).
fn active_elements(state: &OutputState) -> &[LayoutElement] {
  state
    .content
    .elements
    .as_deref()
    .unwrap_or(&state.template.elements)
}

/// Active elements that are not slide-owned backgrounds (`isBackground !== true` in TS).
fn foreground_elements(state: &OutputState) -> Vec<&LayoutElement> {
  active_elements(state)
    .iter()
    .filter(|el| el.is_background != Some(true))
    .collect()
}

/// Treat an absent optional list as empty, so `None` and `Some(vec![])` compare equal as in TS.
fn slice_or_empty<T>(list: &Option<Vec<T>>) -> &[T] {
  list.as_deref().unwrap_or(&[])
}

/// Compare two effective backgrounds on kind, src, fit, and muted only (loop changes apply in place).
fn backgrounds_equal(a: Option<&BackgroundSpec>, b: Option<&BackgroundSpec>) -> bool {
  match (a, b) {
    (None, None) => true,
    (Some(a), Some(b)) => {
      a.kind == b.kind && a.src == b.src && a.fit == b.fit && a.muted == b.muted
    }
    _ => false,
  }
}

/// Compare foreground element lists field by field (`locked` is intentionally not compared, as in TS).
fn layout_elements_equal(a: &[&LayoutElement], b: &[&LayoutElement]) -> bool {
  a.len() == b.len()
    && a.iter().zip(b).all(|(x, y)| {
      x.id == y.id
        && x.element_type == y.element_type
        && x.x == y.x
        && x.y == y.y
        && x.w == y.w
        && x.h == y.h
        && x.z == y.z
        && x.rotation == y.rotation
        && x.opacity == y.opacity
        && x.fill == y.fill
        && x.stroke == y.stroke
        && x.shadow == y.shadow
        && x.radius == y.radius
        && x.src == y.src
        && x.is_background == y.is_background
        && x.hidden == y.hidden
        && x.text == y.text
        && x.style == y.style
    })
}

/// True when both messages look the same; a running one only gets faster or slower with a new speed.
fn messages_equal(a: &Option<TickerState>, b: &Option<TickerState>) -> bool {
  match (a, b) {
    (Some(a), Some(b)) => {
      a.text == b.text && a.position == b.position && a.mode == b.mode && a.visible == b.visible
    }
    (None, None) => true,
    _ => false,
  }
}

/// True when the same timers show on the output in the same corners (D38).
///
/// A new time or text is drawn at once; `output-diff.ts` fades the layer for it, also for a hidden timer.
fn shown_timers_equal(a: &[TimerState], b: &[TimerState]) -> bool {
  let shown = |timer: &&TimerState| timer.show_on_output;
  let place = |timer: &TimerState| timer.position.unwrap_or(TimerOverlayPosition::TopRight);
  let a = a.iter().filter(shown).map(|t| (&t.id, place(t)));
  a.eq(b.iter().filter(shown).map(|t| (&t.id, place(t))))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::types::{
    BackgroundFit, BackgroundKind, InitialOutputMode, LayoutElementType, ShowState, SlideContent,
    TextStyle, TickerMode, TickerPosition, TickerState, TimerKind, TimerState, TimerStatus,
    create_initial_output_state,
  };

  /// Fresh initial state with slide priority and no fallback, as `createInitialOutputState()`.
  fn initial() -> OutputState {
    create_initial_output_state(
      BackgroundPriority::Slide,
      None,
      None,
      Some(InitialOutputMode::Black),
      0.0,
    )
  }

  /// Slide content with the given id and lines and nothing else.
  fn slide(id: &str, lines: &[&str]) -> SlideContent {
    SlideContent {
      id: id.to_string(),
      lines: lines.iter().map(|line| line.to_string()).collect(),
      ..SlideContent::default()
    }
  }

  /// Slide-owned background element (`isBackground: true`, media type) with the given src.
  fn slide_bg_element(id: &str, src: &str) -> LayoutElement {
    LayoutElement {
      id: id.to_string(),
      element_type: LayoutElementType::Media,
      x: 0.0,
      y: 0.0,
      w: 1.0,
      h: 1.0,
      z: 0.0,
      rotation: None,
      opacity: None,
      fill: None,
      stroke: None,
      shadow: None,
      radius: None,
      src: Some(src.to_string()),
      is_background: Some(true),
      locked: None,
      hidden: None,
      style: TextStyle::default(),
      text: None,
    }
  }

  /// Plain foreground content element at a fixed box.
  fn foreground_element(id: &str) -> LayoutElement {
    LayoutElement {
      id: id.to_string(),
      element_type: LayoutElementType::Content,
      x: 0.1,
      y: 0.2,
      w: 0.8,
      h: 0.6,
      z: 2.0,
      rotation: None,
      opacity: None,
      fill: None,
      stroke: None,
      shadow: None,
      radius: None,
      src: None,
      is_background: None,
      locked: None,
      hidden: None,
      style: TextStyle::default(),
      text: None,
    }
  }

  /// Timer that only differs from defaults in the fields the diff compares.
  fn running_timer(id: &str) -> TimerState {
    TimerState {
      id: id.to_string(),
      label: None,
      kind: TimerKind::Countdown,
      status: TimerStatus::Running,
      started_at_epoch_ms: None,
      target_epoch_ms: None,
      target_time_text: None,
      duration_ms: None,
      paused_remaining_ms: None,
      show_on_output: true,
      show_on_stage: true,
      allow_overrun: None,
      elapsed_threshold_ms: None,
      clock_format: None,
      position: None,
      end_message: None,
    }
  }

  fn video(src: &str) -> BackgroundSpec {
    BackgroundSpec {
      kind: BackgroundKind::Video,
      src: src.to_string(),
      fit: None,
      muted: None,
      loop_playback: None,
    }
  }

  fn image(src: &str, fit: BackgroundFit) -> BackgroundSpec {
    BackgroundSpec {
      kind: BackgroundKind::Image,
      src: src.to_string(),
      fit: Some(fit),
      muted: None,
      loop_playback: None,
    }
  }

  #[test]
  fn diff_from_null_prev_marks_every_layer_changed() {
    let state = initial();
    assert_eq!(
      diff_output_state(None, &state),
      OutputDiffResult {
        show_state_changed: true,
        background_changed: false,
        slide_background_changed: false,
        content_changed: true,
        message_changed: true,
        overlays_changed: true,
      }
    );

    let with_media = OutputState {
      background: Some(video("media://bg.mp4")),
      content: SlideContent {
        elements: Some(vec![slide_bg_element("slide-bg", "media://slide-bg.mp4")]),
        ..slide("s1", &["Hello"])
      },
      ..initial()
    };
    assert_eq!(
      diff_output_state(None, &with_media),
      OutputDiffResult {
        show_state_changed: true,
        background_changed: true,
        slide_background_changed: true,
        content_changed: true,
        message_changed: true,
        overlays_changed: true,
      }
    );
  }

  #[test]
  fn lyric_only_change_sets_only_content_changed() {
    let base = OutputState {
      background: Some(BackgroundSpec {
        kind: BackgroundKind::Video,
        src: "media://worship-loop.mp4".to_string(),
        fit: Some(BackgroundFit::Cover),
        muted: Some(true),
        loop_playback: Some(true),
      }),
      content: slide("verse-1", &["Line 1", "Line 2"]),
      ..initial()
    };
    let next = OutputState {
      content: slide("verse-2", &["Line 3", "Line 4"]),
      rev: base.rev + 1,
      ..base.clone()
    };

    assert_eq!(
      diff_output_state(Some(&base), &next),
      OutputDiffResult {
        show_state_changed: false,
        background_changed: false,
        slide_background_changed: false,
        content_changed: true,
        message_changed: false,
        overlays_changed: false,
      }
    );
  }

  #[test]
  fn shared_slide_background_src_across_slides_is_not_a_background_change_d21() {
    let slide_1 = OutputState {
      content: SlideContent {
        elements: Some(vec![
          slide_bg_element("bg-1", "media://shared-motion.mp4"),
          foreground_element("fg-1"),
        ]),
        ..slide("slide-1", &["Amazing grace"])
      },
      ..initial()
    };
    let slide_2 = OutputState {
      content: SlideContent {
        elements: Some(vec![
          slide_bg_element("bg-2", "media://shared-motion.mp4"),
          foreground_element("fg-1"),
        ]),
        ..slide("slide-2", &["How sweet the sound"])
      },
      rev: 1,
      ..slide_1.clone()
    };

    assert_eq!(
      get_slide_background_srcs(&slide_1),
      vec!["media://shared-motion.mp4"]
    );
    assert_eq!(
      get_slide_background_srcs(&slide_2),
      vec!["media://shared-motion.mp4"]
    );

    let diff = diff_output_state(Some(&slide_1), &slide_2);
    assert!(!diff.slide_background_changed);
    assert!(diff.content_changed);
    assert!(!diff.background_changed);
  }

  #[test]
  fn detects_slide_background_change_when_slide_background_src_changes() {
    let prev = OutputState {
      content: SlideContent {
        elements: Some(vec![slide_bg_element("bg-1", "media://motion-a.mp4")]),
        ..slide("slide-1", &["Verse 1"])
      },
      ..initial()
    };
    let next = OutputState {
      content: SlideContent {
        elements: Some(vec![slide_bg_element("bg-1", "media://motion-b.mp4")]),
        ..slide("slide-2", &["Verse 1"])
      },
      ..prev.clone()
    };

    assert!(diff_output_state(Some(&prev), &next).slide_background_changed);
  }

  #[test]
  fn background_message_overlays_and_show_state_change_independently() {
    let prev = initial();

    let with_bg = OutputState {
      background: Some(image("media://still.jpg", BackgroundFit::Cover)),
      ..prev.clone()
    };
    assert_eq!(
      diff_output_state(Some(&prev), &with_bg),
      OutputDiffResult {
        background_changed: true,
        ..OutputDiffResult::default()
      }
    );

    let with_show_state = OutputState {
      show_state: ShowState::Black,
      ..prev.clone()
    };
    assert_eq!(
      diff_output_state(Some(&prev), &with_show_state),
      OutputDiffResult {
        show_state_changed: true,
        ..OutputDiffResult::default()
      }
    );

    let with_message = OutputState {
      message: Some(TickerState {
        text: "Nursery alert".to_string(),
        position: TickerPosition::Bottom,
        mode: TickerMode::Static,
        speed_px_per_sec: None,
        visible: true,
      }),
      ..prev.clone()
    };
    assert_eq!(
      diff_output_state(Some(&prev), &with_message),
      OutputDiffResult {
        message_changed: true,
        ..OutputDiffResult::default()
      }
    );

    let with_overlays = OutputState {
      timers: vec![running_timer("t1")],
      ..prev.clone()
    };
    assert_eq!(
      diff_output_state(Some(&prev), &with_overlays),
      OutputDiffResult {
        overlays_changed: true,
        ..OutputDiffResult::default()
      }
    );
  }

  #[test]
  fn message_layer_does_not_change_for_a_new_speed_m14() {
    let message = TickerState {
      text: "Welcome".to_string(),
      position: TickerPosition::Bottom,
      mode: TickerMode::Scroll,
      speed_px_per_sec: Some(100.0),
      visible: true,
    };
    let with = |message: Option<TickerState>| OutputState {
      message,
      ..initial()
    };
    let prev = with(Some(message.clone()));
    let changed = |change: fn(&mut TickerState)| {
      let mut next = message.clone();
      change(&mut next);
      diff_output_state(Some(&prev), &with(Some(next))).message_changed
    };
    assert!(!changed(|m| m.speed_px_per_sec = Some(300.0)));
    assert!(!changed(|m| m.speed_px_per_sec = None));
    assert!(changed(|m| m.text = "Coffee".to_string()));
    assert!(changed(|m| m.position = TickerPosition::Top));
    assert!(changed(|m| m.mode = TickerMode::Static));
    assert!(changed(|m| m.visible = false));
    assert!(diff_output_state(Some(&prev), &with(None)).message_changed);
  }

  #[test]
  fn overlays_change_only_when_a_shown_timer_comes_goes_or_moves_d38() {
    use crate::types::TimerOverlayPosition::{BottomLeft, TopRight};
    let hidden = TimerState {
      show_on_output: false,
      ..running_timer("hidden")
    };
    let prev = OutputState {
      timers: vec![running_timer("shown"), hidden.clone()],
      ..initial()
    };
    let changed = |shown: TimerState, hidden: TimerState| {
      let next = OutputState {
        timers: vec![shown, hidden],
        ..prev.clone()
      };
      diff_output_state(Some(&prev), &next).overlays_changed
    };
    let shown = || running_timer("shown");
    let at = |position| TimerState {
      position,
      ..shown()
    };
    let started = TimerState {
      started_at_epoch_ms: Some(5),
      paused_remaining_ms: Some(60_000.0),
      end_message: Some("Welcome".to_string()),
      ..shown()
    };
    assert!(!changed(started, hidden.clone()), "another time or text");
    assert!(!changed(at(Some(TopRight)), hidden.clone()), "the default");
    assert!(changed(at(Some(BottomLeft)), hidden.clone()));
    assert!(!changed(
      shown(),
      TimerState {
        status: TimerStatus::Paused,
        position: Some(BottomLeft),
        ..hidden.clone()
      }
    ));
    assert!(changed(
      TimerState {
        show_on_output: false,
        ..shown()
      },
      hidden.clone()
    ));
    assert!(changed(
      shown(),
      TimerState {
        show_on_output: true,
        ..hidden.clone()
      }
    ));
  }

  #[test]
  fn effective_background_falls_back_to_empty_background_only_when_background_is_none_d23() {
    let prev = initial();
    let with_empty_fallback = OutputState {
      empty_background: Some(image("media://church-logo.png", BackgroundFit::Contain)),
      ..prev.clone()
    };
    assert!(diff_output_state(Some(&prev), &with_empty_fallback).background_changed);

    let with_played_bg = OutputState {
      background: Some(video("media://active.mp4")),
      empty_background: Some(image("media://logo-a.png", BackgroundFit::Contain)),
      ..prev.clone()
    };
    let changed_unused_fallback = OutputState {
      empty_background: Some(image("media://logo-b.png", BackgroundFit::Contain)),
      ..with_played_bg.clone()
    };
    assert!(!diff_output_state(Some(&with_played_bg), &changed_unused_fallback).background_changed);

    assert_eq!(
      resolve_effective_background(&with_played_bg).map(|spec| spec.src.as_str()),
      Some("media://active.mp4")
    );
    assert_eq!(
      resolve_effective_background(&with_empty_fallback).map(|spec| spec.src.as_str()),
      Some("media://church-logo.png")
    );
    assert!(resolve_effective_background(&prev).is_none());
  }

  #[test]
  fn clear_bg_keeps_following_plain_slides_empty_d21() {
    let with_slide_bg = OutputState {
      content: SlideContent {
        elements: Some(vec![slide_bg_element("bg-1", "media://slide-bg.mp4")]),
        ..slide("slide-1", &["Verse 1"])
      },
      ..initial()
    };
    let cleared_bg = OutputState {
      cleared: crate::types::LayerClearedFlags {
        bg: true,
        ..with_slide_bg.cleared
      },
      ..with_slide_bg.clone()
    };

    assert!(get_slide_background_srcs(&cleared_bg).is_empty());
    assert!(diff_output_state(Some(&with_slide_bg), &cleared_bg).slide_background_changed);

    let plain_follow_up = OutputState {
      content: slide("slide-2", &["Verse 2"]),
      ..cleared_bg.clone()
    };
    assert!(get_slide_background_srcs(&plain_follow_up).is_empty());
    assert!(resolve_effective_background(&plain_follow_up).is_none());
  }

  #[test]
  fn media_priority_hides_slide_owned_background_only_while_media_background_active_d22() {
    let slide_owned = OutputState {
      background_priority: BackgroundPriority::Media,
      background: None,
      ..initial()
    };
    assert!(!is_slide_background_hidden(&slide_owned));

    let media_active = OutputState {
      background: Some(video("media://bin.mp4")),
      ..slide_owned.clone()
    };
    assert!(is_slide_background_hidden(&media_active));

    let slide_priority = OutputState {
      background_priority: BackgroundPriority::Slide,
      ..media_active.clone()
    };
    assert!(!is_slide_background_hidden(&slide_priority));
  }

  #[test]
  fn flags_content_changed_and_slide_background_changed_on_element_hidden_and_shadow_changes() {
    let base_el = LayoutElement {
      shadow: Some("0 4px 12px rgba(0,0,0,0.4)".to_string()),
      fill: Some("#111111".to_string()),
      ..foreground_element("card-bg")
    };
    let prev = OutputState {
      content: SlideContent {
        elements: Some(vec![base_el.clone()]),
        ..slide("slide-1", &["Hello"])
      },
      ..initial()
    };

    let shadow_changed = OutputState {
      content: SlideContent {
        elements: Some(vec![LayoutElement {
          shadow: Some("0 12px 32px rgba(0,0,0,0.8)".to_string()),
          ..base_el.clone()
        }]),
        ..prev.content.clone()
      },
      ..prev.clone()
    };
    assert!(diff_output_state(Some(&prev), &shadow_changed).content_changed);

    let hidden_changed = OutputState {
      content: SlideContent {
        elements: Some(vec![LayoutElement {
          hidden: Some(true),
          ..base_el.clone()
        }]),
        ..prev.content.clone()
      },
      ..prev.clone()
    };
    assert!(diff_output_state(Some(&prev), &hidden_changed).content_changed);

    let bg_visible = OutputState {
      content: SlideContent {
        elements: Some(vec![slide_bg_element("bg-1", "media://dusk.mp4")]),
        ..slide("slide-bg", &[])
      },
      ..initial()
    };
    let bg_hidden = OutputState {
      content: SlideContent {
        elements: Some(vec![LayoutElement {
          hidden: Some(true),
          ..slide_bg_element("bg-1", "media://dusk.mp4")
        }]),
        ..bg_visible.content.clone()
      },
      ..bg_visible.clone()
    };
    assert!(get_slide_background_srcs(&bg_hidden).is_empty());
    assert!(diff_output_state(Some(&bg_visible), &bg_hidden).slide_background_changed);
  }
}
