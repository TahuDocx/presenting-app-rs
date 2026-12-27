//! presenting_core::group_colors -- Section-type registry and colour lookup.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same lookup and fallbacks as presenting-app `render/group-colors.ts`.

use crate::js_text::js_trim;
use serde::{Deserialize, Serialize};

use crate::content::{DeckItem, Section, Slide, Song};
use crate::lyrics::{DeckMeta, format_deck_copyright};
use crate::remote_model::{RemoteDeckGroup, RemoteDeckSlide, RemoteDeckSnapshot};
use crate::settings::EndOfDeckAction;
use crate::types::{
  OutputArrangementSection, OutputDeckArrangement, OutputDeckSection, SlideContent,
};

/// One section type of `sectiontypes.json` (same camelCase keys as presenting-app).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionTypeDef {
  /// Stable id, e.g. `verse`.
  pub id: String,
  /// Display label, e.g. `Verse`.
  pub label: String,
  /// Design token name, e.g. `--section-verse`.
  pub color_token: String,
  /// User colour such as `#ff0000`; blank or `None` means "use the token".
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub custom_color: Option<String>,
}

/// Colour of a section type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionColor {
  /// The user's colour, trimmed (React returns it as is).
  Custom(String),
  /// The token name (React returns `var(<token>)`).
  Token(String),
}

/// The 8 built-in types in React's order: verse, chorus, bridge, pre-chorus, tag, intro, outro, other.
#[must_use]
pub fn default_section_types() -> Vec<SectionTypeDef> {
  const TYPES: &[(&str, &str)] = &[
    ("verse", "Verse"),
    ("chorus", "Chorus"),
    ("bridge", "Bridge"),
    ("pre-chorus", "Pre-Chorus"),
    ("tag", "Tag"),
    ("intro", "Intro"),
    ("outro", "Outro"),
    ("other", "Other"),
  ];

  TYPES
    .iter()
    .map(|(id, label)| SectionTypeDef {
      id: id.to_string(),
      label: label.to_string(),
      color_token: format!("--section-{id}"),
      custom_color: None,
    })
    .collect()
}

/// Type whose id or label equals `type_id` (trimmed, any case); else the registry's `other`;
/// else the built-in `other`. An empty `registry` means the built-in list.
#[must_use]
pub fn resolve_section_type(type_id: &str, registry: &[SectionTypeDef]) -> SectionTypeDef {
  let defaults = default_section_types();
  let source: &[SectionTypeDef] = if registry.is_empty() {
    &defaults
  } else {
    registry
  };
  let needle = js_trim(type_id).to_lowercase();
  let named = |item: &&SectionTypeDef, name: &str| {
    item.id.to_lowercase() == name || item.label.to_lowercase() == name
  };
  source
    .iter()
    .find(|item| named(item, &needle))
    .or_else(|| source.iter().find(|item| named(item, "other")))
    .cloned()
    .unwrap_or_else(|| SectionTypeDef {
      id: "other".to_string(),
      label: "Other".to_string(),
      color_token: "--section-other".to_string(),
      custom_color: None,
    })
}

/// Colour of the type `resolve_section_type` finds: `Custom` when its trimmed `custom_color` is
/// not empty, else `Token(color_token)`.
#[must_use]
pub fn section_color(type_id: &str, registry: &[SectionTypeDef]) -> SectionColor {
  let found = resolve_section_type(type_id, registry);
  match found.custom_color.as_deref().map(js_trim) {
    Some(custom) if !custom.is_empty() => SectionColor::Custom(custom.to_string()),
    _ => SectionColor::Token(found.color_token),
  }
}

/// CSS colour of a section type (`getSectionColorVar`): the trimmed custom colour, else `var(<token>)`.
#[must_use]
pub fn section_color_css(type_id: &str, registry: &[SectionTypeDef]) -> String {
  match section_color(type_id, registry) {
    SectionColor::Custom(css) => css,
    SectionColor::Token(token) => format!("var({token})"),
  }
}

/// Sections in arrangement order. No or empty `deck.arrangement`: every section in deck order.
/// Else each entry picks the first section whose id equals the entry exactly, otherwise the first
/// whose label lowercased equals the entry trimmed and lowercased; unmatched entries are skipped;
/// one section may appear several times.
#[must_use]
pub fn resolve_ordered_sections(deck: &DeckItem) -> Vec<&Section> {
  let arrangement = match deck.arrangement.as_deref() {
    Some(list) if !list.is_empty() => list,
    _ => return deck.sections.iter().collect(),
  };
  arrangement
    .iter()
    .filter_map(|entry| {
      let wanted = js_trim(entry).to_lowercase();
      deck
        .sections
        .iter()
        .find(|sec| sec.id == *entry)
        .or_else(|| {
          deck
            .sections
            .iter()
            .find(|sec| sec.label.to_lowercase() == wanted)
        })
    })
    .collect()
}

/// One jump target per non-empty section of the ordered deck. `index` is the flat index of the
/// section's first slide, `active` is true when `active_slide_index` is inside the section's slide
/// range. `None` deck gives an empty list.
#[must_use]
pub fn build_output_deck_sections(
  deck: Option<&DeckItem>,
  section_types: &[SectionTypeDef],
  active_slide_index: Option<usize>,
) -> Vec<OutputDeckSection> {
  let Some(deck) = deck else {
    return Vec::new();
  };
  let mut result = Vec::new();
  let mut cursor: usize = 0;
  for section in resolve_ordered_sections(deck) {
    let start = cursor;
    let end = cursor + section.slides.len();
    if !section.slides.is_empty() {
      result.push(OutputDeckSection {
        index: u32::try_from(start).unwrap_or(u32::MAX),
        label: section.label.clone(),
        section_type: section.section_type.clone(),
        color_css: section_color_css(&section.section_type, section_types),
        active: active_slide_index.is_some_and(|i| (start..end).contains(&i)),
      });
    }
    cursor = end;
  }
  result
}

