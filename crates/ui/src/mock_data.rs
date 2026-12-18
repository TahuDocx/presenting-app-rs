//! ui::mock_data -- Static UI-only mock data fixtures for the Show-mode Control Studio frontend.
//! Layer: ui  Rank: 4 (populates Slint view-model structs; zero backend, disk, or service IO)
//! Invariant: Pure frontend preview data matching `../presenting-app` design screens; replaceable in M2-M5.

use std::collections::BTreeMap;
use std::rc::Rc;

use presenting_core::timer_names::resolve_timer_label;
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::generated::{
  ArrangementChipData, BibleVerseData, DeckCardData, MediaCardData, SectionGroupRowData,
  ServiceItemData, SlideCardData, SongRowData, TemplateCardData, TimerRowData, UiMenuGroupData,
  UiMenuItemData,
};

/// Platform-aware modifier prefix (`Cmd` on macOS, `Ctrl` on Windows/Linux).
#[must_use]
pub fn mod_key(is_macos: bool) -> &'static str {
  if is_macos { "Cmd" } else { "Ctrl" }
}

/// Helper to build a single menu item row.
fn menu_item(id: &str, label: &str, shortcut: &str, danger: bool) -> UiMenuItemData {
  UiMenuItemData {
    id: SharedString::from(id),
    label: SharedString::from(label),
    shortcut: SharedString::from(shortcut),
    is_separator: false,
    danger,
    disabled: false,
  }
}

/// Helper to build a menu separator row.
fn menu_sep(id: &str) -> UiMenuItemData {
  UiMenuItemData {
    id: SharedString::from(id),
    label: SharedString::new(),
    shortcut: SharedString::new(),
    is_separator: true,
    danger: false,
    disabled: false,
  }
}

/// Builds the 6 integrated studio Menubar groups matching `TitleBar.tsx`.
#[must_use]
pub fn build_menubar_menus(is_macos: bool) -> ModelRc<UiMenuGroupData> {
  let m = mod_key(is_macos);
  let groups = vec![
    UiMenuGroupData {
      id: "file".into(),
      label: "File".into(),
      items: ModelRc::new(VecModel::from(vec![
        menu_item("file-new-song", "New Song", &format!("{m}+N"), false),
        menu_item(
          "file-new-presentation",
          "New Presentation",
          &format!("{m}+Shift+N"),
          false,
        ),
        menu_sep("file-sep-1"),
        menu_item("file-backup", "Backup Library Now…", "", false),
        menu_item("file-restore", "Restore Backup…", "", false),
        menu_sep("file-sep-2"),
        menu_item("file-settings", "Settings…", &format!("{m}+,"), false),
        menu_sep("file-sep-3"),
        menu_item("file-close-window", "Close Window", "", false),
      ])),
    },
    UiMenuGroupData {
      id: "edit".into(),
      label: "Edit".into(),
      items: ModelRc::new(VecModel::from(vec![
        menu_item("edit-undo", "Undo", &format!("{m}+Z"), false),
        menu_item("edit-redo", "Redo", &format!("{m}+Shift+Z"), false),
        menu_sep("edit-sep-1"),
        menu_item("edit-shortcuts", "Keyboard Shortcuts…", "", false),
      ])),
    },
    UiMenuGroupData {
      id: "view".into(),
      label: "View".into(),
      items: ModelRc::new(VecModel::from(vec![
        menu_item("view-show-mode", "Show Mode", "", false),
        menu_item("view-edit-mode", "Edit Mode", "", false),
        menu_item("view-stage-mode", "Stage Mode", "", false),
        menu_sep("view-sep-1"),
        menu_item(
          "view-toggle-bottom-bin",
          "Toggle Bottom Bin",
          &format!("{m}+J"),
          false,
        ),
        menu_item("view-toggle-theme", "Toggle Theme", "", false),
      ])),
    },
    UiMenuGroupData {
      id: "presentation".into(),
      label: "Presentation".into(),
      items: ModelRc::new(VecModel::from(vec![
        menu_item("pres-clear", "Clear Slide Text", "F9", false),
        menu_item("pres-black", "Black Screen", "F10", false),
        menu_item("pres-logo", "Logo Screen", "F11", false),
        menu_sep("pres-sep-1"),
        menu_item("pres-clear-all", "Clear All Layers", "Esc", true),
      ])),
    },
    UiMenuGroupData {
      id: "window".into(),
      label: "Window".into(),
      items: ModelRc::new(VecModel::from(vec![
        menu_item("win-output", "Toggle Output Window", "F2", false),
        menu_item("win-stage", "Toggle Stage Display", "F3", false),
        menu_item("win-confidence", "Toggle Confidence Display", "F4", false),
        menu_sep("win-sep-1"),
        menu_item("win-remote", "Wireless Phone Remote…", "", false),
      ])),
    },
    UiMenuGroupData {
      id: "help".into(),
      label: "Help".into(),
      items: ModelRc::new(VecModel::from(vec![
        menu_item("help-shortcuts", "Shortcut Reference", "", false),
        menu_item("help-about", "About Presenting App (Rust)", "", false),
      ])),
    },
  ];
  ModelRc::new(VecModel::from(groups))
}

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

