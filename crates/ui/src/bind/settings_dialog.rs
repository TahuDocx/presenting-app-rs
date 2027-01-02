//! ui::bind::settings_dialog -- Settings dialog (React `SettingsModal.tsx`): every tab as cards with rows.
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a row shows the draft; `edit` changes the draft only, except for the library folder, the search
//! index and the lock, which act at once as in React.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::media::{MediaItem, MediaKind};
use presenting_core::ports::Backend;
use presenting_core::screens::{SCREEN_NAME_MAX_LENGTH, SECOND_SCREEN_ID, second_screen};
use presenting_core::settings::{
  BackgroundPriority, CrossItemNext, EmptyBackground, EndOfDeckAction, InitialOutputMode,
  MediaClickBehavior, ScreenBackground, ScreenSettings, SongEmptySlideMode, Theme,
};
use presenting_core::shortcuts::{
  find_clicker_shortcut_conflicts, format_shortcut_label, normalize_clicker_keys,
  parse_keyboard_event_to_shortcut,
};
use serde_json::json;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::Studio;
use crate::shortcuts::{KeyChord, chord_to_event};
use crate::state::control::{
  ControlState, DangerAction, DangerConfirmRequest, SettingsDraft, SettingsTabId,
};
use crate::state::toasts::ToastTone;
use crate::{ControlWindow, SettingsBridge, SettingsCard, SettingsRow, ShortcutsBridge};

#[derive(Debug, Clone, Copy)]
enum Scope {
  Machine,
  Library,
  Mixed,
}

/// React `SETTINGS_NAV`.
const TABS: [(SettingsTabId, &str, Scope); 9] = [
  (SettingsTabId::General, "General", Scope::Mixed),
  (SettingsTabId::Display, "Display / Output", Scope::Mixed),
  (SettingsTabId::Media, "Media", Scope::Library),
  (SettingsTabId::Bible, "Bible", Scope::Library),
  (SettingsTabId::Audio, "Audio", Scope::Machine),
  (SettingsTabId::Remote, "Remote", Scope::Machine),
  (SettingsTabId::Reliability, "Reliability", Scope::Library),
  (SettingsTabId::Shortcuts, "Shortcuts", Scope::Library),
  (SettingsTabId::Clicker, "Presenter Clicker", Scope::Library),
];

const THEMES: [(Theme, &str); 2] = [
  (Theme::Dark, "Dark (Studio Default)"),
  (Theme::Light, "Light"),
];
const EMPTY_SLIDES: [(SongEmptySlideMode, &str); 4] = [
  (SongEmptySlideMode::None, "None"),
  (SongEmptySlideMode::Start, "Start of song"),
  (SongEmptySlideMode::End, "End of song"),
  (SongEmptySlideMode::Both, "Start & End"),
];
const ENDS_OF_DECK: [(EndOfDeckAction, &str); 3] = [
  (EndOfDeckAction::Stop, "Stop at last slide"),
  (EndOfDeckAction::Clear, "Clear lyrics"),
  (EndOfDeckAction::Advance, "Advance to next item"),
];
const INITIAL_OUTPUTS: [(InitialOutputMode, &str); 2] = [
  (InitialOutputMode::Black, "Black screen"),
  (InitialOutputMode::Logo, "Logo screen"),
];
const PRIORITIES: [(BackgroundPriority, &str); 2] = [
  (
    BackgroundPriority::Slide,
    "Slide background overrides media",
  ),
  (
    BackgroundPriority::Media,
    "Media Bin background stays on top",
  ),
];
const CROSS_ITEMS: [(CrossItemNext, &str); 2] = [
  (CrossItemNext::NextItem, "Show next service item preview"),
  (CrossItemNext::Blank, "Show blank at item end"),
];
const MEDIA_CLICKS: [(MediaClickBehavior, &str); 2] = [
  (
    MediaClickBehavior::SinglePreviewDoubleShow,
    "Single-click preview \u{b7} Double-click show",
  ),
  (
    MediaClickBehavior::SingleClickShow,
    "Single-click shows live immediately",
  ),
];
const EMPTY_BACKGROUNDS: [&str; 3] = ["Solid Black", "Logo Media", "Custom Media Item"];
const SCREEN_BACKGROUNDS: [&str; 4] = [
  "Same as main output",
  "Black",
  "Green (to cut out in OBS)",
  "Media Item",
];

