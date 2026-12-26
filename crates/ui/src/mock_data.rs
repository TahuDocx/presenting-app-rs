//! ui::mock_data -- Sample rows for the window tests; the app itself shows only `ControlState`.
//! Layer: ui  Rank: 4 (populates Slint view-model structs; zero backend, disk, or service IO)
//! Invariant: nothing in `src` calls this module; the tests in `crates/ui/tests` do.

use std::collections::BTreeMap;
use std::rc::Rc;

use presenting_core::timer_names::resolve_timer_label;
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::generated::{
  BibleVerseData, ServiceItemData, SlideCardData, TemplateCardData, TimerRowData,
};

/// Builds the 6 demo Service Plan items matching `presenting-app` Show mode.
#[must_use]
pub fn build_service_items() -> ModelRc<ServiceItemData> {
  let items = vec![
    ServiceItemData {
      id: "svc-1".into(),
      index_label: "01".into(),
      kind: "countdown".into(),
      kind_badge: "TIME".into(),
      title: "Pre-Service Countdown".into(),
      subtitle: "04:30".into(),
      is_live: false,
      is_selected: false,
    },
    ServiceItemData {
      id: "svc-2".into(),
      index_label: "02".into(),
      kind: "song".into(),
      kind_badge: "SONG".into(),
      title: "Amazing Grace".into(),
      subtitle: "Key: G · 12 slides".into(),
      is_live: true,
      is_selected: true,
    },
    ServiceItemData {
      id: "svc-3".into(),
      index_label: "03".into(),
      kind: "verse".into(),
      kind_badge: "BIBLE".into(),
      title: "John 3:16–18".into(),
      subtitle: "KJV · 3 verses".into(),
      is_live: false,
      is_selected: false,
    },
    ServiceItemData {
      id: "svc-4".into(),
      index_label: "04".into(),
      kind: "song".into(),
      kind_badge: "SONG".into(),
      title: "Great Are You Lord".into(),
      subtitle: "Key: A · 8 slides".into(),
      is_live: false,
      is_selected: false,
    },
    ServiceItemData {
      id: "svc-5".into(),
      index_label: "05".into(),
      kind: "presentation".into(),
      kind_badge: "DECK".into(),
      title: "Sermon: Grace Abounds".into(),
      subtitle: "10 slides".into(),
      is_live: false,
      is_selected: false,
    },
    ServiceItemData {
      id: "svc-6".into(),
      index_label: "06".into(),
      kind: "note".into(),
      kind_badge: "NOTE".into(),
      title: "Cue band pad before prayer".into(),
      subtitle: "Operator note".into(),
      is_live: false,
      is_selected: false,
    },
  ];
  ModelRc::new(VecModel::from(items))
}

/// Helper for building a demo slide card.
#[allow(clippy::too_many_arguments)]
fn slide_card(
  flat_index: i32,
  section_id: &str,
  section_label: &str,
  section_type: &str,
  show_section_label: bool,
  line_1: &str,
  line_2: &str,
  has_bg: bool,
) -> SlideCardData {
  SlideCardData {
    id: SharedString::from(format!("slide-{}", flat_index + 1)),
    flat_index,
    number_label: SharedString::from(format!("{:02}", flat_index + 1)),
    section_id: SharedString::from(section_id),
    section_label: SharedString::from(section_label),
    section_type: SharedString::from(section_type),
    show_section_label,
    line_1: SharedString::from(line_1),
    line_2: SharedString::from(line_2),
    is_live: flat_index == 1,
    is_selected: flat_index == 1,
    has_bg,
    bg_color_a: Color::from_rgb_u8(20, 31, 56),
    bg_color_b: Color::from_rgb_u8(8, 12, 24),
  }
}

