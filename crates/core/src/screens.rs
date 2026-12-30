//! presenting_core::screens -- The looks of the extra audience outputs: template, background and safe area (M12).
//! Layer: core  Rank: 1 (imports core::{types, settings, js_text})
//! Invariant: pure; every output shows the same slide, show state, video and message, only the look differs.

use crate::js_text::js_trim;
use crate::settings::{MachineSettings, ScreenBackground, ScreenSettings};
use crate::types::{
  BackgroundKind, BackgroundSpec, LayoutElement, OutputState, ScreenOverride, Template,
};

/// Id of the main output. Its settings are the ones of the library and of this computer.
pub const MAIN_SCREEN_ID: &str = "output-1";
/// Id of the first extra output.
pub const SECOND_SCREEN_ID: &str = "output-2";
/// Longest name of an output, in characters.
pub const SCREEN_NAME_MAX_LENGTH: usize = 40;

/// What stands in front of a color in the address of a background, for example `color:#00FF00`.
pub const COLOR_SOURCE: &str = "color:";
/// The green that programs like OBS cut out by default.
pub const KEY_GREEN: &str = "#00FF00";

/// Whether `id` names an extra output: `output-2`, `output-3` and so on.
#[must_use]
pub fn is_extra_screen_id(id: &str) -> bool {
  let number = id.strip_prefix("output-");
  let number = number.and_then(|digits| digits.parse::<u32>().ok());
  number.is_some_and(|number| number >= 2 && format!("output-{number}") == id)
}

/// The second output of `machine`, also one that is switched off.
#[must_use]
pub fn second_screen(machine: &MachineSettings) -> Option<&ScreenSettings> {
  let mut screens = machine.screens.iter();
  screens.find(|screen| screen.id == SECOND_SCREEN_ID)
}

/// `name` as it is stored: trimmed, at most `SCREEN_NAME_MAX_LENGTH` characters.
#[must_use]
pub fn normalize_screen_name(name: &str) -> String {
  let short: String = js_trim(name).chars().take(SCREEN_NAME_MAX_LENGTH).collect();
  js_trim(&short).to_string()
}

/// The background of a screen: `None` for the one of the main output, `Some(None)` for black.
/// A media background that cannot be read counts as "same as main".
#[must_use]
pub fn background_of(screen: &ScreenSettings) -> Option<Option<BackgroundSpec>> {
  match screen.background.as_ref()? {
    ScreenBackground::Black => Some(None),
    ScreenBackground::Green => Some(Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: format!("{COLOR_SOURCE}{KEY_GREEN}"),
      fit: None,
      muted: None,
      loop_playback: None,
    })),
    ScreenBackground::Media { media } => serde_json::from_value(media.clone()).ok().map(Some),
  }
}

/// The look of `screen`; a template that is not in `templates` counts as "same as main".
#[must_use]
pub fn look_of_screen(screen: &ScreenSettings, templates: &[Template]) -> ScreenOverride {
  let wanted = screen.template_id.as_deref();
  let template = templates
    .iter()
    .find(|template| Some(template.id.as_str()) == wanted);
  ScreenOverride {
    template: template.cloned(),
    background: background_of(screen),
    safe_area_pct: screen.safe_area_pct,
  }
}