/// Arrangement metadata for remotes; `None` for no song or a song without sections.
/// `read_only` true gives `read_only: Some(true)`, false gives `None`.
#[must_use]
pub fn build_output_deck_arrangement(
  song: Option<&Song>,
  section_types: &[SectionTypeDef],
  read_only: bool,
) -> Option<OutputDeckArrangement> {
  let song = song?;
  if song.sections.is_empty() {
    return None;
  }
  let available_sections = song
    .sections
    .iter()
    .map(|section| OutputArrangementSection {
      label: section.label.clone(),
      section_type: section.section_type.clone(),
      color_css: section_color_css(&section.section_type, section_types),
    })
    .collect();
  let custom = song.arrangement.as_ref().filter(|list| !list.is_empty());
  let order = match custom {
    Some(list) => list.clone(),
    None => song.sections.iter().map(|s| s.label.clone()).collect(),
  };
  Some(OutputDeckArrangement {
    song_slug: song.slug.clone(),
    song_title: song.title.clone(),
    available_sections,
    order,
    has_custom_arrangement: custom.is_some(),
    read_only: read_only.then_some(true),
  })
}

/// Slide list phone remotes show (`buildRemoteDeckSnapshot`): one group per non-empty section of the
/// ordered deck, flat indices running across groups. `None` deck gives `None`.
#[must_use]
pub fn build_remote_deck_snapshot(
  deck: Option<&DeckItem>,
  section_types: &[SectionTypeDef],
  active_slide_index: Option<usize>,
) -> Option<RemoteDeckSnapshot> {
  let deck = deck?;
  let mut groups: Vec<RemoteDeckGroup> = Vec::new();
  let mut flat_index: usize = 0;
  for section in resolve_ordered_sections(deck) {
    if section.slides.is_empty() {
      continue;
    }
    let slides = section
      .slides
      .iter()
      .map(|slide| {
        let entry = RemoteDeckSlide {
          flat_index,
          lines: slide.lines.clone(),
        };
        flat_index += 1;
        entry
      })
      .collect();
    groups.push(RemoteDeckGroup {
      group_index: groups.len(),
      section_id: section.id.clone(),
      section_label: section.label.clone(),
      section_type: section.section_type.clone(),
      color_css: section_color_css(&section.section_type, section_types),
      slides,
    });
  }
  Some(RemoteDeckSnapshot {
    deck_id: deck.id.clone(),
    title: deck.title.clone(),
    kind: deck.kind,
    active_slide_index,
    groups,
  })
}

/// One slide of a flattened deck with its section position (`FlatDeckSlide` in React; in memory only).
#[derive(Debug, Clone, PartialEq)]
pub struct FlatDeckSlide {
  /// 0-based position in the flattened deck.
  pub flat_index: usize,
  /// Id of the section the slide belongs to.
  pub section_id: String,
  /// Label of that section.
  pub section_label: String,
  /// Type id of that section.
  pub section_type: String,
  /// 0-based position inside the section.
  pub slide_index_in_section: usize,
  /// True for the first slide of a section.
  pub is_section_start: bool,
  /// The source slide.
  pub slide: Slide,
  /// Content sent to the output for this slide.
  pub content: SlideContent,
}

/// Flatten the deck (sections in `resolve_ordered_sections` order) into `FlatDeckSlide`s.
/// `None` deck gives an empty list. `content` per slide: `id` = slide id, `title` = deck title,
/// `song_key` = deck key only when not empty, `section_label`/`section_type` of the section,
/// `slide_number` = flat index + 1, `total_slides` = slides in the ordered deck, `lines`,
/// `notes` and `reference` only when not empty, `copyright` = `format_deck_copyright` of the
/// deck's copyright/author/ccli, `elements`, `background`, `verse_spans` copied as they are
/// (`Some(vec![])` stays `Some(vec![])`); every other field `None` (`..SlideContent::default()`).
#[must_use]
pub fn build_flat_deck_slides(deck: Option<&DeckItem>) -> Vec<FlatDeckSlide> {
  let Some(deck) = deck else {
    return Vec::new();
  };
  let ordered = resolve_ordered_sections(deck);
  let copyright = format_deck_copyright(&DeckMeta {
    copyright: deck.copyright.as_deref(),
    author: deck.author.as_deref(),
    ccli: deck.ccli.as_deref(),
  });
  let total_slides = u32::try_from(ordered.iter().map(|sec| sec.slides.len()).sum::<usize>()).ok();
  let song_key = deck.key.as_deref().filter(|key| !key.is_empty());
  let mut flat = Vec::new();
  for section in ordered {
    for (slide_idx, slide) in section.slides.iter().enumerate() {
      let flat_index = flat.len();
      let content = SlideContent {
        id: slide.id.clone(),
        title: Some(deck.title.clone()),
        song_key: song_key.map(str::to_string),
        section_label: Some(section.label.clone()),
        section_type: Some(section.section_type.clone()),
        slide_number: u32::try_from(flat_index + 1).ok(),
        total_slides,
        lines: slide.lines.clone(),
        notes: slide
          .notes
          .as_deref()
          .filter(|t| !t.is_empty())
          .map(str::to_string),
        copyright: copyright.clone(),
        elements: slide.elements.clone(),
        background: slide.background.clone(),
        verse_spans: slide.verse_spans.clone(),
        reference: slide
          .reference
          .as_deref()
          .filter(|t| !t.is_empty())
          .map(str::to_string),
        ..SlideContent::default()
      };
      flat.push(FlatDeckSlide {
        flat_index,
        section_id: section.id.clone(),
        section_label: section.label.clone(),
        section_type: section.section_type.clone(),
        slide_index_in_section: slide_idx,
        is_section_start: slide_idx == 0,
        slide: slide.clone(),
        content,
      });
    }
  }
  flat
}

