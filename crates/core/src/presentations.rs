//! core::presentations -- Pure Presentation helpers: deck conversion, Quick Slide builder, tag/collection filters.
//! Layer: core  Rank: 2 (imports core::content and core::types)
//! Invariant: helpers never mutate their input; filtering and tag/collection matching are case-insensitive.

use crate::content::{DeckItem, DeckItemKind, Presentation, PresentationSummary};
use crate::js_text::js_trim;
use crate::types::SlideContent;

/// Title and body typed into the Quick Slide dialog.
#[derive(Debug, Clone, Copy)]
pub struct QuickSlideInput<'a> {
  /// Optional title line.
  pub title: &'a str,
  /// Multi-line body text.
  pub body: &'a str,
}

/// Convert a stored `Presentation` into a renderable `DeckItem`: id `presentation:<slug>`, the
/// presentation kind, the same title and sections, every optional field `None`.
#[must_use]
pub fn presentation_to_deck_item(presentation: &Presentation) -> DeckItem {
  DeckItem {
    id: format!("presentation:{}", presentation.slug),
    kind: DeckItemKind::Presentation,
    title: presentation.title.clone(),
    author: None,
    key: None,
    ccli: None,
    copyright: None,
    sections: presentation.sections.clone(),
    arrangement: None,
  }
}

/// Build the `SlideContent` shown by Quick Slide. `now_epoch_ms` is `Date.now()`, passed in so the
/// function stays pure; the id is `quick-slide-` plus `now_epoch_ms` in lowercase base 36.
#[must_use]
pub fn build_quick_slide_content(input: &QuickSlideInput<'_>, now_epoch_ms: u64) -> SlideContent {
  let trimmed_title = js_trim(input.title);
  let body_lines: Vec<&str> = input
    .body
    .split('\n')
    .map(js_trim)
    .filter(|line| !line.is_empty())
    .collect();
  let mut lines: Vec<String> = Vec::with_capacity(body_lines.len() + 1);
  if !trimmed_title.is_empty() {
    lines.push(trimmed_title.to_string());
  }
  lines.extend(body_lines.iter().map(|line| (*line).to_string()));
  let resolved_title = if !trimmed_title.is_empty() {
    trimmed_title
  } else {
    body_lines.first().copied().unwrap_or("Quick Slide")
  };

  SlideContent {
    id: format!("quick-slide-{}", to_base36(now_epoch_ms)),
    title: Some(resolved_title.to_string()),
    section_label: Some("Quick Slide".to_string()),
    section_type: Some("other".to_string()),
    slide_number: Some(1),
    total_slides: Some(1),
    lines,
    ..SlideContent::default()
  }
}

/// Lowercase base-36 text of `value` (`0` gives `"0"`).
fn to_base36(value: u64) -> String {
  const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
  if value == 0 {
    return "0".to_string();
  }
  let mut rest = value;
  let mut out: Vec<u8> = Vec::new();
  while rest > 0 {
    out.push(DIGITS[(rest % 36) as usize]);
    rest /= 36;
  }
  out.reverse();
  String::from_utf8(out).unwrap_or_default()
}

/// Distinct collection name with how many presentations hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationCollectionCount {
  /// First-seen spelling, trimmed.
  pub name: String,
  /// Number of non-corrupt presentations holding the collection.
  pub count: usize,
}

/// Library filter for the Presentations list; `None` or blank means no restriction.
#[derive(Debug, Clone, Default)]
pub struct PresentationFilterInput {
  /// Exact collection name (case-insensitive).
  pub collection: Option<String>,
  /// Exact tag (case-insensitive).
  pub tag: Option<String>,
  /// Free-text search over title, tags, collections, and preview lines.
  pub search: String,
  /// Full-text search hits in rank order (`matchedSlugs`); with a non-blank `search` it replaces the
  /// substring match and orders the result.
  pub matched_slugs: Option<Vec<String>>,
}

/// Distinct tags of non-corrupt presentations (trimmed, blank skipped, first spelling wins), sorted by name.
#[must_use]
pub fn collect_presentation_tags(presentations: &[PresentationSummary]) -> Vec<String> {
  let mut by_lower: std::collections::HashMap<String, String> = std::collections::HashMap::new();
  for deck in presentations
    .iter()
    .filter(|deck| deck.corrupt != Some(true))
  {
    for raw_tag in &deck.tags {
      let trimmed = js_trim(raw_tag);
      if trimmed.is_empty() {
        continue;
      }
      by_lower
        .entry(trimmed.to_lowercase())
        .or_insert_with(|| trimmed.to_string());
    }
  }
  let mut tags: Vec<String> = by_lower.into_values().collect();
  tags.sort_by_key(|name| name.to_lowercase());
  tags
}