/// What a row is; becomes `SettingsRow.kind` and the fields of that kind.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
  Select {
    options: Vec<String>,
    index: i32,
  },
  Number {
    value: i32,
    min: i32,
    max: i32,
    step: i32,
  },
  Toggle(bool),
  /// A text to type.
  Text(String),
  Button {
    text: String,
    button: String,
    icon: &'static str,
    is_busy: bool,
  },
  Path {
    has_default_button: bool,
  },
  Lock {
    has_button: bool,
  },
  Mono,
  Note,
  Detect {
    is_active: bool,
    has_keys: bool,
  },
  /// Names that can be removed; without any the label is shown.
  Chips(Vec<String>),
  /// The label as a warning with these lines.
  Warning(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
  key: &'static str,
  label: String,
  /// Small text under the label.
  hint: &'static str,
  kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
struct Card {
  title: &'static str,
  rows: Vec<Row>,
}

thread_local! {
  /// The cards on screen; one Control window per UI thread, `wire` resets it.
  static SHOWN: RefCell<Vec<Card>> = const { RefCell::new(Vec::new()) };
}

fn row(key: &'static str, label: impl Into<String>, kind: Kind) -> Row {
  Row {
    key,
    label: label.into(),
    hint: "",
    kind,
  }
}

fn index_of(at: Option<usize>) -> i32 {
  at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1)
}

fn select<T: PartialEq>(options: &[(T, &str)], value: &T) -> Kind {
  Kind::Select {
    options: options
      .iter()
      .map(|(_, label)| (*label).to_string())
      .collect(),
    index: index_of(options.iter().position(|(option, _)| option == value)),
  }
}

/// The value of option `index`, for a setting of type `T`.
fn pick<T: Copy>(options: &[(T, &str)], index: i32, into: &mut T) {
  let option = usize::try_from(index).ok().and_then(|at| options.get(at));
  if let Some((value, _)) = option {
    *into = *value;
  }
}

fn number(value: u32, min: i32, max: i32, step: i32) -> Kind {
  Kind::Number {
    value: i32::try_from(value).unwrap_or(max),
    min,
    max,
    step,
  }
}

/// Images and videos, which can stand behind an empty output.
fn visual_media(state: &ControlState) -> Vec<&MediaItem> {
  let items = state.media_items.iter();
  items
    .filter(|item| matches!(item.record.kind, MediaKind::Image | MediaKind::Video))
    .collect()
}

/// `item` as a `BackgroundSpec`.
fn media_spec(item: &MediaItem) -> serde_json::Value {
  if item.record.kind == MediaKind::Video {
    json!({"kind": "video", "src": item.media_url, "fit": "cover", "muted": true, "loop": true})
  } else {
    json!({"kind": "image", "src": item.media_url, "fit": "cover"})
  }
}

fn search_index_row(state: &ControlState) -> Row {
  let button = if state.is_rebuilding_index {
    "Rebuilding\u{2026}"
  } else {
    "Rebuild Search Index"
  };
  let kind = Kind::Button {
    text: String::new(),
    button: button.to_string(),
    icon: "refresh",
    is_busy: state.is_rebuilding_index,
  };
  row("searchIndex", "Full-Text Search Index (FTS5)", kind)
}

fn general(state: &ControlState, draft: &SettingsDraft) -> Vec<Card> {
  let library = &draft.library;
  let folder = draft.machine.library_folder.as_deref();
  vec![
    Card {
      title: "LIBRARY LOCATION (THIS COMPUTER)",
      rows: vec![
        row(
          "libraryFolder",
          folder.unwrap_or("Default application data folder"),
          Kind::Path {
            has_default_button: folder.is_some(),
          },
        ),
        search_index_row(state),
      ],
    },
    Card {
      title: "STUDIO & SONG DEFAULTS (PORTABLE)",
      rows: vec![
        row("theme", "Appearance Theme", select(&THEMES, &library.theme)),
        row(
          "maxLinesPerSlide",
          "Default Max Lines per Slide",
          number(library.max_lines_per_slide, 1, 16, 1),
        ),
        row(
          "defaultSongEmptySlide",
          "Default Song Empty Slide",
          select(&EMPTY_SLIDES, &library.default_song_empty_slide),
        ),
        row(
          "autoShrinkMinPt",
          "Auto-Shrink Minimum Size (pt)",
          number(library.auto_shrink_min_pt, 8, 72, 1),
        ),
        row(
          "endOfDeckAction",
          "End of Deck Behavior",
          select(&ENDS_OF_DECK, &library.end_of_deck_action),
        ),
        row(
          "confirmOnDelete",
          "Confirm before deleting items",
          Kind::Toggle(library.confirm_on_delete),
        ),
        row(
          "reopenLastOnStartup",
          "Reopen last Service Plan on startup",
          Kind::Toggle(library.reopen_last_on_startup),
        ),
      ],
    },
  ]
}

/// The displays after an "automatic" option.
fn display_kind(state: &ControlState, automatic: &str, chosen: Option<&str>) -> Kind {
  let labels = state.displays.iter().map(|display| display.label.clone());
  let at = chosen.map_or(Some(0), |id| {
    let at = state.displays.iter().position(|display| display.id == id);
    at.map(|at| at + 1)
  });
  Kind::Select {
    options: std::iter::once(automatic.to_string())
      .chain(labels)
      .collect(),
    index: index_of(at),
  }
}

