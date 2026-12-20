//! ui::filters -- Pure Library filters: song smart filters, tag and collection lists, last-used label.
//! Layer: ui  Rank: 0 (imports presenting_core::content only; no Slint)
//! Invariant: pure and non-mutating; tag and collection matching is case-insensitive.

use std::collections::{HashMap, HashSet};

use presenting_core::content::SongSummary;
use presenting_core::media::{MediaItem, MediaKind};

/// Most songs the `Recent` smart filter returns.
pub const RECENT_SONG_LIMIT: usize = 20;

/// Smart filter chosen in the Songs library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibrarySmartFilter {
  /// Every song.
  All,
  /// Songs that were presented, newest first.
  Recent,
  /// Songs whose file is corrupt.
  Flagged,
  /// Songs carrying this tag (case-insensitive).
  Tag(String),
}

/// Smart filter, collection, and search text applied together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongFilterOptions {
  /// Smart filter.
  pub smart: LibrarySmartFilter,
  /// Collection name; `None` means all collections.
  pub collection: Option<String>,
  /// Free-text query (trimmed, case-insensitive).
  pub query: String,
  /// Full-text search hits in rank order (`matchedSlugs`); with a non-blank query they replace the
  /// substring match and order the result (Recent keeps its own order).
  pub matched_slugs: Option<Vec<String>>,
}

/// Collection name with its song count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionCount {
  /// First-seen spelling, trimmed.
  pub name: String,
  /// Number of songs in the collection.
  pub count: usize,
}