/// `state` as an output with `look` shows it.
///
/// A slide with elements of its own keeps its layout. A background of the screen takes the place of every other
/// one, also of the ones that belong to the slide, and stays when the background is cleared. The fade stays the one
/// of the main output, so that both change together.
#[must_use]
pub fn state_with_look(state: &OutputState, look: &ScreenOverride) -> OutputState {
  let mut shown = OutputState {
    screen_overrides: None,
    ..state.clone()
  };
  if let Some(template) = &look.template {
    shown.template = Template {
      transition: state.template.transition.clone(),
      ..template.clone()
    };
  }
  if let Some(background) = &look.background {
    shown.background.clone_from(background);
    shown.empty_background.clone_from(background);
    let is_own = |element: &LayoutElement| element.is_background != Some(true);
    shown.template.elements.retain(is_own);
    if let Some(elements) = &mut shown.content.elements {
      elements.retain(is_own);
    }
  }
  shown.safe_area_pct = look.safe_area_pct.or(state.safe_area_pct);
  shown
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
  use serde_json::json;

  use super::*;
  use crate::types::{
    BackgroundPriority, ShowState, create_initial_output_state, default_template,
  };

  fn screen(change: impl FnOnce(&mut ScreenSettings)) -> ScreenSettings {
    let mut screen = ScreenSettings::new(SECOND_SCREEN_ID, "Livestream");
    change(&mut screen);
    screen
  }

  fn picture(src: &str) -> BackgroundSpec {
    BackgroundSpec {
      kind: BackgroundKind::Image,
      src: src.into(),
      fit: None,
      muted: None,
      loop_playback: None,
    }
  }

  /// An element of the kind of the default template's first one.
  fn element(id: &str, is_background: bool) -> LayoutElement {
    LayoutElement {
      id: id.into(),
      is_background: Some(is_background),
      src: is_background.then(|| format!("media://{id}")),
      ..default_template().elements[0].clone()
    }
  }

  fn lower_third() -> Template {
    let mut template = default_template();
    template.id = "lower-third".into();
    template.transition.duration_ms = 900.0;
    template.elements = vec![element("bar", false), element("bar-bg", true)];
    template
  }

  /// A song slide on the default template, over a picture.
  fn song() -> OutputState {
    let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 5.0);
    state.content.lines = vec!["Amazing grace".into()];
    state.background = Some(picture("media://main"));
    state.empty_background = Some(picture("media://empty"));
    state
  }

  #[test]
  fn ids_of_extra_outputs() {
    for id in ["output-2", "output-3", "output-12"] {
      assert!(is_extra_screen_id(id), "{id}");
    }
    for id in [
      "output-1",
      "output-0",
      "output-02",
      "output-",
      "output-2x",
      "stage",
      "",
      "output-+2",
    ] {
      assert!(!is_extra_screen_id(id), "{id}");
    }
    assert!(is_extra_screen_id(SECOND_SCREEN_ID));
    assert!(!is_extra_screen_id(MAIN_SCREEN_ID));
  }

  #[test]
  fn names_are_trimmed_and_limited() {
    assert_eq!(normalize_screen_name("  Livestream \n"), "Livestream");
    assert_eq!(normalize_screen_name("   "), "");
    let long = "ä".repeat(400);
    assert_eq!(
      normalize_screen_name(&long).chars().count(),
      SCREEN_NAME_MAX_LENGTH
    );
  }

  #[test]
  fn a_new_screen_looks_like_the_main_output() {
    let look = look_of_screen(&screen(|_| {}), &[lower_third()]);
    assert_eq!(
      (&look.template, &look.background, look.safe_area_pct),
      (&None, &None, None)
    );
    let state = song();
    assert_eq!(state_with_look(&state, &look), state);
  }

  #[test]
  fn each_part_changes_only_itself() {
    let templates = [lower_third()];
    let state = song();

    let look = look_of_screen(
      &screen(|s| s.template_id = Some("lower-third".into())),
      &templates,
    );
    let shown = state_with_look(&state, &look);
    assert_eq!(shown.template.id, "lower-third");
    assert_eq!(shown.template.elements, templates[0].elements);
    assert_eq!(
      shown.template.transition, state.template.transition,
      "both fade together"
    );
    assert_eq!(
      (&shown.background, shown.safe_area_pct),
      (&state.background, Some(5.0))
    );

    let look = look_of_screen(&screen(|s| s.safe_area_pct = Some(0.0)), &templates);
    let expected = OutputState {
      safe_area_pct: Some(0.0),
      ..state.clone()
    };
    assert_eq!(state_with_look(&state, &look), expected);

    let look = look_of_screen(
      &screen(|s| s.background = Some(ScreenBackground::Black)),
      &templates,
    );
    let expected = OutputState {
      background: None,
      empty_background: None,
      ..state.clone()
    };
    assert_eq!(state_with_look(&state, &look), expected);
  }

  #[test]
  fn green_and_media_backgrounds() {
    let green = background_of(&screen(|s| s.background = Some(ScreenBackground::Green)));
    let green = green.unwrap().unwrap();
    assert_eq!(
      (green.kind, green.src.as_str()),
      (BackgroundKind::Image, "color:#00FF00")
    );

    let media = json!({ "kind": "video", "src": "media://loop.mp4", "loop": true });
    let own = screen(|s| s.background = Some(ScreenBackground::Media { media }));
    let spec = background_of(&own).unwrap().unwrap();
    assert_eq!(
      (spec.kind, spec.loop_playback),
      (BackgroundKind::Video, Some(true))
    );
    let shown = state_with_look(&song(), &look_of_screen(&own, &[]));
    assert_eq!(shown.background, Some(spec));

    let broken = ScreenBackground::Media {
      media: json!({ "src": 3 }),
    };
    assert_eq!(
      background_of(&screen(|s| s.background = Some(broken))),
      None
    );
    assert_eq!(background_of(&screen(|_| {})), None);
  }

  #[test]
  fn a_missing_template_counts_as_the_one_of_the_main_output() {
    let gone = screen(|s| {
      s.template_id = Some("gone".into());
      s.safe_area_pct = Some(2.0);
    });
    let look = look_of_screen(&gone, &[lower_third()]);
    assert_eq!((look.template, look.safe_area_pct), (None, Some(2.0)));
  }

  #[test]
  fn a_slide_with_its_own_layout_keeps_it_but_not_its_background() {
    let mut state = song();
    let own = vec![element("photo", true), element("title", false)];
    state.content.elements = Some(own.clone());
    let templates = [lower_third()];

    let look = look_of_screen(
      &screen(|s| s.template_id = Some("lower-third".into())),
      &templates,
    );
    assert_eq!(
      state_with_look(&state, &look).content.elements,
      Some(own.clone())
    );

    let look = look_of_screen(
      &screen(|s| s.background = Some(ScreenBackground::Green)),
      &templates,
    );
    let shown = state_with_look(&state, &look);
    assert_eq!(shown.content.elements, Some(vec![own[1].clone()]));
  }

  #[test]
  fn a_background_of_the_screen_hides_the_one_of_its_template_and_stays_when_cleared() {
    let look = look_of_screen(
      &screen(|s| {
        s.template_id = Some("lower-third".into());
        s.background = Some(ScreenBackground::Green);
      }),
      &[lower_third()],
    );
    let mut state = song();
    state.background = None;
    state.cleared.bg = true;
    let shown = state_with_look(&state, &look);
    assert_eq!(shown.template.elements, [element("bar", false)]);
    assert_eq!(shown.background.unwrap().src, "color:#00FF00");
    assert!(shown.cleared.bg);
  }

  #[test]
  fn show_state_video_and_message_are_shared() {
    let look = look_of_screen(
      &screen(|s| s.background = Some(ScreenBackground::Green)),
      &[],
    );
    for show_state in [
      ShowState::Black,
      ShowState::Logo,
      ShowState::Clear,
      ShowState::Program,
    ] {
      let state = OutputState {
        show_state,
        ..song()
      };
      let shown = state_with_look(&state, &look);
      assert_eq!(shown.show_state, show_state);
      assert_eq!(
        (shown.content, shown.message, shown.timers),
        (state.content, state.message, state.timers)
      );
      assert_eq!(
        (shown.video_playback, shown.rev),
        (state.video_playback, state.rev)
      );
    }
  }

  #[test]
  fn the_looks_of_other_screens_do_not_travel_along() {
    let mut state = song();
    let look = look_of_screen(&screen(|_| {}), &[]);
    state.screen_overrides = Some([(SECOND_SCREEN_ID.to_string(), look.clone())].into());
    assert_eq!(state_with_look(&state, &look).screen_overrides, None);
  }
}