/// The card of the second audience output, or the button that adds it (M12).
fn second_output(state: &ControlState, draft: &SettingsDraft) -> Card {
  let title = "SECOND AUDIENCE OUTPUT (THIS COMPUTER)";
  let button = |key, label: &str, button: &str| {
    let kind = Kind::Button {
      text: String::new(),
      button: button.to_string(),
      icon: "",
      is_busy: false,
    };
    row(key, label, kind)
  };
  let Some(screen) = second_screen(&draft.machine) else {
    let add = Row {
      hint: "The same live slide with a look of its own, for example a lower third for a livestream.",
      ..button(
        "addScreen",
        "Livestream, overflow room or lobby",
        "Add Output",
      )
    };
    return Card {
      title,
      rows: vec![add],
    };
  };
  let same = || std::iter::once("Same as main output".to_string());
  let templates = state.templates.iter();
  let template_at = screen.template_id.as_deref().map_or(Some(0), |id| {
    let at = templates.clone().position(|template| template.id == id);
    at.map(|at| at + 1)
  });
  let mut rows = vec![
    row("screenName", "Name", Kind::Text(screen.name.clone())),
    row(
      "screenEnabled",
      "Open together with the main output",
      Kind::Toggle(screen.enabled),
    ),
    Row {
      hint: "OBS gets the picture also while Control covers the window.",
      ..row(
        "screenMonitor",
        "Display",
        display_kind(
          state,
          "Window (OBS can capture it)",
          screen.monitor.as_deref(),
        ),
      )
    },
    row(
      "screenTemplate",
      "Template",
      Kind::Select {
        options: same().chain(templates.map(|t| t.name.clone())).collect(),
        index: index_of(template_at),
      },
    ),
    row(
      "screenBackground",
      "Background",
      Kind::Select {
        options: SCREEN_BACKGROUNDS.map(str::to_string).into(),
        index: match screen.background {
          None => 0,
          Some(ScreenBackground::Black) => 1,
          Some(ScreenBackground::Green) => 2,
          Some(ScreenBackground::Media { .. }) => 3,
        },
      },
    ),
  ];
  if let Some(ScreenBackground::Media { media }) = &screen.background {
    let kind = media_kind(state, media);
    rows.push(row("screenBackgroundMedia", "Background Media Item", kind));
  }
  rows.push(row(
    "screenOwnSafeArea",
    "Title-safe inset of its own",
    Kind::Toggle(screen.safe_area_pct.is_some()),
  ));
  if let Some(pct) = screen.safe_area_pct {
    rows.push(row(
      "screenSafeAreaPct",
      "Title-Safe Foreground Inset (%)",
      safe_area_kind(pct),
    ));
  }
  rows.push(button("removeScreen", "", "Remove Output"));
  Card { title, rows }
}

fn safe_area_kind(pct: f64) -> Kind {
  Kind::Number {
    value: pct.round().clamp(0.0, 15.0) as i32,
    min: 0,
    max: 15,
    step: 1,
  }
}

/// The images and videos of the library with the one of `media` chosen.
fn media_kind(state: &ControlState, media: &serde_json::Value) -> Kind {
  let items = visual_media(state);
  if items.is_empty() {
    return Kind::Button {
      text: "Import an image/video in Media first".to_string(),
      button: String::new(),
      icon: "",
      is_busy: false,
    };
  }
  let src = media.get("src").and_then(|src| src.as_str());
  let at = items
    .iter()
    .position(|item| Some(item.media_url.as_str()) == src);
  Kind::Select {
    options: items.iter().map(|item| item.record.name.clone()).collect(),
    index: index_of(at),
  }
}