/// Builds the arrangement jump pills for the demo "Amazing Grace" deck.
#[must_use]
pub fn build_arrangement_chips() -> ModelRc<ArrangementChipData> {
  let chips = vec![
    ArrangementChipData {
      section_id: "v1".into(),
      label: "Verse 1".into(),
      section_type: "verse".into(),
      slide_index: 0,
      is_active: true,
    },
    ArrangementChipData {
      section_id: "ch1".into(),
      label: "Chorus".into(),
      section_type: "chorus".into(),
      slide_index: 2,
      is_active: false,
    },
    ArrangementChipData {
      section_id: "v2".into(),
      label: "Verse 2".into(),
      section_type: "verse".into(),
      slide_index: 4,
      is_active: false,
    },
    ArrangementChipData {
      section_id: "br".into(),
      label: "Bridge".into(),
      section_type: "bridge".into(),
      slide_index: 6,
      is_active: false,
    },
    ArrangementChipData {
      section_id: "ch2".into(),
      label: "Chorus".into(),
      section_type: "chorus".into(),
      slide_index: 8,
      is_active: false,
    },
    ArrangementChipData {
      section_id: "tag".into(),
      label: "Tag".into(),
      section_type: "tag".into(),
      slide_index: 10,
      is_active: false,
    },
  ];
  ModelRc::new(VecModel::from(chips))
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

/// Builds section-group rows for Inspector ▸ Groups.
#[must_use]
pub fn build_section_rows() -> ModelRc<SectionGroupRowData> {
  ModelRc::new(VecModel::from(vec![
    SectionGroupRowData {
      section_id: "v1".into(),
      label: "Verse 1".into(),
      section_type: "verse".into(),
      type_index: 0,
    },
    SectionGroupRowData {
      section_id: "ch1".into(),
      label: "Chorus".into(),
      section_type: "chorus".into(),
      type_index: 1,
    },
    SectionGroupRowData {
      section_id: "v2".into(),
      label: "Verse 2".into(),
      section_type: "verse".into(),
      type_index: 0,
    },
    SectionGroupRowData {
      section_id: "br".into(),
      label: "Bridge".into(),
      section_type: "bridge".into(),
      type_index: 2,
    },
    SectionGroupRowData {
      section_id: "ch2".into(),
      label: "Chorus".into(),
      section_type: "chorus".into(),
      type_index: 1,
    },
    SectionGroupRowData {
      section_id: "tag".into(),
      label: "Tag".into(),
      section_type: "tag".into(),
      type_index: 4,
    },
  ]))
}

/// Builds demo songs for BottomBin ▸ SongsTab.
#[must_use]
pub fn build_demo_songs() -> ModelRc<SongRowData> {
  // Same rows and order as the React seed (A-Z by title); Amazing Grace is the selected song.
  ModelRc::new(VecModel::from(vec![
    SongRowData {
      slug: "10000-reasons".into(),
      title: "10,000 Reasons (Bless the Lord)".into(),
      author: "Matt Redman".into(),
      song_key: "G".into(),
      tags: "Praise".into(),
      slides_count: "9".into(),
      last_used: "Dec 1".into(),
      is_selected: false,
      is_flagged: false,
    },
    SongRowData {
      slug: "amazing-grace".into(),
      title: "Amazing Grace".into(),
      author: "John Newton".into(),
      song_key: "G".into(),
      tags: "Hymn · Grace".into(),
      slides_count: "12".into(),
      last_used: "Today".into(),
      is_selected: true,
      is_flagged: false,
    },
    SongRowData {
      slug: "goodness-of-god".into(),
      title: "Goodness of God".into(),
      author: "Bethel Music".into(),
      song_key: "Ab".into(),
      tags: "Worship · Modern".into(),
      slides_count: "10".into(),
      last_used: "Nov 15".into(),
      is_selected: false,
      is_flagged: false,
    },
    SongRowData {
      slug: "great-are-you-lord".into(),
      title: "Great Are You Lord".into(),
      author: "All Sons & Daughters".into(),
      song_key: "A".into(),
      tags: "Worship · Modern".into(),
      slides_count: "8".into(),
      last_used: "5 days ago".into(),
      is_selected: false,
      is_flagged: false,
    },
    SongRowData {
      slug: "holy-forever".into(),
      title: "Holy Forever".into(),
      author: "Chris Tomlin".into(),
      song_key: "C".into(),
      tags: "Praise".into(),
      slides_count: "10".into(),
      last_used: "Dec 8".into(),
      is_selected: false,
      is_flagged: false,
    },
    SongRowData {
      slug: "living-hope".into(),
      title: "Living Hope".into(),
      author: "Phil Wickham".into(),
      song_key: "Eb".into(),
      tags: "Grace".into(),
      slides_count: "11".into(),
      last_used: "Nov 24".into(),
      is_selected: false,
      is_flagged: false,
    },
  ]))
}

/// Builds demo presentations for BottomBin ▸ PresentationsTab.
#[must_use]
pub fn build_demo_decks() -> ModelRc<DeckCardData> {
  // Same decks and order as the React seed (A-Z by title); thumbnail colours as React's pickDeckGradient.
  ModelRc::new(VecModel::from(vec![
    DeckCardData {
      slug: "advent-readings".into(),
      title: "Advent Scripture Readings".into(),
      collection: "Sermons".into(),
      tags: "Sermon".into(),
      slides_count: "8 slides".into(),
      updated: "2w ago".into(),
      subtitle: "Slide 1".into(),
      is_live: false,
      bg_color_a: Color::from_rgb_u8(18, 58, 51),
      bg_color_b: Color::from_rgb_u8(11, 30, 28),
    },
    DeckCardData {
      slug: "communion-liturgy".into(),
      title: "Communion Liturgy".into(),
      collection: "Liturgy".into(),
      tags: "Liturgy".into(),
      slides_count: "5 slides".into(),
      updated: "1w ago".into(),
      subtitle: "Slide 1".into(),
      is_live: false,
      bg_color_a: Color::from_rgb_u8(18, 58, 51),
      bg_color_b: Color::from_rgb_u8(11, 30, 28),
    },
    DeckCardData {
      slug: "sermon-grace".into(),
      title: "Sermon: Grace Abounds".into(),
      collection: "Sermons".into(),
      tags: "Sermon".into(),
      slides_count: "10 slides".into(),
      updated: "Today".into(),
      subtitle: "Ephesians 2:8–9".into(),
      is_live: false,
      bg_color_a: Color::from_rgb_u8(22, 38, 76),
      bg_color_b: Color::from_rgb_u8(15, 24, 47),
    },
    DeckCardData {
      slug: "welcome-announcements".into(),
      title: "Welcome & Announcements".into(),
      collection: "Announcements".into(),
      tags: "Welcome".into(),
      slides_count: "6 slides".into(),
      updated: "Yesterday".into(),
      subtitle: "Slide 1".into(),
      is_live: false,
      bg_color_a: Color::from_rgb_u8(22, 38, 76),
      bg_color_b: Color::from_rgb_u8(15, 24, 47),
    },
  ]))
}

/// Builds demo media clips for BottomBin ▸ MediaTab.
#[must_use]
pub fn build_demo_media() -> ModelRc<MediaCardData> {
  // Same clips, texts and flat tints as the React seed: the first clip is live, the second is previewed (see
  // `preview-index`), and Church Logo Dark.png sits outside the media folder.
  ModelRc::new(VecModel::from(vec![
    MediaCardData {
      id: "m1".into(),
      name: "Amber Particles Loop.mp4".into(),
      kind: "video".into(),
      duration: "0:30".into(),
      resolution: "".into(),
      is_live: true,
      is_preview: false,
      is_outside: false,
      transcode_pct: 0,
      bg_color_a: Color::from_rgb_u8(96, 55, 12),
      bg_color_b: Color::from_rgb_u8(96, 55, 12),
    },
    MediaCardData {
      id: "m2".into(),
      name: "Midnight Blue Motion.mp4".into(),
      kind: "video".into(),
      duration: "0:45".into(),
      resolution: "".into(),
      is_live: false,
      is_preview: false,
      is_outside: false,
      transcode_pct: 0,
      bg_color_a: Color::from_rgb_u8(20, 48, 94),
      bg_color_b: Color::from_rgb_u8(20, 48, 94),
    },
    MediaCardData {
      id: "m3".into(),
      name: "Mountain Dawn Still.jpg".into(),
      kind: "image".into(),
      duration: "".into(),
      resolution: "1080p".into(),
      is_live: false,
      is_preview: false,
      is_outside: false,
      transcode_pct: 0,
      bg_color_a: Color::from_rgb_u8(87, 45, 57),
      bg_color_b: Color::from_rgb_u8(87, 45, 57),
    },
    MediaCardData {
      id: "m4".into(),
      name: "Emerald Waves.mov".into(),
      kind: "video".into(),
      duration: "1:00".into(),
      resolution: "".into(),
      is_live: false,
      is_preview: false,
      is_outside: false,
      transcode_pct: 0,
      bg_color_a: Color::from_rgb_u8(12, 63, 55),
      bg_color_b: Color::from_rgb_u8(12, 63, 55),
    },
    MediaCardData {
      id: "m5".into(),
      name: "Church Logo Dark.png".into(),
      kind: "image".into(),
      duration: "".into(),
      resolution: "1080p".into(),
      is_live: false,
      is_preview: false,
      is_outside: true,
      transcode_pct: 0,
      bg_color_a: Color::from_rgb_u8(42, 37, 34),
      bg_color_b: Color::from_rgb_u8(42, 37, 34),
    },
    MediaCardData {
      id: "m6".into(),
      name: "Soft Velvet Purple.mp4".into(),
      kind: "video".into(),
      duration: "0:25".into(),
      resolution: "".into(),
      is_live: false,
      is_preview: false,
      is_outside: false,
      transcode_pct: 0,
      bg_color_a: Color::from_rgb_u8(64, 37, 91),
      bg_color_b: Color::from_rgb_u8(64, 37, 91),
    },
  ]))
}

/// Builds the demo Bible chapter (John 3, 36 verses) for BottomBin ▸ BibleTab; verses 16-18 are selected.
///
/// Only the selected verses carry text: the preview pane draws nothing else.
#[must_use]
pub fn build_demo_bible_verses() -> ModelRc<BibleVerseData> {
  let text_of = |n: i32| -> &'static str {
    match n {
      16 => "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.",
      17 => "For God sent not his Son into the world to condemn the world; but that the world through him might be saved.",
      18 => "He that believeth on him is not condemned: but he that believeth not is condemned already, because he hath not believed in the name of the only begotten Son of God.",
      _ => "",
    }
  };
  ModelRc::new(VecModel::from(
    (1..=36)
      .map(|n| BibleVerseData { verse_num: n, text: text_of(n).into(), is_selected: (16..=18).contains(&n) })
      .collect::<Vec<_>>(),
  ))
}