/// Builds the 12 demo slides of "Amazing Grace" across 6 section groups.
#[must_use]
pub fn build_demo_slides() -> Rc<VecModel<SlideCardData>> {
  Rc::new(VecModel::from(vec![
    slide_card(
      0,
      "v1",
      "Verse 1",
      "verse",
      true,
      "Amazing grace,",
      "how sweet the sound",
      false,
    ),
    slide_card(
      1,
      "v1",
      "Verse 1",
      "verse",
      false,
      "Amazing grace, how sweet the sound",
      "That saved a wretch like me",
      true,
    ),
    slide_card(
      2,
      "ch1",
      "Chorus",
      "chorus",
      true,
      "My chains are gone,",
      "I've been set free",
      false,
    ),
    slide_card(
      3,
      "ch1",
      "Chorus",
      "chorus",
      false,
      "My God, my Savior",
      "has ransomed me",
      false,
    ),
    slide_card(
      4,
      "v2",
      "Verse 2",
      "verse",
      true,
      "'Twas grace that taught",
      "my heart to fear",
      false,
    ),
    slide_card(
      5,
      "v2",
      "Verse 2",
      "verse",
      false,
      "And grace my fears",
      "relieved",
      false,
    ),
    slide_card(
      6,
      "br",
      "Bridge",
      "bridge",
      true,
      "Praise God, praise God",
      "from whom all blessings flow",
      true,
    ),
    slide_card(
      7,
      "br",
      "Bridge",
      "bridge",
      false,
      "Praise Him above,",
      "ye heavenly host",
      true,
    ),
    slide_card(
      8,
      "ch2",
      "Chorus",
      "chorus",
      true,
      "My chains are gone,",
      "I've been set free",
      false,
    ),
    slide_card(
      9,
      "ch2",
      "Chorus",
      "chorus",
      false,
      "And like a flood",
      "His mercy reigns",
      false,
    ),
    slide_card(
      10,
      "tag",
      "Tag",
      "tag",
      true,
      "Unending love,",
      "amazing grace",
      false,
    ),
    slide_card(
      11,
      "tag",
      "Tag",
      "tag",
      false,
      "When we've been there",
      "ten thousand years",
      false,
    ),
  ]))
}

/// Builds the demo Bible chapter (John 3, 36 verses) for BottomBin ▸ BibleTab; verses 16-18 are selected.
///
/// Only the selected verses carry text: the preview pane draws nothing else.
#[must_use]
pub fn build_demo_bible_verses() -> ModelRc<BibleVerseData> {
  let text_of = |n: i32| -> &'static str {
    match n {
      16 => {
        "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life."
      }
      17 => {
        "For God sent not his Son into the world to condemn the world; but that the world through him might be saved."
      }
      18 => {
        "He that believeth on him is not condemned: but he that believeth not is condemned already, because he hath not believed in the name of the only begotten Son of God."
      }
      _ => "",
    }
  };
  ModelRc::new(VecModel::from(
    (1..=36)
      .map(|n| BibleVerseData {
        verse_num: n,
        text: text_of(n).into(),
        is_selected: (16..=18).contains(&n),
      })
      .collect::<Vec<_>>(),
  ))
}

/// Builds the 5 built-in Templates in the order of Electron `templates.ts` (`BUILT_IN_TEMPLATES`).
///
/// `default_for` is the content type the template is the default for (React `defaultTemplates` map).
#[must_use]
pub fn build_demo_templates() -> ModelRc<TemplateCardData> {
  let card =
    |id: &str, name: &str, default_for: &str, is_live: bool, layout_style: &str| TemplateCardData {
      id: id.into(),
      name: name.into(),
      default_for: default_for.into(),
      is_live,
      sample_line_1: "Amazing grace how sweet the sound".into(),
      sample_line_2: "That saved a wretch like me".into(),
      layout_style: layout_style.into(),
    };
  ModelRc::new(VecModel::from(vec![
    card("default-song", "Default Center", "Song", true, "center"),
    card(
      "lower-third",
      "Lower-Third Bar",
      "Media Text",
      false,
      "lower-third",
    ),
    card(
      "default-scripture",
      "Scripture Centered",
      "Scripture",
      false,
      "scripture",
    ),
    card(
      "title-card",
      "Title + Subtitle",
      "Presentation",
      false,
      "title",
    ),
    card("top-half", "Top Half Centered", "", false, "top-half"),
  ]))
}

/// Builds the 4 built-in Timers matching Electron `createDefaultTimers()`.
#[must_use]
pub fn build_demo_timers() -> ModelRc<TimerRowData> {
  build_demo_timers_with_names(&BTreeMap::new())
}