fn display(state: &ControlState, draft: &SettingsDraft) -> Vec<Card> {
  let (machine, library) = (&draft.machine, &draft.library);
  let monitor =
    |chosen: &Option<String>, automatic| display_kind(state, automatic, chosen.as_deref());
  let next_free = "Automatic (next free display)";
  let mut behavior = vec![
    row(
      "initialOutput",
      "Initial Output on Startup",
      select(&INITIAL_OUTPUTS, &library.initial_output),
    ),
    row(
      "backgroundPriority",
      "Background Priority",
      select(&PRIORITIES, &library.background_priority),
    ),
    row(
      "emptyBackground",
      "Empty Background Fallback",
      Kind::Select {
        options: EMPTY_BACKGROUNDS.map(str::to_string).into(),
        index: match library.empty_background {
          EmptyBackground::Black => 0,
          EmptyBackground::Logo => 1,
          EmptyBackground::Media { .. } => 2,
        },
      },
    ),
  ];
  if let EmptyBackground::Media { media } = &library.empty_background {
    let kind = media_kind(state, media);
    behavior.push(row("emptyBackgroundMedia", "Fallback Media Item", kind));
  }
  behavior.push(row(
    "crossItemNext",
    "Stage Cross-Item Next Preview",
    select(&CROSS_ITEMS, &library.cross_item_next),
  ));
  vec![
    Card {
      title: "MONITOR & SAFE AREA (THIS COMPUTER)",
      rows: vec![
        row(
          "outputMonitor",
          "Audience Output Display",
          monitor(&machine.output_monitor, "Automatic (non-primary display)"),
        ),
        row(
          "stageMonitor",
          "Stage Display",
          monitor(&machine.stage_monitor, next_free),
        ),
        row(
          "confidenceMonitor",
          "Confidence Display",
          monitor(&machine.confidence_monitor, next_free),
        ),
        row(
          "safeAreaPct",
          "Title-Safe Foreground Inset (%)",
          safe_area_kind(machine.safe_area_pct),
        ),
      ],
    },
    second_output(state, draft),
    Card {
      title: "OUTPUT BEHAVIOR (PORTABLE)",
      rows: behavior,
    },
  ]
}

fn media(state: &ControlState, draft: &SettingsDraft) -> Vec<Card> {
  let library = &draft.library;
  let folder = library.media_folder.as_deref();
  let has_logo = library.logo_media.is_some();
  let logo = Kind::Button {
    text: if has_logo {
      "Custom media set"
    } else {
      "Built-in LOGO badge"
    }
    .to_string(),
    button: if has_logo { "Clear Logo" } else { "" }.to_string(),
    icon: "",
    is_busy: false,
  };
  vec![Card {
    title: "MEDIA BIN SETTINGS (PORTABLE)",
    rows: vec![
      row(
        "mediaFolder",
        folder.unwrap_or("Default (<library>/media)"),
        Kind::Path {
          has_default_button: folder.is_some(),
        },
      ),
      row(
        "mediaClickBehavior",
        "Thumbnail Click Behavior",
        select(&MEDIA_CLICKS, &library.media_click_behavior),
      ),
      row("logoMedia", "Logo Screen Media", logo),
      search_index_row(state),
    ],
  }]
}

fn bible(draft: &SettingsDraft) -> Vec<Card> {
  let library = &draft.library;
  vec![Card {
    title: "SCRIPTURE DISPLAY (PORTABLE)",
    rows: vec![
      row(
        "versesPerSlide",
        "Default Verses per Slide",
        number(library.verses_per_slide, 1, 10, 1),
      ),
      row(
        "showVerseNumbers",
        "Show Superscript Verse Numbers",
        Kind::Toggle(library.show_verse_numbers),
      ),
    ],
  }]
}

fn reliability(state: &ControlState, draft: &SettingsDraft) -> Vec<Card> {
  let library = &draft.library;
  let lock = &state.library_lock;
  let status = match (lock.read_only, lock.stale) {
    (true, true) => "Locked (stale lock detected \u{2014} read-only)",
    (true, false) => "Locked by another instance (read-only)",
    (false, _) => "Writable \u{2014} this instance holds library.lock",
  };
  let has_button = lock.read_only;
  let mut rows = vec![row("lock", status, Kind::Lock { has_button })];
  if let Some(holder) = &lock.holder {
    let text = format!(
      "Holder: {}@{} (PID {})",
      holder.user, holder.host, holder.pid
    );
    rows.push(row("holder", text, Kind::Mono));
  }
  vec![
    Card {
      title: "AUTOSAVE & BACKUPS (PORTABLE)",
      rows: vec![
        row(
          "autosaveIntervalMs",
          "Autosave Interval (ms)",
          number(library.autosave_interval_ms, 250, 60_000, 250),
        ),
        row(
          "backupKeepN",
          "Close-Backups to Retain",
          number(library.backup_keep_n, 1, 100, 1),
        ),
      ],
    },
    Card {
      title: "ADVISORY LIBRARY LOCK",
      rows,
    },
  ]
}