/// Distinct collections of non-corrupt presentations with counts (a deck counts once per collection), sorted by name.
#[must_use]
pub fn collect_presentation_collections(
  presentations: &[PresentationSummary],
) -> Vec<PresentationCollectionCount> {
  let mut counts: std::collections::HashMap<String, PresentationCollectionCount> =
    std::collections::HashMap::new();
  for deck in presentations
    .iter()
    .filter(|deck| deck.corrupt != Some(true))
  {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for raw_col in &deck.collections {
      let trimmed = js_trim(raw_col);
      let key = trimmed.to_lowercase();
      if trimmed.is_empty() || !seen.insert(key.clone()) {
        continue;
      }
      counts
        .entry(key)
        .and_modify(|existing| existing.count += 1)
        .or_insert_with(|| PresentationCollectionCount {
          name: trimmed.to_string(),
          count: 1,
        });
    }
  }
  let mut out: Vec<PresentationCollectionCount> = counts.into_values().collect();
  out.sort_by_key(|entry| entry.name.to_lowercase());
  out
}

/// Keep the presentations matching the optional collection, tag, and search text (input order kept).
/// Corrupt decks are not removed here.
#[must_use]
pub fn filter_presentations(
  presentations: &[PresentationSummary],
  filter: &PresentationFilterInput,
) -> Vec<PresentationSummary> {
  let target_col = filter
    .collection
    .as_deref()
    .map(|value| js_trim(value).to_lowercase())
    .filter(|value| !value.is_empty());
  let target_tag = filter
    .tag
    .as_deref()
    .map(|value| js_trim(value).to_lowercase())
    .filter(|value| !value.is_empty());
  let query = js_trim(&filter.search).to_lowercase();
  // Rank of each full-text hit; a repeated slug keeps its last index (JS `new Map(entries)`).
  let fts_order: Option<std::collections::HashMap<&str, usize>> = match &filter.matched_slugs {
    Some(slugs) if !query.is_empty() => Some(
      slugs
        .iter()
        .enumerate()
        .map(|(idx, slug)| (slug.as_str(), idx))
        .collect(),
    ),
    _ => None,
  };

  let mut kept: Vec<PresentationSummary> = presentations
    .iter()
    .filter(|deck| {
      if let Some(col) = &target_col
        && !deck
          .collections
          .iter()
          .any(|name| name.to_lowercase() == *col)
      {
        return false;
      }
      if let Some(tag) = &target_tag
        && !deck.tags.iter().any(|name| name.to_lowercase() == *tag)
      {
        return false;
      }
      if query.is_empty() {
        return true;
      }
      if let Some(order) = &fts_order {
        return order.contains_key(deck.slug.as_str());
      }
      deck.title.to_lowercase().contains(&query)
        || deck
          .tags
          .iter()
          .any(|tag| tag.to_lowercase().contains(&query))
        || deck
          .collections
          .iter()
          .any(|col| col.to_lowercase().contains(&query))
        || deck.preview_lines.as_ref().is_some_and(|lines| {
          lines
            .iter()
            .any(|line| line.to_lowercase().contains(&query))
        })
    })
    .cloned()
    .collect();
  if let Some(order) = &fts_order {
    // Stable sort by rank, like JS `Array.prototype.sort` with `get(slug) ?? 0`.
    kept.sort_by_key(|deck| order.get(deck.slug.as_str()).copied().unwrap_or(0));
  }
  kept
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  fn quick(title: &str, body: &str, now: u64) -> serde_json::Value {
    serde_json::to_value(build_quick_slide_content(
      &QuickSlideInput { title, body },
      now,
    ))
    .unwrap()
  }

  #[test]
  fn deck_converts_presentation_preserving_sections() {
    let input = json!({"schemaVersion":1,"slug":"sunday-sermon",
      "title":"Sunday Sermon","tags":["Sermon"],"collections":["Sermons"],"createdAt":"2026-12-13T00:00:00.000Z",
      "updatedAt":"2026-12-13T00:00:00.000Z","sections":[{"id":"sec-1","label":"Title","type":"intro","slides":
      [{"id":"s1","lines":["For God So Loved","John 3:16"]}]}]});
    let p: Presentation = serde_json::from_value(input.clone()).unwrap();
    let deck = serde_json::to_value(presentation_to_deck_item(&p)).unwrap();
    assert_eq!(deck["kind"], "presentation");
    assert_eq!(deck["id"], "presentation:sunday-sermon");
    assert_eq!(deck["title"], "Sunday Sermon");
    assert_eq!(deck["sections"], input["sections"]);
    assert_eq!(
      deck["sections"][0]["slides"][0]["lines"],
      json!(["For God So Loved", "John 3:16"])
    );
    for key in ["author", "key", "ccli", "copyright", "arrangement"] {
      assert!(deck.get(key).is_none(), "key {key} should be absent");
    }
  }

  #[test]
  fn deck_quick_slide_from_title_and_multiline_body() {
    assert_eq!(
      quick(
        "Welcome Home",
        "Coffee & fellowship after service\n\nNursery is open in Room 104",
        1_766_000_000_000
      ),
      json!({"id":"quick-slide-mjaeswzk","title":"Welcome Home","sectionLabel":"Quick Slide","sectionType":"other",
        "slideNumber":1,"totalSlides":1,"lines":["Welcome Home","Coffee & fellowship after service","Nursery is open in Room 104"]})
    );
  }

  #[test]
  fn deck_quick_slide_body_only_blank_and_crlf() {
    let a = quick("   ", "Line 1\nLine 2", 0);
    assert_eq!(a["lines"], json!(["Line 1", "Line 2"]));
    assert_eq!(a["title"], "Line 1");
    assert_eq!(a["id"], "quick-slide-0");

    let b = quick("", "", 35);
    assert_eq!(b["lines"], json!([]));
    assert_eq!(b["title"], "Quick Slide");
    assert_eq!(b["id"], "quick-slide-z");

    let c = quick("  T  ", "A\r\n  B  \r\n\r\n", 36);
    assert_eq!(c["lines"], json!(["T", "A", "B"]));
    assert_eq!(c["title"], "T");
    assert_eq!(c["id"], "quick-slide-10");

    let d = quick("", " \n \n", 1296);
    assert_eq!(d["lines"], json!([]));
    assert_eq!(d["id"], "quick-slide-100");
  }

  fn decks() -> Vec<PresentationSummary> {
    serde_json::from_value(json!([
      {"slug":"Sermon 1","title":"Sunday Sermon — John 3","tags":["Sermon","Sunday AM"],
        "collections":["Sermons"],"previewLines":["For God so loved"],"slideCount":1,
        "updatedAt":"2026-12-13T08:00:00.000Z"},
      {"slug":"welcome","title":"Welcome Announcements","tags":["Announcements","Sunday AM"],
        "collections":["Announcements"],"slideCount":1,"updatedAt":"2026-12-13T08:00:00.000Z"},
      {"slug":"bad","title":"Broken Deck","tags":["Zebra"],"collections":["Ghost"],
        "corrupt":true,"slideCount":1,"updatedAt":"2026-12-13T08:00:00.000Z"},
      {"slug":"dup","title":"Duplicate","tags":["sermon"," Sunday am ",""," "],
        "collections":["sermons"," Sermons ","Youth","youth",""],"slideCount":1,
        "updatedAt":"2026-12-13T08:00:00.000Z"}
    ]))
    .unwrap()
  }

  fn kept(collection: Option<&str>, tag: Option<&str>, search: &str) -> String {
    kept_fts(collection, tag, search, None)
  }

  fn kept_fts(
    collection: Option<&str>,
    tag: Option<&str>,
    search: &str,
    matched: Option<&[&str]>,
  ) -> String {
    let filter = PresentationFilterInput {
      collection: collection.map(str::to_string),
      tag: tag.map(str::to_string),
      search: search.to_string(),
      matched_slugs: matched.map(|slugs| slugs.iter().map(|s| (*s).to_string()).collect()),
    };
    let result = filter_presentations(&decks(), &filter);
    let slugs: Vec<&str> = result.iter().map(|d| d.slug.as_str()).collect();
    slugs.join(",")
  }

  #[test]
  fn filter_collects_tags_and_collections() {
    let d = decks();
    assert_eq!(
      collect_presentation_tags(&d),
      vec!["Announcements", "Sermon", "Sunday AM"]
    );
    let pairs: Vec<(String, usize)> = collect_presentation_collections(&d)
      .into_iter()
      .map(|c| (c.name, c.count))
      .collect();
    assert_eq!(
      pairs,
      vec![
        ("Announcements".to_string(), 1),
        ("Sermons".to_string(), 2),
        ("Youth".to_string(), 1)
      ]
    );
  }

  #[test]
  fn filter_by_collection_tag_and_search() {
    let all = "Sermon 1,welcome,bad,dup";
    assert_eq!(kept(None, None, ""), all);
    assert_eq!(kept(Some("Sermons"), None, ""), "Sermon 1,dup");
    assert_eq!(kept(Some("  YOUTH "), None, ""), "dup");
    assert_eq!(kept(None, Some("sermon"), ""), "Sermon 1,dup");
    assert_eq!(kept(None, Some("Sunday AM"), ""), "Sermon 1,welcome");
    assert_eq!(kept(None, Some("  SUNDAY AM "), ""), "Sermon 1,welcome");
    assert_eq!(kept(None, Some("Sunday AM"), "welcome"), "welcome");
    assert_eq!(kept(Some("Sermons"), Some("Sermon"), ""), "Sermon 1,dup");
    assert_eq!(kept(Some("Nope"), None, ""), "");
    assert_eq!(kept(Some(""), None, ""), all);
    assert_eq!(kept(None, Some("   "), ""), all);
  }

  #[test]
  fn filter_search_matches_title_tags_collections_and_preview() {
    assert_eq!(kept(None, None, "JOHN"), "Sermon 1");
    assert_eq!(kept(None, None, "loved"), "Sermon 1");
    assert_eq!(kept(None, None, "zeb"), "bad");
    assert_eq!(kept(None, None, "ghost"), "bad");
    assert_eq!(kept(None, None, "   "), "Sermon 1,welcome,bad,dup");
  }

  #[test]
  fn filter_matched_slugs_replace_search_and_order_result() {
    assert_eq!(
      kept_fts(None, None, "x", Some(&["dup", "Sermon 1"])),
      "dup,Sermon 1"
    );
    assert_eq!(
      kept_fts(None, None, "", Some(&["dup"])),
      "Sermon 1,welcome,bad,dup"
    );
    assert_eq!(kept_fts(None, None, "x", Some(&[])), "");
    assert_eq!(
      kept_fts(None, Some("Sunday AM"), "x", Some(&["welcome", "Sermon 1"])),
      "welcome,Sermon 1"
    );
    assert_eq!(
      kept_fts(None, None, "x", Some(&["dup", "welcome", "dup"])),
      "welcome,dup"
    );
    assert_eq!(kept_fts(None, None, "zeb", None), "bad");
    assert_eq!(kept_fts(None, None, "john", Some(&["nope"])), "");
  }

  #[test]
  fn trim230_presentations_like_js() {
    let slide = quick("\u{feff}Hi\u{feff}", "\u{feff}a\u{feff}\n\u{feff}\nb", 36);
    assert_eq!(slide["title"], "Hi");
    assert_eq!(slide["lines"], json!(["Hi", "a", "b"]));
    let slide = quick("\u{85}", "\u{85}a\n\u{85}", 36);
    assert_eq!(slide["title"], "\u{85}");
    assert_eq!(slide["lines"], json!(["\u{85}", "\u{85}a", "\u{85}"]));

    let row = |slug: &str, tags: [&str; 2], collections: &[&str]| {
      json!({"slug": slug, "title": slug, "tags": tags, "collections": collections,
        "slideCount": 1, "updatedAt": "2026-01-01T00:00:00.000Z"})
    };
    let decks: Vec<PresentationSummary> = serde_json::from_value(json!([
      row(
        "one",
        ["\u{feff}Hymn", "\u{feff}"],
        &["\u{feff}Easter\u{feff}"]
      ),
      row("two", ["hymn", "\u{85}"], &["easter", "\u{85}"]),
    ]))
    .unwrap();
    let mut tags = collect_presentation_tags(&decks);
    tags.sort();
    assert_eq!(tags, ["Hymn", "\u{85}"]);
    let mut collections: Vec<(String, usize)> = collect_presentation_collections(&decks)
      .into_iter()
      .map(|entry| (entry.name, entry.count))
      .collect();
    collections.sort();
    assert_eq!(
      collections,
      [("Easter".to_string(), 2), ("\u{85}".to_string(), 1)]
    );
    let slugs = |collection: Option<&str>, tag: Option<&str>, search: &str| -> Vec<String> {
      let filter = PresentationFilterInput {
        collection: collection.map(str::to_string),
        tag: tag.map(str::to_string),
        search: search.to_string(),
        matched_slugs: None,
      };
      let found = filter_presentations(&decks, &filter);
      found.into_iter().map(|deck| deck.slug).collect()
    };
    assert_eq!(slugs(Some("\u{feff}easter"), None, ""), ["two"]);
    assert_eq!(slugs(Some("\u{85}"), None, ""), ["two"]);
    assert_eq!(slugs(None, Some("hymn\u{feff}"), ""), ["two"]);
    assert_eq!(slugs(None, Some("\u{85}"), ""), ["two"]);
    assert_eq!(slugs(None, None, "\u{feff}two\u{feff}"), ["two"]);
    assert!(slugs(None, None, "\u{85}two").is_empty());
  }
}