/// Builds the 5 built-in Templates in the order of Electron `templates.ts` (`BUILT_IN_TEMPLATES`).
///
/// `default_for` is the content type the template is the default for (React `defaultTemplates` map).
#[must_use]
pub fn build_demo_templates() -> ModelRc<TemplateCardData> {
  let card = |id: &str, name: &str, default_for: &str, is_live: bool, layout_style: &str| TemplateCardData {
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
    card("lower-third", "Lower-Third Bar", "Media Text", false, "lower-third"),
    card("default-scripture", "Scripture Centered", "Scripture", false, "scripture"),
    card("title-card", "Title + Subtitle", "Presentation", false, "title"),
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
pub fn build_demo_timers_with_names(names: &BTreeMap<String, String>) -> ModelRc<TimerRowData> {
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
      .map(|t| (t.name.to_string(), t.default_for.to_string(), t.layout_style.to_string(), t.is_live))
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
      assert_eq!((row.0.as_str(), row.1.as_str(), row.2.as_str(), row.3), want);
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
      .map(|t| (t.label.to_string(), t.display.to_string(), t.show_output, t.show_stage))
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod menubar_tests {
  use super::*;
  use slint::Model;

  /// The View menu follows React `TitleBar.tsx`: three modes, one separator, bin toggle (Ctrl+J), theme toggle.
  #[test]
  fn view_menu_matches_react_labels_shortcut_and_has_no_gallery_item() {
    let menus = build_menubar_menus(false);
    let view = (0..menus.row_count())
      .map(|i| menus.row_data(i).unwrap())
      .find(|g| g.id == "view")
      .unwrap();
    let rows: Vec<(String, String, bool)> = (0..view.items.row_count())
      .map(|i| view.items.row_data(i).unwrap())
      .map(|it| (it.label.to_string(), it.shortcut.to_string(), it.is_separator))
      .collect();
    let want = [
      ("Show Mode", "", false),
      ("Edit Mode", "", false),
      ("Stage Mode", "", false),
      ("", "", true),
      ("Toggle Bottom Bin", "Ctrl+J", false),
      ("Toggle Theme", "", false),
    ];
    assert_eq!(rows.len(), want.len());
    for (row, w) in rows.iter().zip(want) {
      assert_eq!((row.0.as_str(), row.1.as_str(), row.2), w);
    }
  }
}