fn clicker(state: &ControlState, draft: &SettingsDraft, is_mac: bool) -> Vec<Card> {
  let clicker = &draft.library.clicker_rejection;
  let is_active = state.clicker_detect_active;
  let names = clicker.keys.iter();
  let names = names
    .map(|key| format_shortcut_label(key, is_mac))
    .collect();
  let mut rows = vec![
    Row {
      hint: "While on, detected clicker keys are ignored everywhere in Presenting App.",
      ..row(
        "clickerEnabled",
        "Ignore Presenter Clicker Keys",
        Kind::Toggle(clicker.enabled),
      )
    },
    row(
      "clickerDetect",
      if is_active {
        "Press clicker buttons\u{2026} (Esc to stop)"
      } else {
        "Detect Clicker Keys"
      },
      Kind::Detect {
        is_active,
        has_keys: !clicker.keys.is_empty(),
      },
    ),
    row(
      "clickerKeys",
      "No clicker keys detected yet. Click \u{201c}Detect Clicker Keys\u{201d} and press Next / Prev / \
       Blank on the speaker's clicker.",
      Kind::Chips(names),
    ),
  ];
  let conflicts = find_clicker_shortcut_conflicts(&clicker.keys, &state.shortcuts);
  if !conflicts.is_empty() {
    let lines = conflicts.iter().map(|conflict| {
      format!(
        "{} \u{2014} {} (rebind shortcut or turn off rejection while operating)",
        format_shortcut_label(&conflict.binding, is_mac),
        conflict.action_label
      )
    });
    let title = "Conflicts with active Keyboard Shortcuts";
    rows.push(row(
      "clickerConflicts",
      title,
      Kind::Warning(lines.collect()),
    ));
  }
  vec![Card {
    title: "PRESENTER CLICKER REJECTION \u{2014} TIER 1 (KEY-LEVEL)",
    rows,
  }]
}

/// While the Presenter Clicker tab detects keys, take this one; true when it did. Escape ends the detection.
pub(super) fn detect_clicker_key(
  studio: &Studio,
  chord: &KeyChord,
  is_repeat: bool,
  is_mac: bool,
) -> bool {
  let is_active = studio.state.try_borrow();
  if !is_active.is_ok_and(|state| state.clicker_detect_active) {
    return false;
  }
  let has_modifier = chord.ctrl || chord.shift || chord.alt || chord.meta;
  if chord.key == "Escape" && !has_modifier {
    studio.dispatch(|state, _| state.set_clicker_detect_active(false));
    return true;
  }
  let binding = parse_keyboard_event_to_shortcut(&chord_to_event(chord), is_mac);
  if let Some(binding) = binding.filter(|_| !is_repeat) {
    studio.dispatch(|state, _| {
      if let Some(draft) = &mut state.settings_draft {
        let keys = &mut draft.library.clicker_rejection.keys;
        keys.push(binding);
        *keys = normalize_clicker_keys(keys);
      }
    });
  }
  true
}

/// A card with only a text.
fn note(title: &'static str, text: &str) -> Vec<Card> {
  vec![Card {
    title,
    rows: vec![row("note", text, Kind::Note)],
  }]
}

fn cards(state: &ControlState, draft: &SettingsDraft, is_mac: bool) -> Vec<Card> {
  match state.settings_active_tab {
    SettingsTabId::General => general(state, draft),
    SettingsTabId::Display => display(state, draft),
    SettingsTabId::Media => media(state, draft),
    SettingsTabId::Bible => bible(draft),
    // React's text names its Web Audio host; here the sound comes from the app itself.
    SettingsTabId::Audio => note(
      "AUDIO ENGINE (THIS COMPUTER)",
      "All live background audio plays through Control, so Output windows never double-play audio. Full audio \
       queue fade curves and output device routing arrive in M21 / M34.1.",
    ),
    SettingsTabId::Reliability => reliability(state, draft),
    // Their own components: `ShortcutEditor` and `RemoteSettings`.
    SettingsTabId::Shortcuts | SettingsTabId::Remote => Vec::new(),
    SettingsTabId::Clicker => clicker(state, draft, is_mac),
  }
}

/// Change setting `key` of the second output; false when it is a setting of something else.
fn edit_screen(state: &mut ControlState, key: &str, value: i32) -> bool {
  let at = usize::try_from(value).ok().and_then(|at| at.checked_sub(1));
  let monitor = at.and_then(|at| state.displays.get(at));
  let monitor = monitor.map(|display| display.id.clone());
  let template = at.and_then(|at| state.templates.get(at));
  let template = template.map(|template| template.id.clone());
  let media = {
    let at = if key == "screenBackground" { 0 } else { value };
    let items = visual_media(state);
    let item = usize::try_from(at).ok().and_then(|at| items.get(at));
    item.map(|item| media_spec(item))
  };
  let Some(draft) = &mut state.settings_draft else {
    return false;
  };
  let main_safe_area = draft.machine.safe_area_pct;
  let mut screens = draft.machine.screens.iter_mut();
  let Some(screen) = screens.find(|screen| screen.id == SECOND_SCREEN_ID) else {
    return false;
  };
  match key {
    "screenEnabled" => screen.enabled = value != 0,
    "screenMonitor" => screen.monitor = monitor,
    "screenTemplate" => screen.template_id = template,
    "screenBackground" if value == 0 => screen.background = None,
    "screenBackground" if value == 1 => screen.background = Some(ScreenBackground::Black),
    "screenBackground" if value == 2 => screen.background = Some(ScreenBackground::Green),
    // Without an image or a video the old choice stays.
    "screenBackground" | "screenBackgroundMedia" => {
      if let Some(media) = media {
        screen.background = Some(ScreenBackground::Media { media });
      }
    }
    "screenOwnSafeArea" => screen.safe_area_pct = (value != 0).then_some(main_safe_area),
    "screenSafeAreaPct" => screen.safe_area_pct = Some(f64::from(value)),
    _ => return false,
  }
  true
}