/// Builds the 4 built-in Timers with optional saved `timerNames` overrides applied.
#[must_use]
fn build_demo_timers_with_names(names: &BTreeMap<String, String>) -> ModelRc<TimerRowData> {
  ModelRc::new(VecModel::from(vec![
    TimerRowData {
      id: "timer-countdown".into(),
      kind: "countdown".into(),
      kind_badge: "CD".into(),
      label: resolve_timer_label(names, "timer-countdown", "Pre-Service").into(),
      display: "05:00".into(),
      is_running: false,
      show_output: false,
      show_stage: true,
      allow_overrun: false,
      is_selected: true,
      position: "Top-Right".into(),
      end_message: "".into(),
    },
    TimerRowData {
      id: "timer-countdown-to".into(),
      kind: "countdownTo".into(),
      kind_badge: "TO".into(),
      label: resolve_timer_label(names, "timer-countdown-to", "Start 10:00").into(),
      display: "12:00:46".into(), // time left to 10:00; frozen to the value in the React shot
      is_running: false,
      show_output: false,
      show_stage: true,
      allow_overrun: false,
      is_selected: false,
      position: "Top-Right".into(),
      end_message: "".into(),
    },
    TimerRowData {
      id: "timer-elapsed".into(),
      kind: "elapsed".into(),
      kind_badge: "UP".into(),
      label: resolve_timer_label(names, "timer-elapsed", "Sermon").into(),
      display: "00:00".into(),
      is_running: false,
      show_output: false,
      show_stage: true,
      allow_overrun: true,
      is_selected: false,
      position: "Top-Right".into(),
      end_message: "".into(),
    },
    TimerRowData {
      id: "timer-clock".into(),
      kind: "clock".into(),
      kind_badge: "CLK".into(),
      label: resolve_timer_label(names, "timer-clock", "System Clock").into(),
      display: "09:59:13 PM".into(), // clock, auto format (12 h); frozen to the React shot
      is_running: false,
      show_output: false,
      show_stage: true,
      allow_overrun: false,
      is_selected: false,
      position: "Top-Right".into(),
      end_message: "".into(),
    },
  ]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod bible_tests {
  use super::*;
  use slint::Model;

  #[test]
  fn demo_bible_chapter_lists_all_36_verses_of_john_3_with_16_to_18_selected() {
    let model = build_demo_bible_verses();
    assert_eq!(model.row_count(), 36);
    let selected: Vec<i32> = (0..model.row_count())
      .map(|i| model.row_data(i).unwrap())
      .filter(|v| v.is_selected)
      .map(|v| v.verse_num)
      .collect();
    assert_eq!(selected, vec![16, 17, 18]);
    assert_eq!(model.row_data(0).unwrap().verse_num, 1);
    assert_eq!(model.row_data(35).unwrap().verse_num, 36);
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod template_tests {
  use super::*;
  use slint::Model;

  #[test]
  fn demo_templates_follow_the_react_seed_order_names_and_defaults() {
    let model = build_demo_templates();
    let rows: Vec<(String, String, String, bool)> = (0..model.row_count())
      .map(|i| model.row_data(i).unwrap())
      .map(|t| {
        (
          t.name.to_string(),
          t.default_for.to_string(),
          t.layout_style.to_string(),
          t.is_live,
        )
      })
      .collect();
    let expect = [
      ("Default Center", "Song", "center", true),
      ("Lower-Third Bar", "Media Text", "lower-third", false),
      ("Scripture Centered", "Scripture", "scripture", false),
      ("Title + Subtitle", "Presentation", "title", false),
      ("Top Half Centered", "", "top-half", false),
    ];
    assert_eq!(rows.len(), expect.len());
    for (row, want) in rows.iter().zip(expect) {
      assert_eq!(
        (row.0.as_str(), row.1.as_str(), row.2.as_str(), row.3),
        want
      );
    }
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod timer_tests {
  use super::*;
  use slint::Model;

  #[test]
  fn demo_timers_follow_the_react_seed_names_and_frozen_values() {
    let model = build_demo_timers();
    let rows: Vec<(String, String, bool, bool)> = (0..model.row_count())
      .map(|i| model.row_data(i).unwrap())
      .map(|t| {
        (
          t.label.to_string(),
          t.display.to_string(),
          t.show_output,
          t.show_stage,
        )
      })
      .collect();
    let expect = [
      ("Pre-Service", "05:00", false, true),
      ("Start 10:00", "12:00:46", false, true),
      ("Sermon", "00:00", false, true),
      ("System Clock", "09:59:13 PM", false, true),
    ];
    assert_eq!(rows.len(), expect.len());
    for (row, want) in rows.iter().zip(expect) {
      assert_eq!((row.0.as_str(), row.1.as_str(), row.2, row.3), want);
    }
  }
}