/// Direction of a transport step (`'prev' | 'next' | 'next-group' | 'prev-group'` in React).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportDirection {
  /// One slide back.
  Prev,
  /// One slide forward.
  Next,
  /// Start of the next section.
  NextGroup,
  /// Start of the current section, else of the previous one.
  PrevGroup,
}

/// What a transport step should do (`TransportDecision` in React; in memory only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportDecision {
  /// Show the slide at this flat index.
  Present {
    /// Flat index of the slide to show.
    target_index: usize,
  },
  /// Clear the output (end-of-deck `clear`).
  Clear,
  /// Go to the next service item (end-of-deck `advance`).
  AdvanceItem,
  /// Stay where we are.
  Stop,
}

/// Decide the next transport action. `current_index` is the live flat index (`None` = nothing
/// live). Empty `slides` always gives `Stop`. Going past the end uses `end_of_deck_action`:
/// `Clear` -> `Clear`, `Advance` -> `AdvanceItem`, `Stop` -> `Stop`.
#[must_use]
pub fn compute_next_slide_action(
  slides: &[FlatDeckSlide],
  current_index: Option<i64>,
  direction: TransportDirection,
  end_of_deck_action: EndOfDeckAction,
) -> TransportDecision {
  let len = slides.len();
  if len == 0 {
    return TransportDecision::Stop;
  }
  let present = |target_index: usize| TransportDecision::Present { target_index };

  if direction == TransportDirection::Prev {
    let Some(live) = current_index else {
      return present(0);
    };
    let Ok(cur) = usize::try_from(live) else {
      return TransportDecision::Stop;
    };
    if cur == 0 {
      return TransportDecision::Stop;
    }
    return present(cur.saturating_sub(1).min(len - 1));
  }

  let Some(cur) = current_index.and_then(|n| usize::try_from(n).ok()) else {
    return present(0);
  };

  match direction {
    TransportDirection::PrevGroup => {
      if cur == 0 {
        return TransportDecision::Stop;
      }
      let safe = cur.min(len - 1);
      let Some(current_slide) = slides.get(safe) else {
        return TransportDecision::Stop;
      };
      if !current_slide.is_section_start {
        // Mid-section: jump back to the start of the current section.
        let mut start = safe;
        while start > 0 && slides.get(start).is_some_and(|s| !s.is_section_start) {
          start -= 1;
        }
        return present(start);
      }
      // On a section start: jump to the start of the previous section.
      let mut prev = safe.saturating_sub(1);
      while prev > 0 && slides.get(prev).is_some_and(|s| !s.is_section_start) {
        prev -= 1;
      }
      present(prev)
    }
    TransportDirection::Next => {
      if cur + 1 < len {
        return present(cur + 1);
      }
      end_of_deck_decision(end_of_deck_action)
    }
    TransportDirection::NextGroup => {
      if cur >= len {
        return end_of_deck_decision(end_of_deck_action);
      }
      let Some(current) = slides.get(cur) else {
        return TransportDecision::Stop;
      };
      let current_id = current.section_id.as_str();
      let find = |starts_only: bool| {
        slides
          .iter()
          .enumerate()
          .skip(cur + 1)
          .find(|(_, s)| s.section_id != current_id && (!starts_only || s.is_section_start))
          .map(|(index, _)| index)
      };
      match find(true).or_else(|| find(false)) {
        Some(target_index) => present(target_index),
        None => end_of_deck_decision(end_of_deck_action),
      }
    }
    TransportDirection::Prev => TransportDecision::Stop,
  }
}