/// Change setting `key` of the draft; `value` is an option, a number or 0 and 1.
fn edit(state: &mut ControlState, key: &str, value: i32) {
  if edit_screen(state, key, value) {
    return;
  }
  let display = |state: &ControlState| {
    let at = usize::try_from(value).ok().and_then(|at| at.checked_sub(1));
    let display = at.and_then(|at| state.displays.get(at));
    display.map(|display| display.id.clone())
  };
  let monitor = display(state);
  let media = {
    let items = visual_media(state);
    let at = if key == "emptyBackground" { 0 } else { value };
    let at = usize::try_from(at).ok();
    at.and_then(|at| items.get(at)).map(|item| media_spec(item))
  };
  let Some(draft) = &mut state.settings_draft else {
    return;
  };
  let (machine, library) = (&mut draft.machine, &mut draft.library);
  let is_on = value != 0;
  let count = u32::try_from(value).unwrap_or(0);
  match key {
    "theme" => pick(&THEMES, value, &mut library.theme),
    "maxLinesPerSlide" => library.max_lines_per_slide = count,
    "defaultSongEmptySlide" => pick(&EMPTY_SLIDES, value, &mut library.default_song_empty_slide),
    "autoShrinkMinPt" => library.auto_shrink_min_pt = count,
    "endOfDeckAction" => pick(&ENDS_OF_DECK, value, &mut library.end_of_deck_action),
    "confirmOnDelete" => library.confirm_on_delete = is_on,
    "reopenLastOnStartup" => library.reopen_last_on_startup = is_on,
    "outputMonitor" => machine.output_monitor = monitor,
    "stageMonitor" => machine.stage_monitor = monitor,
    "confidenceMonitor" => machine.confidence_monitor = monitor,
    "safeAreaPct" => machine.safe_area_pct = f64::from(value),
    "initialOutput" => pick(&INITIAL_OUTPUTS, value, &mut library.initial_output),
    "backgroundPriority" => pick(&PRIORITIES, value, &mut library.background_priority),
    "emptyBackground" if value == 0 => library.empty_background = EmptyBackground::Black,
    "emptyBackground" if value == 1 => library.empty_background = EmptyBackground::Logo,
    // Without an image or a video the old choice stays.
    "emptyBackground" | "emptyBackgroundMedia" => {
      if let Some(media) = media {
        library.empty_background = EmptyBackground::Media { media };
      }
    }
    "crossItemNext" => pick(&CROSS_ITEMS, value, &mut library.cross_item_next),
    "mediaClickBehavior" => pick(&MEDIA_CLICKS, value, &mut library.media_click_behavior),
    "versesPerSlide" => library.verses_per_slide = count,
    "showVerseNumbers" => library.show_verse_numbers = is_on,
    "autosaveIntervalMs" => library.autosave_interval_ms = count,
    "backupKeepN" => library.backup_keep_n = count,
    "clickerEnabled" => library.clicker_rejection.enabled = is_on,
    _ => {}
  }
}

/// Ask for a folder; an error of the file dialog changes nothing, as in React.
fn pick_folder(be: &dyn Backend, title: &str, start: Option<&str>) -> Option<String> {
  be.pick_folder(Some(title), start).ok().flatten()
}

fn press_button(studio: &Studio, state: &mut ControlState, be: &dyn Backend, key: &str) {
  match key {
    "libraryFolder" => {
      let start = state.settings.machine.library_folder.clone();
      if let Some(folder) = pick_folder(be, "Choose Library Folder", start.as_deref()) {
        state.relocate_library_folder(be, Some(&folder));
      }
    }
    "mediaFolder" => {
      let draft = state.settings_draft.as_mut();
      if let Some(library) = draft.map(|draft| &mut draft.library)
        && let Some(folder) =
          pick_folder(be, "Choose Media Folder", library.media_folder.as_deref())
      {
        library.media_folder = Some(folder);
      }
    }
    "logoMedia" => {
      if let Some(draft) = &mut state.settings_draft {
        draft.library.logo_media = None;
      }
    }
    "addScreen" => {
      if let Some(draft) = &mut state.settings_draft {
        let screen = ScreenSettings::new(SECOND_SCREEN_ID, "Livestream");
        draft.machine.screens.push(screen);
      }
    }
    "removeScreen" => {
      if let Some(draft) = &mut state.settings_draft {
        let screens = &mut draft.machine.screens;
        screens.retain(|screen| screen.id != SECOND_SCREEN_ID);
      }
    }
    "searchIndex" => studio.rebuild_search_index(state),
    "clickerDetect" => state.set_clicker_detect_active(!state.clicker_detect_active),
    "lock" => {
      let request = DangerConfirmRequest {
        title: "Override Library Lock".to_string(),
        description: "Do you really want to force-override library.lock and enable editing?"
          .to_string(),
        detail: Some(
          "Only override if no other computer or app instance is currently writing to this library \
           folder."
            .to_string(),
        ),
        confirm_label: "Override Lock".to_string(),
        cancel_label: None,
        always_prompt: true,
        action: DangerAction::OverrideLibraryLock,
      };
      state.request_danger_confirm_and_run(be, request);
    }
    _ => {}
  }
}