const SHORT_MONTHS: [&str; 12] = [
  "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const DAY_MS: i64 = 86_400_000;

/// Case-insensitive match key: trimmed, lowercased.
fn key_of(value: &str) -> String {
  value.trim().to_lowercase()
}

/// Trimmed first spelling of each distinct value (blank values skipped), in input order.
fn unique_case_insensitive(values: &[String]) -> Vec<String> {
  let mut seen: HashSet<String> = HashSet::new();
  let mut names: Vec<String> = Vec::new();
  for value in values {
    let key = key_of(value);
    if !key.is_empty() && seen.insert(key) {
      names.push(value.trim().to_string());
    }
  }
  names
}

/// True when `values` holds `wanted`, ignoring case and surrounding spaces.
fn has_value(values: &[String], wanted: &str) -> bool {
  let key = key_of(wanted);
  values.iter().any(|value| key_of(value) == key)
}

/// True when the lowercased `query` appears in the song's search haystack.
fn matches_query(song: &SongSummary, query: &str) -> bool {
  let haystack = format!(
    "{} {} {} {} {} {}",
    song.title,
    song.author.as_deref().unwrap_or(""),
    song.key.as_deref().unwrap_or(""),
    song.ccli.as_deref().unwrap_or(""),
    song.tags.join(" "),
    song.slug
  );
  haystack.to_lowercase().contains(query)
}

/// Days since 1970-01-01 to (year, month 1..=12, day) (Howard Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
  let z = days + 719_468;
  let era = z.div_euclid(146_097);
  let doe = z - era * 146_097;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let year = yoe + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let day = doy - (153 * mp + 2) / 5 + 1;
  let month = if mp < 10 { mp + 3 } else { mp - 9 };
  (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Every tag used by `songs`, deduplicated ignoring case (first spelling wins), sorted by name.
#[must_use]
pub fn collect_song_tags(songs: &[SongSummary]) -> Vec<String> {
  let values: Vec<String> = songs
    .iter()
    .flat_map(|song| song.tags.iter().cloned())
    .collect();
  let mut tags = unique_case_insensitive(&values);
  tags.sort_by_key(|name| name.to_lowercase());
  tags
}

/// Every collection used by `songs` with its song count, sorted by name.
#[must_use]
pub fn collect_song_collections(songs: &[SongSummary]) -> Vec<CollectionCount> {
  let values: Vec<String> = songs
    .iter()
    .flat_map(|song| song.collections.iter().cloned())
    .collect();
  let mut counts: Vec<CollectionCount> = unique_case_insensitive(&values)
    .into_iter()
    .map(|name| {
      let key = key_of(&name);
      let count = songs
        .iter()
        .filter(|song| song.collections.iter().any(|entry| key_of(entry) == key))
        .count();
      CollectionCount { name, count }
    })
    .collect();
  counts.sort_by_key(|entry| entry.name.to_lowercase());
  counts
}

/// Apply the smart filter, optional collection, and query to `songs`.
/// `Recent` keeps only songs with a non-empty `last_presented_at`, newest first (stable), at most
/// `RECENT_SONG_LIMIT`; every other filter keeps the input order.
#[must_use]
pub fn filter_songs(songs: &[SongSummary], options: &SongFilterOptions) -> Vec<SongSummary> {
  let query = options.query.trim().to_lowercase();
  // Rank map only with a non-blank query; a repeated slug keeps its last index (JS `new Map`).
  let rank: Option<HashMap<&str, usize>> = match (&options.matched_slugs, query.is_empty()) {
    (Some(slugs), false) => Some(
      slugs
        .iter()
        .enumerate()
        .map(|(index, slug)| (slug.as_str(), index))
        .collect(),
    ),
    _ => None,
  };
  let mut filtered: Vec<SongSummary> = songs
    .iter()
    .filter(|item| {
      if let Some(collection) = &options.collection
        && !has_value(&item.collections, collection)
      {
        return false;
      }
      let keep_text = match &rank {
        Some(map) => map.contains_key(item.slug.as_str()),
        None => query.is_empty() || matches_query(item, &query),
      };
      if !keep_text {
        return false;
      }
      match &options.smart {
        LibrarySmartFilter::Recent => item
          .last_presented_at
          .as_deref()
          .is_some_and(|at| !at.is_empty()),
        LibrarySmartFilter::Flagged => item.corrupt == Some(true),
        LibrarySmartFilter::Tag(tag) => has_value(&item.tags, tag),
        LibrarySmartFilter::All => true,
      }
    })
    .cloned()
    .collect();
  if options.smart == LibrarySmartFilter::Recent {
    filtered.sort_by(|a, b| {
      b.last_presented_at
        .as_deref()
        .unwrap_or("")
        .cmp(a.last_presented_at.as_deref().unwrap_or(""))
    });
    filtered.truncate(RECENT_SONG_LIMIT);
    return filtered;
  }
  if let Some(map) = &rank {
    filtered.sort_by_key(|item| map.get(item.slug.as_str()).copied().unwrap_or(0));
  }
  filtered
}

/// LAST USED column text for a song's last-presented time (epoch milliseconds), by local calendar day
/// (`utc_offset_minutes` east of UTC, one fixed offset for both times): `Today`, `Yesterday`,
/// `N days ago` (2 to 6), `Dec 5` (same year as `now`), `Dec 8, 2025`; `\u{2014}` when `None`.
#[must_use]
pub fn format_last_used(
  last_presented_epoch_ms: Option<i64>,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
) -> String {
  let Some(when_ms) = last_presented_epoch_ms else {
    return "\u{2014}".to_string();
  };
  let offset_ms = i64::from(utc_offset_minutes) * 60_000;
  let when_day = (when_ms + offset_ms).div_euclid(DAY_MS);
  let now_day = (now_epoch_ms + offset_ms).div_euclid(DAY_MS);
  let day_diff = now_day - when_day;
  match day_diff {
    0 => "Today".to_string(),
    1 => "Yesterday".to_string(),
    2..=6 => format!("{day_diff} days ago"),
    _ => {
      let (year, month, day) = civil_from_days(when_day);
      let (now_year, _, _) = civil_from_days(now_day);
      let short_month = usize::try_from(month - 1)
        .ok()
        .and_then(|index| SHORT_MONTHS.get(index))
        .copied()
        .unwrap_or("");
      if year == now_year {
        format!("{short_month} {day}")
      } else {
        format!("{short_month} {day}, {year}")
      }
    }
  }
}

/// Active type chip of the Media tab: every kind, or one media kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKindFilter {
  /// No kind restriction.
  All,
  /// Only this kind.
  Kind(MediaKind),
}

/// One chip of the Media tab type row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaKindChip {
  /// Filter the chip selects.
  pub value: MediaKindFilter,
  /// Chip text.
  pub label: &'static str,
}

/// Anything the Media tab can filter: a file name and a media kind.
pub trait MediaListEntry {
  /// File name shown in the list.
  fn entry_name(&self) -> &str;
  /// Media kind of the entry.
  fn entry_kind(&self) -> MediaKind;
}

impl MediaListEntry for MediaItem {
  fn entry_name(&self) -> &str {
    &self.record.name
  }

  fn entry_kind(&self) -> MediaKind {
    self.record.kind
  }
}

/// Keep the entries whose name contains `query` (trimmed, case-insensitive) and whose kind matches
/// `kind_filter`; original order.
#[must_use]
pub fn filter_media_items<'a, T: MediaListEntry>(
  items: &'a [T],
  query: &str,
  kind_filter: MediaKindFilter,
) -> Vec<&'a T> {
  let needle = query.trim().to_lowercase();
  items
    .iter()
    .filter(|item| {
      let kind_ok = match kind_filter {
        MediaKindFilter::All => true,
        MediaKindFilter::Kind(kind) => item.entry_kind() == kind,
      };
      kind_ok && (needle.is_empty() || item.entry_name().to_lowercase().contains(&needle))
    })
    .collect()
}