/// Terminal decision for going past the end of the deck under `policy`.
fn end_of_deck_decision(policy: EndOfDeckAction) -> TransportDecision {
  match policy {
    EndOfDeckAction::Clear => TransportDecision::Clear,
    EndOfDeckAction::Advance => TransportDecision::AdvanceItem,
    EndOfDeckAction::Stop => TransportDecision::Stop,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn default_types_in_react_order() {
    let types = default_section_types();
    let ids = types.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    assert_eq!(
      ids,
      vec![
        "verse",
        "chorus",
        "bridge",
        "pre-chorus",
        "tag",
        "intro",
        "outro",
        "other"
      ]
    );
    let labels = types.iter().map(|t| t.label.clone()).collect::<Vec<_>>();
    assert_eq!(
      labels,
      vec![
        "Verse",
        "Chorus",
        "Bridge",
        "Pre-Chorus",
        "Tag",
        "Intro",
        "Outro",
        "Other"
      ]
    );
    for t in &types {
      assert_eq!(t.color_token, format!("--section-{}", t.id));
      assert!(t.custom_color.is_none());
    }
  }

  #[test]
  fn json_keys_are_camel_case() {
    let json = r#"{"id":"tag","label":"Tag","colorToken":"--section-tag"}"#;
    let obj: SectionTypeDef = serde_json::from_str(json).unwrap();
    assert!(obj.custom_color.is_none());
    let back = serde_json::to_string(&obj).expect("serialize failed");
    assert_eq!(back, json);

    let json_with_custom =
      r##"{"id":"tag","label":"Tag","colorToken":"--section-tag","customColor":"#fff"}"##;
    let obj2: SectionTypeDef = serde_json::from_str(json_with_custom).unwrap();
    assert_eq!(obj2.custom_color, Some("#fff".to_string()));
    let back2 = serde_json::to_string(&obj2).expect("serialize failed");
    assert_eq!(back2, json_with_custom);
  }

  fn def(id: &str, label: &str, token: &str, custom: Option<&str>) -> SectionTypeDef {
    SectionTypeDef {
      id: id.to_string(),
      label: label.to_string(),
      color_token: token.to_string(),
      custom_color: custom.map(str::to_string),
    }
  }

  fn token(name: &str) -> SectionColor {
    SectionColor::Token(name.to_string())
  }

  #[test]
  fn lookup_matches_id_or_label_any_case() {
    for (query, id) in [
      ("verse", "verse"),
      ("Chorus", "chorus"),
      ("PRE-CHORUS", "pre-chorus"),
      (" tag ", "tag"),
      ("Other", "other"),
    ] {
      assert_eq!(resolve_section_type(query, &[]).id, id);
    }
  }

  #[test]
  fn lookup_unknown_falls_back_to_other() {
    assert_eq!(resolve_section_type("unknown", &[]).id, "other");
    assert_eq!(resolve_section_type("", &[]).id, "other");
  }

  #[test]
  fn lookup_color_uses_token_by_default() {
    assert_eq!(section_color("verse", &[]), token("--section-verse"));
    assert_eq!(section_color("Chorus", &[]), token("--section-chorus"));
    assert_eq!(section_color("unknown", &[]), token("--section-other"));
  }

  #[test]
  fn lookup_custom_registry() {
    let registry = [
      def("verse", "Verse", "--section-verse", Some(" #ff0000 ")),
      def("chorus", "Refrain", "--section-chorus", Some("   ")),
      def("other", "Other", "--section-other", None),
    ];
    assert_eq!(
      section_color("verse", &registry),
      SectionColor::Custom("#ff0000".to_string())
    );
    assert_eq!(
      section_color("refrain", &registry),
      token("--section-chorus")
    );
    assert_eq!(section_color("bridge", &registry), token("--section-other"));
  }

  #[test]
  fn lookup_registry_without_other_uses_builtin_other() {
    let registry = [def("verse", "Verse", "--section-verse", None)];
    assert_eq!(section_color("verse", &registry), token("--section-verse"));
    assert_eq!(section_color("bridge", &registry), token("--section-other"));
  }

  fn sample_deck() -> DeckItem {
    serde_json::from_value(serde_json::json!({
      "id": "deck-1", "kind": "song", "title": "Sample Song", "copyright": "Public Domain",
      "sections": [
        { "id": "sec-v1", "label": "Verse 1", "type": "verse", "slides": [
          { "id": "s1", "lines": ["Line 1", "Line 2"] },
          { "id": "s2", "lines": ["Line 3", "Line 4"] } ] },
        { "id": "sec-c", "label": "Chorus", "type": "chorus", "slides": [
          { "id": "s3", "lines": ["Chorus line"] } ] },
        { "id": "sec-b", "label": "Bridge", "type": "bridge", "slides": [
          { "id": "s4", "lines": ["Bridge line"] } ] }
      ]
    }))
    .unwrap()
  }
  /// `sample_deck` plus an empty section `sec-e` inserted at position 2.
  fn gappy_deck() -> DeckItem {
    let mut deck = sample_deck();
    let empty = serde_json::json!({ "id": "sec-e", "label": "Empty", "type": "tag", "slides": [] });
    deck
      .sections
      .insert(2, serde_json::from_value(empty).unwrap());
    deck
  }
  fn jump_types() -> Vec<SectionTypeDef> {
    // verse has a custom colour
    vec![
      def("verse", "Verse", "--section-verse", Some("#112233")),
      def("other", "Other", "--section-other", None),
    ]
  }
  fn sample_song() -> Song {
    serde_json::from_value(serde_json::json!({
      "schemaVersion": 1, "slug": "amazing-grace", "title": "Amazing Grace",
      "tags": [], "collections": [], "lyricsRaw": "",
      "sections": [
        { "id": "sec-1", "label": "Verse 1", "type": "verse", "slides": [{ "id": "s1", "lines": ["Line 1"] }] },
        { "id": "sec-2", "label": "Chorus", "type": "chorus", "slides": [{ "id": "s2", "lines": ["Line 2"] }] }
      ]
    }))
    .unwrap()
  }
  fn ordered_ids(deck: &DeckItem) -> Vec<String> {
    resolve_ordered_sections(deck)
      .iter()
      .map(|s| s.id.clone())
      .collect()
  }
  type JumpRow = (u32, String, String, String, bool);
  fn jump_rows(deck: &DeckItem, active: Option<usize>) -> Vec<JumpRow> {
    build_output_deck_sections(Some(deck), &jump_types(), active)
      .into_iter()
      .map(|s| (s.index, s.label, s.section_type, s.color_css, s.active))
      .collect()
  }
  fn row(index: u32, label: &str, ty: &str, css: &str, active: bool) -> JumpRow {
    (
      index,
      label.to_string(),
      ty.to_string(),
      css.to_string(),
      active,
    )
  }

  #[test]
  fn ordered_css_uses_custom_or_var() {
    assert_eq!(section_color_css("verse", &jump_types()), "#112233");
    assert_eq!(
      section_color_css("chorus", &jump_types()),
      "var(--section-other)"
    );
    assert_eq!(section_color_css("verse", &[]), "var(--section-verse)");
  }

  #[test]
  fn ordered_sections_follow_deck_order_without_arrangement() {
    let mut deck = gappy_deck();
    assert_eq!(
      ordered_ids(&deck),
      vec!["sec-v1", "sec-c", "sec-e", "sec-b"]
    );
    deck.arrangement = Some(vec![]);
    assert_eq!(
      ordered_ids(&deck),
      vec!["sec-v1", "sec-c", "sec-e", "sec-b"]
    );
  }

  #[test]
  fn ordered_sections_follow_arrangement_by_id_or_label() {
    let mut deck = sample_deck();
    deck.arrangement = Some(
      vec!["sec-c", " verse 1 ", "sec-c", "nope"]
        .into_iter()
        .map(String::from)
        .collect(),
    );
    assert_eq!(ordered_ids(&deck), vec!["sec-c", "sec-v1", "sec-c"]);
  }

  #[test]
  fn ordered_jump_targets_empty_without_deck() {
    assert!(build_output_deck_sections(None, &jump_types(), Some(0)).is_empty());
  }

  #[test]
  fn ordered_jump_targets_skip_empty_sections_and_mark_active() {
    let deck = gappy_deck();
    assert_eq!(
      jump_rows(&deck, Some(0)),
      vec![
        row(0, "Verse 1", "verse", "#112233", true),
        row(2, "Chorus", "chorus", "var(--section-other)", false),
        row(3, "Bridge", "bridge", "var(--section-other)", false),
      ]
    );
    let active_flags = |slide: Option<usize>| {
      jump_rows(&deck, slide)
        .iter()
        .map(|r| r.4)
        .collect::<Vec<bool>>()
    };
    assert_eq!(active_flags(Some(0)), vec![true, false, false]);
    assert_eq!(active_flags(Some(2)), vec![false, true, false]);
    assert_eq!(active_flags(None), vec![false, false, false]);
  }

  #[test]
  fn ordered_jump_targets_follow_arrangement_repeats() {
    let mut deck = gappy_deck();
    deck.arrangement = Some(
      vec!["sec-c", "Verse 1", "sec-c"]
        .into_iter()
        .map(String::from)
        .collect(),
    );
    let rows = jump_rows(&deck, Some(3));
    assert_eq!(
      rows.iter().map(|r| (r.0, r.1.as_str())).collect::<Vec<_>>(),
      vec![(0, "Chorus"), (1, "Verse 1"), (3, "Chorus")]
    );
    assert_eq!(
      rows.iter().map(|r| r.3.as_str()).collect::<Vec<_>>(),
      vec!["var(--section-other)", "#112233", "var(--section-other)"]
    );
    assert_eq!(
      rows.iter().map(|r| r.4).collect::<Vec<_>>(),
      vec![false, false, true]
    );
    let rows0 = jump_rows(&deck, Some(0));
    assert_eq!(
      rows0.iter().map(|r| r.4).collect::<Vec<_>>(),
      vec![true, false, false]
    );
  }

  #[test]
  fn ordered_deck_arrangement_none_for_missing_or_empty_song() {
    let types = default_section_types();
    assert!(build_output_deck_arrangement(None, &types, false).is_none());
    let mut song = sample_song();
    song.sections.clear();
    assert!(build_output_deck_arrangement(Some(&song), &types, false).is_none());
  }

  #[test]
  fn ordered_deck_arrangement_canonical_order_without_custom() {
    let song = sample_song();
    let arr = build_output_deck_arrangement(Some(&song), &default_section_types(), false)
      .expect("arrangement");
    assert_eq!(arr.song_slug, "amazing-grace");
    assert_eq!(arr.song_title, "Amazing Grace");
    assert_eq!(
      arr.available_sections,
      vec![
        OutputArrangementSection {
          label: "Verse 1".to_string(),
          section_type: "verse".to_string(),
          color_css: "var(--section-verse)".to_string(),
        },
        OutputArrangementSection {
          label: "Chorus".to_string(),
          section_type: "chorus".to_string(),
          color_css: "var(--section-chorus)".to_string(),
        },
      ]
    );
    assert_eq!(arr.order, vec!["Verse 1", "Chorus"]);
    assert!(!arr.has_custom_arrangement);
    assert_eq!(arr.read_only, None);
  }

  #[test]
  fn ordered_deck_arrangement_custom_order_and_read_only() {
    let mut song = sample_song();
    song.arrangement = Some(vec![
      "Chorus".to_string(),
      "Verse 1".to_string(),
      "Chorus".to_string(),
    ]);
    let arr = build_output_deck_arrangement(Some(&song), &default_section_types(), true)
      .expect("arrangement");
    assert_eq!(arr.order, vec!["Chorus", "Verse 1", "Chorus"]);
    assert!(arr.has_custom_arrangement);
    assert_eq!(arr.read_only, Some(true));
    assert_eq!(arr.available_sections.len(), 2);

    song.arrangement = Some(vec![]);
    let plain = build_output_deck_arrangement(Some(&song), &default_section_types(), false)
      .expect("arrangement");
    assert_eq!(plain.order, vec!["Verse 1", "Chorus"]);
    assert!(!plain.has_custom_arrangement);
  }

  fn bible_deck() -> DeckItem {
    serde_json::from_value(serde_json::json!({
      "id": "d", "kind": "bible", "title": "John", "key": "G", "author": "Anon",
      "sections": [{ "id": "a", "label": "A", "type": "verse", "slides": [
        { "id": "x1", "lines": ["l1"], "notes": "N", "reference": "John 3:16", "verseSpans": [] },
        { "id": "x2", "lines": ["l2"], "notes": "", "reference": "" } ] }]
    }))
    .unwrap()
  }

  #[test]
  fn flat_empty_for_missing_deck() {
    assert!(build_flat_deck_slides(None).is_empty());
  }

  #[test]
  fn flat_flattens_sections_in_order() {
    let deck = sample_deck();
    let items = build_flat_deck_slides(Some(&deck));
    assert_eq!(items.len(), 4);
    assert_eq!(items[0].flat_index, 0);
    assert_eq!(items[0].section_id, "sec-v1");
    assert_eq!(items[0].section_label, "Verse 1");
    assert_eq!(items[0].section_type, "verse");
    assert_eq!(items[0].slide_index_in_section, 0);
    assert!(items[0].is_section_start);
    assert_eq!(items[0].content.id, "s1");
    assert_eq!(items[0].content.title, Some("Sample Song".to_string()));
    assert_eq!(items[0].content.section_label, Some("Verse 1".to_string()));
    assert_eq!(items[0].content.lines, vec!["Line 1", "Line 2"]);
    assert_eq!(
      items[0].content.copyright,
      Some("Public Domain".to_string())
    );
    assert_eq!(items[0].content.slide_number, Some(1));
    assert_eq!(items[0].content.total_slides, Some(4));
    assert_eq!(items[1].flat_index, 1);
    assert_eq!(items[1].section_id, "sec-v1");
    assert_eq!(items[1].slide_index_in_section, 1);
    assert!(!items[1].is_section_start);
    assert_eq!(items[2].flat_index, 2);
    assert_eq!(items[2].section_id, "sec-c");
    assert!(items[2].is_section_start);
    assert_eq!(items[3].flat_index, 3);
    assert_eq!(items[3].section_id, "sec-b");
    assert!(items[3].is_section_start);
  }

  #[test]
  fn flat_respects_arrangement_by_id_or_label() {
    let mut deck = sample_deck();
    deck.arrangement = Some(vec![
      "sec-c".to_string(),
      "Verse 1".to_string(),
      "sec-c".to_string(),
    ]);
    let items = build_flat_deck_slides(Some(&deck));
    let ids = items
      .iter()
      .map(|i| i.content.id.clone())
      .collect::<Vec<_>>();
    assert_eq!(ids, vec!["s3", "s1", "s2", "s3"]);
    let flat = items.iter().map(|i| i.flat_index).collect::<Vec<_>>();
    assert_eq!(flat, vec![0, 1, 2, 3]);
    let starts = items.iter().map(|i| i.is_section_start).collect::<Vec<_>>();
    assert_eq!(starts, vec![true, true, false, true]);
    assert_eq!(items[3].content.slide_number, Some(4));
  }

  #[test]
  fn flat_propagates_slide_background_across_repeated_sections() {
    let bg: crate::types::BackgroundSpec = serde_json::from_value(serde_json::json!({
      "kind": "image", "src": "media://chorus-bg.png", "fit": "cover"
    }))
    .unwrap();
    let mut deck = sample_deck();
    deck.ccli = Some("22025".to_string());
    deck.arrangement = Some(vec![
      "Chorus".to_string(),
      "Verse 1".to_string(),
      "Chorus".to_string(),
    ]);
    deck.sections[1].slides[0].background = Some(bg.clone());
    let items = build_flat_deck_slides(Some(&deck));
    assert_eq!(items[0].content.background, Some(bg.clone()));
    assert_eq!(items[1].content.background, None);
    assert_eq!(items[3].content.background, Some(bg));
    assert_eq!(
      items[0].content.copyright,
      Some("Public Domain \u{b7} CCLI #22025".to_string())
    );
  }

  #[test]
  fn flat_optional_fields_only_when_not_empty() {
    let deck = bible_deck();
    let items = build_flat_deck_slides(Some(&deck));
    let got = serde_json::json!([
      serde_json::to_value(&items[0].content).unwrap(),
      serde_json::to_value(&items[1].content).unwrap()
    ]);
    let want = serde_json::json!([
      {"id":"x1","title":"John","songKey":"G","sectionLabel":"A","sectionType":"verse","slideNumber":1,
       "totalSlides":2,"lines":["l1"],"notes":"N","copyright":"Anon","verseSpans":[],"reference":"John 3:16"},
      {"id":"x2","title":"John","songKey":"G","sectionLabel":"A","sectionType":"verse","slideNumber":2,
       "totalSlides":2,"lines":["l2"],"copyright":"Anon"}
    ]);
    assert_eq!(got, want);
  }

  #[test]
  fn flat_blank_key_and_ccli_only_copyright() {
    let mut deck = bible_deck();
    deck.key = Some(String::new());
    deck.author = None;
    deck.ccli = Some("123".to_string());
    let items = build_flat_deck_slides(Some(&deck));
    assert_eq!(items[0].content.song_key, None);
    assert_eq!(items[0].content.copyright, Some("CCLI #123".to_string()));
    deck.ccli = None;
    let items = build_flat_deck_slides(Some(&deck));
    assert_eq!(items[0].content.copyright, None);
  }

  fn step(slides: &[FlatDeckSlide], cur: Option<i64>, dir: &str, end: &str) -> TransportDecision {
    let direction = match dir {
      "prev" => TransportDirection::Prev,
      "next" => TransportDirection::Next,
      "next-group" => TransportDirection::NextGroup,
      _ => TransportDirection::PrevGroup,
    };
    let policy = match end {
      "clear" => EndOfDeckAction::Clear,
      "advance" => EndOfDeckAction::Advance,
      _ => EndOfDeckAction::Stop,
    };
    compute_next_slide_action(slides, cur, direction, policy)
  }
  fn at(target_index: usize) -> TransportDecision {
    TransportDecision::Present { target_index }
  }
  fn arranged(names: &[&str]) -> Vec<FlatDeckSlide> {
    let mut deck = sample_deck();
    deck.arrangement = Some(names.iter().map(|n| n.to_string()).collect());
    build_flat_deck_slides(Some(&deck))
  }
  const STOP: TransportDecision = TransportDecision::Stop;
  const CLEAR: TransportDecision = TransportDecision::Clear;
  const ADV: TransportDecision = TransportDecision::AdvanceItem;

  #[test]
  fn next_stop_when_deck_is_empty() {
    assert_eq!(step(&[], None, "next", "clear"), STOP);
    assert_eq!(step(&[], Some(0), "prev", "stop"), STOP);
    assert_eq!(step(&[], Some(5), "prev-group", "clear"), STOP);
  }

  #[test]
  fn next_presents_first_slide_when_nothing_is_live() {
    let slides = build_flat_deck_slides(Some(&sample_deck()));
    for dir in ["prev", "next", "next-group", "prev-group"] {
      assert_eq!(step(&slides, None, dir, "stop"), at(0));
    }
    assert_eq!(step(&slides, Some(-1), "next", "clear"), at(0));
    assert_eq!(step(&slides, Some(-1), "next-group", "advance"), at(0));
    assert_eq!(step(&slides, Some(-1), "prev", "stop"), STOP);
  }

  #[test]
  fn next_prev_and_next_follow_end_of_deck_policy() {
    let slides = build_flat_deck_slides(Some(&sample_deck()));
    let cases = [
      (0, "prev", "clear", STOP),
      (2, "prev", "stop", at(1)),
      (10, "prev", "stop", at(3)),
      (1, "next", "stop", at(2)),
      (3, "next", "stop", STOP),
      (3, "next", "clear", CLEAR),
      (3, "next", "advance", ADV),
      (10, "next", "clear", CLEAR),
    ];
    for (cur, dir, end, want) in cases {
      assert_eq!(
        step(&slides, Some(cur), dir, end),
        want,
        "{cur} {dir} {end}"
      );
    }
  }

  #[test]
  fn next_group_jumps_to_next_section_start() {
    let slides = build_flat_deck_slides(Some(&sample_deck()));
    let cases = [
      (0, "next-group", "stop", at(2)),
      (2, "next-group", "stop", at(3)),
      (3, "next-group", "clear", CLEAR),
      (3, "next-group", "advance", ADV),
      (3, "next-group", "stop", STOP),
      (10, "next-group", "advance", ADV),
    ];
    for (cur, dir, end, want) in cases {
      assert_eq!(
        step(&slides, Some(cur), dir, end),
        want,
        "{cur} {dir} {end}"
      );
    }
  }

  #[test]
  fn next_prev_group_jumps_to_section_starts() {
    let slides = build_flat_deck_slides(Some(&sample_deck()));
    let cases = [
      (3, at(2)),
      (2, at(0)),
      (1, at(0)),
      (0, STOP),
      (10, at(2)),
      (4, at(2)),
    ];
    for (cur, want) in cases {
      assert_eq!(
        step(&slides, Some(cur), "prev-group", "stop"),
        want,
        "{cur}"
      );
    }
  }

  #[test]
  fn next_group_skips_repeats_of_the_same_section_id() {
    let s = arranged(&["sec-c", "sec-c", "sec-b"]);
    assert_eq!(step(&s, Some(0), "next-group", "clear"), at(2));
    assert_eq!(step(&s, Some(1), "next-group", "clear"), at(2));
    assert_eq!(step(&s, Some(2), "next-group", "clear"), CLEAR);
    assert_eq!(step(&s, Some(2), "prev-group", "stop"), at(1));
    assert_eq!(step(&s, Some(1), "prev-group", "stop"), at(0));

    let t = arranged(&["sec-v1", "sec-v1"]);
    assert_eq!(step(&t, Some(0), "next-group", "clear"), CLEAR);
    assert_eq!(step(&t, Some(2), "next-group", "advance"), ADV);
    assert_eq!(step(&t, Some(3), "prev-group", "stop"), at(2));
    assert_eq!(step(&t, Some(2), "prev-group", "stop"), at(0));
  }

  /// Sample deck JSON with the keys of `patch` overwritten.
  fn snapshot_deck(patch: serde_json::Value) -> DeckItem {
    let mut value = serde_json::json!({
      "id": "deck-1", "kind": "song", "title": "Sample Song",
      "sections": [
        { "id": "sec-v1", "label": "Verse 1", "type": "verse", "slides": [
          { "id": "s1", "lines": ["Line 1", "Line 2"] },
          { "id": "s2", "lines": ["Line 3", "Line 4"] } ] },
        { "id": "sec-c", "label": "Chorus", "type": "chorus", "slides": [
          { "id": "s3", "lines": ["Chorus line"] } ] },
        { "id": "sec-b", "label": "Bridge", "type": "bridge", "slides": [
          { "id": "s4", "lines": ["Bridge line"] } ] }
      ]
    });
    if let (Some(obj), Some(over)) = (value.as_object_mut(), patch.as_object()) {
      for (key, val) in over {
        obj.insert(key.clone(), val.clone());
      }
    }
    serde_json::from_value(value).unwrap()
  }

  #[test]
  fn remote_deck_snapshot_null() {
    assert!(build_remote_deck_snapshot(None, &default_section_types(), None).is_none());
  }

  #[test]
  fn remote_deck_snapshot_groups() {
    let deck = snapshot_deck(serde_json::json!({}));
    let snapshot =
      build_remote_deck_snapshot(Some(&deck), &default_section_types(), Some(2)).unwrap();
    assert_eq!(
      serde_json::to_value(&snapshot).unwrap(),
      serde_json::json!({
        "deckId": "deck-1",
        "title": "Sample Song",
        "kind": "song",
        "activeSlideIndex": 2,
        "groups": [
          {"groupIndex": 0, "sectionId": "sec-v1", "sectionLabel": "Verse 1", "sectionType": "verse",
           "colorCss": "var(--section-verse)",
           "slides": [{"flatIndex": 0, "lines": ["Line 1", "Line 2"]},
                      {"flatIndex": 1, "lines": ["Line 3", "Line 4"]}]},
          {"groupIndex": 1, "sectionId": "sec-c", "sectionLabel": "Chorus", "sectionType": "chorus",
           "colorCss": "var(--section-chorus)",
           "slides": [{"flatIndex": 2, "lines": ["Chorus line"]}]},
          {"groupIndex": 2, "sectionId": "sec-b", "sectionLabel": "Bridge", "sectionType": "bridge",
           "colorCss": "var(--section-bridge)",
           "slides": [{"flatIndex": 3, "lines": ["Bridge line"]}]}
        ]
      })
    );
  }

  #[test]
  fn remote_deck_snapshot_arrangement() {
    let deck = snapshot_deck(serde_json::json!({
      "arrangement": ["Chorus", "Chorus", "Verse 1", "Chorus"]
    }));
    let snapshot =
      build_remote_deck_snapshot(Some(&deck), &default_section_types(), Some(0)).unwrap();
    let labels = snapshot
      .groups
      .iter()
      .map(|g| g.section_label.clone())
      .collect::<Vec<_>>();
    assert_eq!(labels, vec!["Chorus", "Chorus", "Verse 1", "Chorus"]);
    let group_indices = snapshot
      .groups
      .iter()
      .map(|g| g.group_index)
      .collect::<Vec<_>>();
    assert_eq!(group_indices, vec![0, 1, 2, 3]);
    let flat = snapshot
      .groups
      .iter()
      .flat_map(|g| g.slides.iter().map(|s| s.flat_index))
      .collect::<Vec<_>>();
    assert_eq!(flat, vec![0, 1, 2, 3, 4]);
  }

  #[test]
  fn remote_deck_snapshot_empty() {
    let deck = snapshot_deck(serde_json::json!({
      "sections": [
        { "id": "a", "label": "Intro", "type": "intro", "slides": [{ "id": "x", "lines": [] }] },
        { "id": "b", "label": "Empty", "type": "other", "slides": [] }
      ]
    }));
    let snapshot = build_remote_deck_snapshot(Some(&deck), &default_section_types(), None).unwrap();
    assert_eq!(snapshot.active_slide_index, None);
    assert_eq!(snapshot.groups.len(), 1);
    assert_eq!(snapshot.groups[0].slides.len(), 1);
    assert_eq!(snapshot.groups[0].slides[0].flat_index, 0);
    assert!(snapshot.groups[0].slides[0].lines.is_empty());
  }

  #[test]
  fn remote_deck_snapshot_kinds_colors() {
    let custom_types = vec![def("other", "Other", "--section-other", Some("#112233"))];
    let bible = snapshot_deck(serde_json::json!({
      "kind": "bible",
      "sections": [{ "id": "p", "label": "John 3", "type": "other",
                     "slides": [{ "id": "v", "lines": ["For God"] }] }]
    }));
    let snapshot = build_remote_deck_snapshot(Some(&bible), &custom_types, Some(0)).unwrap();
    assert_eq!(snapshot.kind, crate::content::DeckItemKind::Bible);
    assert_eq!(snapshot.groups[0].color_css, "#112233");

    let presentation = snapshot_deck(serde_json::json!({ "kind": "presentation" }));
    let snapshot =
      build_remote_deck_snapshot(Some(&presentation), &default_section_types(), Some(0)).unwrap();
    assert_eq!(snapshot.kind, crate::content::DeckItemKind::Presentation);
  }

  #[test]
  fn trim231_section_types_like_js() {
    let types = [
      def("intro", "Intro", "--a", Some("\u{feff}#fff\u{feff}")),
      def("other", "Other", "--b", Some("\u{85}")),
    ];
    assert_eq!(resolve_section_type("\u{feff}Intro", &types).id, "intro");
    assert_eq!(resolve_section_type("\u{85}intro", &types).id, "other");
    assert_eq!(section_color_css("intro", &types), "#fff");
    assert_eq!(section_color_css("other", &types), "\u{85}");

    let deck: DeckItem = serde_json::from_value(serde_json::json!({
      "id": "d", "kind": "song", "title": "D",
      "arrangement": ["\u{feff}verse 1", "\u{85}verse 1"],
      "sections": [{"id": "s1", "type": "verse", "label": "Verse 1", "slides": []}]
    }))
    .unwrap();
    assert_eq!(resolve_ordered_sections(&deck).len(), 1);
  }
}