impl Studio {
  fn rebuild_search_index(&self, state: &mut ControlState) {
    if std::mem::replace(&mut state.is_rebuilding_index, true) {
      return;
    }
    self.background(
      |be| be.rebuild_search_index(),
      |state, be, result| {
        state.is_rebuilding_index = false;
        match result {
          Ok(done) => {
            let detail = format!(
              "{} songs, {} presentations in {} ms",
              done.songs_indexed, done.presentations_indexed, done.duration_ms
            );
            let title = "Search index rebuilt";
            state
              .toasts
              .push_toast(ToastTone::Info, title, Some(&detail));
          }
          Err(err) => {
            let message = Some("Failed to rebuild search index");
            state
              .toasts
              .report_app_error(be, &err, message, state.now_ms);
          }
        }
      },
    );
  }
}

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  SHOWN.take();
  let bridge = window.global::<SettingsBridge>();
  let names = TABS.map(|(_, name, _)| SharedString::from(name));
  bridge.set_tabs(ModelRc::new(VecModel::from(names.to_vec())));
  let st = Rc::clone(studio);
  bridge.on_tab_selected(move |index| {
    let tab = usize::try_from(index).ok().and_then(|at| TABS.get(at));
    if let Some((tab, ..)) = tab.copied() {
      st.dispatch(move |state, be| {
        state.set_settings_active_tab(tab);
        if tab == SettingsTabId::Remote {
          state.load_remote_status(be);
        }
      });
    }
  });
  let st = Rc::clone(studio);
  bridge.on_edited(move |key, value| st.dispatch(move |state, _| edit(state, &key, value)));
  let st = Rc::clone(studio);
  bridge.on_renamed(move |_, name| {
    st.dispatch(move |state, _| {
      let draft = state.settings_draft.as_mut();
      let screens = draft.map(|draft| draft.machine.screens.iter_mut());
      let screen = screens.and_then(|mut all| all.find(|screen| screen.id == SECOND_SCREEN_ID));
      if let Some(screen) = screen {
        screen.name = name.chars().take(SCREEN_NAME_MAX_LENGTH).collect();
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_button_clicked(move |key| {
    let studio = Rc::clone(&st);
    st.dispatch(move |state, be| press_button(&studio, state, be, &key));
  });
  let st = Rc::clone(studio);
  bridge.on_second_clicked(move |key| {
    st.dispatch(move |state, be| match key.as_str() {
      "libraryFolder" => {
        state.relocate_library_folder(be, None);
      }
      "clickerDetect" => {
        if let Some(draft) = &mut state.settings_draft {
          draft.library.clicker_rejection.keys.clear();
        }
      }
      _ => {
        if let Some(draft) = &mut state.settings_draft {
          draft.library.media_folder = None;
        }
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_chip_removed(move |_, index| {
    st.dispatch(move |state, _| {
      let draft = state.settings_draft.as_mut();
      let keys = draft.map(|draft| &mut draft.library.clicker_rejection.keys);
      if let (Some(keys), Ok(at)) = (keys, usize::try_from(index))
        && at < keys.len()
      {
        keys.remove(at);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_apply_clicked(move || st.dispatch(|state, be| state.commit_settings(be, false)));
  let st = Rc::clone(studio);
  bridge.on_ok_clicked(move || st.dispatch(|state, be| state.commit_settings(be, true)));
  let st = Rc::clone(studio);
  bridge.on_closed(move || st.dispatch(|state, _| state.close_settings_modal()));
}

fn texts(all: &[String]) -> ModelRc<SharedString> {
  let all: Vec<SharedString> = all.iter().map(SharedString::from).collect();
  ModelRc::new(VecModel::from(all))
}

fn slint_row(row: &Row) -> SettingsRow {
  let base = SettingsRow {
    key: row.key.into(),
    label: row.label.as_str().into(),
    hint: row.hint.into(),
    ..SettingsRow::default()
  };
  match &row.kind {
    Kind::Select { options, index } => SettingsRow {
      kind: "select".into(),
      options: texts(options),
      index: *index,
      ..base
    },
    Kind::Detect {
      is_active,
      has_keys,
    } => SettingsRow {
      kind: "detect".into(),
      value: i32::from(*is_active),
      second: if *has_keys { "Clear Keys" } else { "" }.into(),
      ..base
    },
    Kind::Chips(names) => SettingsRow {
      kind: "chips".into(),
      options: texts(names),
      ..base
    },
    Kind::Warning(lines) => SettingsRow {
      kind: "warning".into(),
      options: texts(lines),
      ..base
    },
    Kind::Number {
      value,
      min,
      max,
      step,
    } => SettingsRow {
      kind: "number".into(),
      value: *value,
      min: *min,
      max: *max,
      step: *step,
      ..base
    },
    Kind::Toggle(is_on) => SettingsRow {
      kind: "toggle".into(),
      value: i32::from(*is_on),
      ..base
    },
    Kind::Text(typed) => SettingsRow {
      kind: "text".into(),
      typed: typed.into(),
      ..base
    },
    Kind::Button {
      text,
      button,
      icon,
      is_busy,
    } => SettingsRow {
      kind: "button".into(),
      text: text.into(),
      button: button.into(),
      icon: (*icon).into(),
      disabled: *is_busy,
      ..base
    },
    Kind::Path { has_default_button } => SettingsRow {
      kind: "path".into(),
      button: "Change Folder\u{2026}".into(),
      icon: "folder".into(),
      second: if *has_default_button {
        "Use Default"
      } else {
        ""
      }
      .into(),
      ..base
    },
    Kind::Lock { has_button } => SettingsRow {
      kind: "lock".into(),
      button: if *has_button { "Override Lock" } else { "" }.into(),
      ..base
    },
    Kind::Mono => SettingsRow {
      kind: "mono".into(),
      ..base
    },
    Kind::Note => SettingsRow {
      kind: "note".into(),
      ..base
    },
  }
}

/// The same cards with the same rows: only values differ.
fn has_same_shape(old: &[Card], new: &[Card]) -> bool {
  let shape = |cards: &[Card]| -> Vec<(&'static str, Vec<&'static str>)> {
    let keys = |card: &Card| card.rows.iter().map(|row| row.key).collect();
    cards.iter().map(|card| (card.title, keys(card))).collect()
  };
  shape(old) == shape(new)
}

/// Show `new`; rows that stay keep their controls, with the focus in them.
fn show_cards(bridge: &SettingsBridge<'_>, new: Vec<Card>) {
  SHOWN.with_borrow_mut(|old| {
    if has_same_shape(old, &new) {
      for (card, (old, new)) in bridge.get_cards().iter().zip(old.iter().zip(&new)) {
        for (at, (old, new)) in old.rows.iter().zip(&new.rows).enumerate() {
          if old != new {
            card.rows.set_row_data(at, slint_row(new));
          }
        }
      }
    } else {
      let cards: Vec<_> = new
        .iter()
        .map(|card| SettingsCard {
          title: card.title.into(),
          rows: ModelRc::new(VecModel::from(
            card.rows.iter().map(slint_row).collect::<Vec<_>>(),
          )),
        })
        .collect();
      bridge.set_cards(ModelRc::new(VecModel::from(cards)));
    }
    *old = new;
  });
}

/// Copy the draft to the dialog.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<SettingsBridge>();
  let at = TABS
    .iter()
    .position(|(tab, ..)| *tab == state.settings_active_tab)
    .unwrap_or(0);
  let is_open = state.settings_modal_open;
  if bridge.get_open() != is_open || bridge.get_tab() != index_of(Some(at)) {
    window.global::<ShortcutsBridge>().set_recording(-1);
  }
  let draft = state.settings_draft.as_ref();
  let Some(draft) = draft.filter(|_| is_open) else {
    bridge.set_open(false);
    return;
  };
  let (tab, _, scope) = TABS[at];
  bridge.set_tab(index_of(Some(at)));
  bridge.set_is_shortcuts(tab == SettingsTabId::Shortcuts);
  let (badge, detail) = match scope {
    Scope::Machine => (
      "This computer",
      "Saved on this computer (settings.machine.json)",
    ),
    Scope::Library => (
      "Library (portable)",
      "Saved in library folder (settings.library.json)",
    ),
    Scope::Mixed => (
      "Computer & Library",
      "Machine settings stay local \u{b7} Library defaults travel with library folder",
    ),
  };
  bridge.set_scope(badge.into());
  bridge.set_scope_detail(detail.into());
  bridge.set_has_changes(state.settings_have_changes());
  show_cards(&bridge, cards(state, draft, window.get_is_macos()));
  bridge.set_revision(bridge.get_revision().wrapping_add(1));
  bridge.set_open(true);
}