/// `All` plus one chip per kind present in `items`, in the fixed order Video, Image, Audio
/// (labels `"All"`, `"Video"`, `"Image"`, `"Audio"`).
#[must_use]
pub fn media_kind_chips<T: MediaListEntry>(items: &[T]) -> Vec<MediaKindChip> {
  let mut chips = vec![MediaKindChip {
    value: MediaKindFilter::All,
    label: "All",
  }];
  for (kind, label) in [
    (MediaKind::Video, "Video"),
    (MediaKind::Image, "Image"),
    (MediaKind::Audio, "Audio"),
  ] {
    if items.iter().any(|item| item.entry_kind() == kind) {
      chips.push(MediaKindChip {
        value: MediaKindFilter::Kind(kind),
        label,
      });
    }
  }
  chips
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  struct Entry {
    id: &'static str,
    name: &'static str,
    kind: MediaKind,
  }

  impl MediaListEntry for Entry {
    fn entry_name(&self) -> &str {
      self.name
    }

    fn entry_kind(&self) -> MediaKind {
      self.kind
    }
  }

  fn entries() -> Vec<Entry> {
    vec![
      Entry {
        id: "a",
        name: "Amber Particles Loop.mp4",
        kind: MediaKind::Video,
      },
      Entry {
        id: "b",
        name: "Mountain Dawn Still.jpg",
        kind: MediaKind::Image,
      },
      Entry {
        id: "c",
        name: "Church Logo Dark.png",
        kind: MediaKind::Image,
      },
      Entry {
        id: "d",
        name: "Piano Pad.wav",
        kind: MediaKind::Audio,
      },
    ]
  }

  fn kept_ids(query: &str, kind: MediaKindFilter) -> Vec<&'static str> {
    filter_media_items(&entries(), query, kind)
      .into_iter()
      .map(|entry| entry.id)
      .collect()
  }

  #[test]
  fn pick_media_filter_by_query_and_kind() {
    assert_eq!(kept_ids("", MediaKindFilter::All), vec!["a", "b", "c", "d"]);
    assert_eq!(kept_ids("  dawn ", MediaKindFilter::All), vec!["b"]);
    assert_eq!(kept_ids("LOOP", MediaKindFilter::All), vec!["a"]);
    assert_eq!(
      kept_ids("", MediaKindFilter::Kind(MediaKind::Image)),
      vec!["b", "c"]
    );
    assert_eq!(
      kept_ids("", MediaKindFilter::Kind(MediaKind::Audio)),
      vec!["d"]
    );
    assert_eq!(
      kept_ids("logo", MediaKindFilter::Kind(MediaKind::Image)),
      vec!["c"]
    );
    assert_eq!(
      kept_ids("logo", MediaKindFilter::Kind(MediaKind::Video)),
      Vec::<&'static str>::new()
    );
    assert_eq!(
      kept_ids("zzz", MediaKindFilter::All),
      Vec::<&'static str>::new()
    );
    assert_eq!(
      kept_ids("   ", MediaKindFilter::All),
      vec!["a", "b", "c", "d"]
    );
  }

  #[test]
  fn pick_media_kind_chips_in_fixed_order() {
    let values: Vec<MediaKindFilter> = media_kind_chips(&entries())
      .into_iter()
      .map(|chip| chip.value)
      .collect();
    assert_eq!(
      values,
      vec![
        MediaKindFilter::All,
        MediaKindFilter::Kind(MediaKind::Video),
        MediaKindFilter::Kind(MediaKind::Image),
        MediaKindFilter::Kind(MediaKind::Audio),
      ]
    );

    let only_b: Vec<Entry> = entries().into_iter().filter(|e| e.id == "b").collect();
    let values: Vec<MediaKindFilter> = media_kind_chips(&only_b)
      .into_iter()
      .map(|chip| chip.value)
      .collect();
    assert_eq!(
      values,
      vec![
        MediaKindFilter::All,
        MediaKindFilter::Kind(MediaKind::Image),
      ]
    );

    let none: Vec<Entry> = Vec::new();
    assert_eq!(
      media_kind_chips(&none),
      vec![MediaKindChip {
        value: MediaKindFilter::All,
        label: "All",
      }]
    );

    let labels: Vec<&'static str> = media_kind_chips(&entries())
      .into_iter()
      .map(|chip| chip.label)
      .collect();
    assert_eq!(labels, vec!["All", "Video", "Image", "Audio"]);
  }

  const NOW_UTC: i64 = 1_797_071_400_000;
  const NOW_PLUS_7: i64 = 1_797_046_200_000;

  fn song(slug: &str, extra: serde_json::Value) -> SongSummary {
    let mut value =
      json!({"slug": slug, "title": slug, "tags": [], "collections": [], "slideCount": 1});
    if let (Some(base), serde_json::Value::Object(extra_map)) = (value.as_object_mut(), extra) {
      for (key, item) in extra_map {
        base.insert(key, item);
      }
    }
    serde_json::from_value(value).expect("song json")
  }

  fn songs() -> Vec<SongSummary> {
    vec![
      song(
        "amazing-grace",
        json!({"tags": ["Hymn", "Sunday"], "collections": ["Sunday Worship"], "lastPresentedAt": "2026-12-10T09:00:00.000Z"}),
      ),
      song("broken", json!({"corrupt": true})),
      song(
        "goodness-of-god",
        json!({"author": "Bethel", "tags": ["sunday"], "collections": ["sunday worship", "Youth"], "lastPresentedAt": "2026-12-11T09:00:00.000Z"}),
      ),
      song("living-hope", json!({"tags": ["Easter"]})),
    ]
  }

  fn options(
    smart: LibrarySmartFilter,
    collection: Option<&str>,
    query: &str,
  ) -> SongFilterOptions {
    SongFilterOptions {
      smart,
      collection: collection.map(str::to_string),
      query: query.to_string(),
      matched_slugs: None,
    }
  }

  fn fts(
    smart: LibrarySmartFilter,
    collection: Option<&str>,
    query: &str,
    matched: &[&str],
  ) -> SongFilterOptions {
    SongFilterOptions {
      matched_slugs: Some(matched.iter().map(|slug| slug.to_string()).collect()),
      ..options(smart, collection, query)
    }
  }

  fn slugs(list: &[SongSummary]) -> Vec<&str> {
    list.iter().map(|item| item.slug.as_str()).collect()
  }

  #[test]
  fn songs_collect_tags_and_collections() {
    assert_eq!(
      collect_song_tags(&songs()),
      vec!["Easter", "Hymn", "Sunday"]
    );
    assert_eq!(
      collect_song_collections(&songs()),
      vec![
        CollectionCount {
          name: "Sunday Worship".to_string(),
          count: 2
        },
        CollectionCount {
          name: "Youth".to_string(),
          count: 1
        },
      ]
    );
  }

  #[test]
  fn songs_filter_all_tag_flagged_and_recent() {
    let all = songs();
    let list = filter_songs(&all, &options(LibrarySmartFilter::All, None, ""));
    assert_eq!(
      slugs(&list),
      vec!["amazing-grace", "broken", "goodness-of-god", "living-hope"]
    );

    let list = filter_songs(
      &all,
      &options(LibrarySmartFilter::Tag("SUNDAY".to_string()), None, ""),
    );
    assert_eq!(slugs(&list), vec!["amazing-grace", "goodness-of-god"]);

    let list = filter_songs(&all, &options(LibrarySmartFilter::Flagged, None, ""));
    assert_eq!(slugs(&list), vec!["broken"]);

    let list = filter_songs(&all, &options(LibrarySmartFilter::Recent, None, ""));
    assert_eq!(slugs(&list), vec!["goodness-of-god", "amazing-grace"]);
  }

  #[test]
  fn songs_combine_collection_and_query() {
    let all = songs();
    let check = |collection: Option<&str>, query: &str| -> Vec<String> {
      let list = filter_songs(&all, &options(LibrarySmartFilter::All, collection, query));
      slugs(&list).into_iter().map(str::to_string).collect()
    };
    assert_eq!(check(Some("youth"), ""), vec!["goodness-of-god"]);
    assert_eq!(
      check(Some("Sunday Worship"), "bethel"),
      vec!["goodness-of-god"]
    );
    assert_eq!(check(None, "easter"), vec!["living-hope"]);
    assert_eq!(check(Some(""), ""), Vec::<String>::new());
    assert_eq!(check(None, "  GOD  "), vec!["goodness-of-god"]);
    assert_eq!(check(None, "bethel  hymn"), Vec::<String>::new());
    assert_eq!(
      check(None, "goodness-of-god bethel"),
      vec!["goodness-of-god"]
    );
  }

  #[test]
  fn songs_matched_slugs_replace_query_and_order_result() {
    let all = songs();
    let check = |options: SongFilterOptions| -> Vec<String> {
      let list = filter_songs(&all, &options);
      slugs(&list).into_iter().map(str::to_string).collect()
    };
    assert_eq!(
      check(fts(
        LibrarySmartFilter::All,
        None,
        "zzz",
        &["living-hope", "amazing-grace"]
      )),
      vec!["living-hope", "amazing-grace"]
    );
    assert_eq!(
      check(fts(LibrarySmartFilter::All, None, "", &["living-hope"])),
      vec!["amazing-grace", "broken", "goodness-of-god", "living-hope"]
    );
    assert_eq!(
      check(fts(LibrarySmartFilter::All, None, "x", &[])),
      Vec::<String>::new()
    );
    assert_eq!(
      check(fts(
        LibrarySmartFilter::All,
        None,
        "x",
        &["broken", "living-hope", "broken"]
      )),
      vec!["living-hope", "broken"]
    );
    assert_eq!(
      check(fts(
        LibrarySmartFilter::Tag("sunday".to_string()),
        None,
        "x",
        &["goodness-of-god", "living-hope", "amazing-grace"],
      )),
      vec!["goodness-of-god", "amazing-grace"]
    );
    assert_eq!(
      check(fts(
        LibrarySmartFilter::Recent,
        None,
        "x",
        &["amazing-grace", "goodness-of-god"]
      )),
      vec!["goodness-of-god", "amazing-grace"]
    );
    assert_eq!(
      check(fts(
        LibrarySmartFilter::All,
        Some("Youth"),
        "x",
        &["amazing-grace", "goodness-of-god"]
      )),
      vec!["goodness-of-god"]
    );
    assert_eq!(
      check(options(LibrarySmartFilter::All, None, "easter")),
      vec!["living-hope"]
    );
  }

  #[test]
  fn songs_recent_is_capped_and_input_is_unchanged() {
    let many: Vec<SongSummary> = (0..RECENT_SONG_LIMIT + 5)
      .map(|index| {
        song(
          &format!("s-{index}"),
          json!({"lastPresentedAt": format!("2026-01-{:02}T00:00:00.000Z", index + 1)}),
        )
      })
      .collect();
    let before: Vec<String> = many.iter().map(|item| item.slug.clone()).collect();
    let recent = filter_songs(&many, &options(LibrarySmartFilter::Recent, None, ""));
    assert_eq!(recent.len(), RECENT_SONG_LIMIT);
    assert_eq!(recent[0].slug, "s-24");
    let after: Vec<String> = many.iter().map(|item| item.slug.clone()).collect();
    assert_eq!(after, before);
  }

  #[test]
  fn songs_last_used_in_utc() {
    let cases: [(i64, &str); 12] = [
      (1_797_033_600_000, "Today"),
      (1_797_116_400_000, "Today"),
      (1_797_030_000_000, "Yesterday"),
      (1_796_893_200_000, "2 days ago"),
      (1_796_547_600_000, "6 days ago"),
      (1_796_461_200_000, "Dec 5"),
      (1_765_184_400_000, "Dec 8, 2025"),
      (1_797_152_400_000, "Dec 13"),
      (1_798_880_400_000, "Jan 2, 2027"),
      (1_796_947_200_000, "Yesterday"),
      (1_796_515_200_000, "6 days ago"),
      (1_767_268_800_000, "Jan 1"),
    ];
    for (ms, want) in cases {
      assert_eq!(format_last_used(Some(ms), NOW_UTC, 0), want, "ms={ms}");
    }
  }

  #[test]
  fn songs_last_used_in_utc_plus_7() {
    let cases: [(i64, &str); 12] = [
      (1_797_008_400_000, "Today"),
      (1_797_091_200_000, "Today"),
      (1_797_004_800_000, "Yesterday"),
      (1_796_868_000_000, "2 days ago"),
      (1_796_522_400_000, "6 days ago"),
      (1_796_436_000_000, "Dec 5"),
      (1_765_159_200_000, "Dec 8, 2025"),
      (1_797_127_200_000, "Dec 13"),
      (1_798_855_200_000, "Jan 2, 2027"),
      (1_796_922_000_000, "Yesterday"),
      (1_796_490_000_000, "6 days ago"),
      (1_767_243_600_000, "Jan 1"),
    ];
    for (ms, want) in cases {
      assert_eq!(format_last_used(Some(ms), NOW_PLUS_7, 420), want, "ms={ms}");
    }
  }

  #[test]
  fn songs_last_used_missing() {
    assert_eq!(format_last_used(None, NOW_UTC, 0), "\u{2014}");
  }
}
