//! presenting_core::portable_paths -- Cross-OS portable `media/<rel>` path normalization and legacy remapping.
//! Layer: core  Rank: 1 (depends only on core::js_text and std)
//! Invariant: Portable relative paths always use `/` separators, start with `media/`, and never contain `..`, NUL, or drive prefixes.

use std::collections::{BTreeMap, HashSet};

use crate::js_text::js_trim;

/// Whether a segment starts with a Windows drive designator (`C:`, `d:`, ...).
fn has_windows_drive_prefix(text: &str) -> bool {
  let bytes = text.as_bytes();
  bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Percent-encode one path segment like JS `encodeURIComponent`.
fn encode_uri_component(segment: &str) -> String {
  let mut out = String::new();
  for &byte in segment.as_bytes() {
    if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
      out.push(char::from(byte));
    } else {
      out.push_str(&format!("%{byte:02X}"));
    }
  }
  out
}

/// Convert an absolute OS path string into a `media://local/...` URL.
#[must_use]
pub fn path_to_media_url_str(abs_path: &str) -> String {
  let text = abs_path.replace('\\', "/");
  let trimmed = text.strip_prefix('/').unwrap_or(text.as_str());
  let segments: Vec<String> = trimmed
    .split('/')
    .enumerate()
    .map(|(index, segment)| {
      if index == 0 && segment.len() == 2 && has_windows_drive_prefix(segment) {
        segment.to_string()
      } else {
        encode_uri_component(segment)
      }
    })
    .collect();
  format!("media://local/{}", segments.join("/"))
}

/// Hydrate a stored portable `media/<rel>` reference into a `media://local/...` URL against `library_dir`.
///
/// Legacy `media://` URLs and external paths are returned unchanged.
#[must_use]
pub fn hydrate_media_ref_to_url(stored: &str, library_dir: &str) -> String {
  let Some(rel) = normalize_portable_media_rel(stored) else {
    return stored.to_string();
  };
  let lib = library_dir.replace('\\', "/");
  let lib_trimmed = lib.trim_end_matches('/');
  let joined = if lib_trimmed.is_empty() {
    rel
  } else {
    format!("{lib_trimmed}/{rel}")
  };
  path_to_media_url_str(&joined)
}

/// Normalize a portable library-relative media path (`media/<rel>`) with `/` separators.
///
/// Returns `None` for empty strings, URLs, absolute/drive paths, NUL bytes, `..` traversal,
/// paths outside `media/`, or bare `media`/`media/` with no file segment.
#[must_use]
pub fn normalize_portable_media_rel(raw: &str) -> Option<String> {
  if raw.contains('\0') {
    return None;
  }
  let replaced = raw.replace('\\', "/");
  let trimmed = js_trim(&replaced);
  if trimmed.is_empty()
    || trimmed.starts_with('/')
    || has_windows_drive_prefix(trimmed)
    || trimmed.contains("://")
  {
    return None;
  }
  let mut segments: Vec<&str> = Vec::new();
  for seg in trimmed.split('/') {
    if seg.is_empty() || seg == "." {
      continue;
    }
    if seg == ".." {
      return None;
    }
    segments.push(seg);
  }
  if segments.len() < 2 || !segments[0].eq_ignore_ascii_case("media") {
    return None;
  }
  Some(format!("media/{}", segments[1..].join("/")))
}

/// True when `raw` is a valid library-relative `media/<rel>` path.
#[must_use]
pub fn is_portable_media_rel(raw: &str) -> bool {
  normalize_portable_media_rel(raw).is_some()
}

/// Decode `%XX` sequences like JS `decodeURIComponent`; returns `None` on invalid hex or non-UTF-8.
fn decode_uri_component(text: &str) -> Option<String> {
  let mut bytes = Vec::with_capacity(text.len());
  let mut rest = text.as_bytes();
  while let [first, tail @ ..] = rest {
    rest = tail;
    if *first != b'%' {
      bytes.push(*first);
      continue;
    }
    let code = std::str::from_utf8(tail.get(..2)?).ok()?;
    if !code.bytes().all(|digit| digit.is_ascii_hexdigit()) {
      return None;
    }
    bytes.push(u8::from_str_radix(code, 16).ok()?);
    rest = &tail[2..];
  }
  String::from_utf8(bytes).ok()
}

/// Decode a `media://` URL (`media://local/...`, `media://file/...`, `media://media/...`, `media:///...`)
/// into a normalized cross-OS path string (`C:/...` for Windows drives, `/...` for POSIX).
///
/// Rejects other schemes/hosts, invalid percent-encoding, NUL bytes, and `..` traversal.
#[must_use]
pub fn decode_media_url(url: &str) -> Option<String> {
  let rest = url.strip_prefix("media://")?;
  let (host, path) = rest.split_once('/')?;
  if !matches!(host, "" | "local" | "file" | "media") {
    return None;
  }
  let path = path.split(['?', '#']).next().unwrap_or_default();
  let decoded = decode_uri_component(path)?;
  if decoded.is_empty()
    || decoded.contains('\0')
    || decoded.split(['/', '\\']).any(|part| part == "..")
  {
    return None;
  }
  let normalized = decoded.replace('\\', "/");
  let stripped = normalized.trim_start_matches('/');
  if stripped.is_empty() {
    return None;
  }
  if has_windows_drive_prefix(stripped) {
    Some(stripped.to_string())
  } else {
    Some(format!("/{stripped}"))
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AbsRoot {
  WindowsDrive(char),
  Posix,
}

/// Parse an absolute Windows (`C:/...`) or POSIX (`/...`) path into its root and collapsed segments.
fn parse_absolute_any_os(raw: &str) -> Option<(AbsRoot, Vec<String>)> {
  if raw.contains('\0') {
    return None;
  }
  let replaced = raw.replace('\\', "/");
  let trimmed = js_trim(&replaced);
  if trimmed.is_empty() {
    return None;
  }

  let (root, rest) = if has_windows_drive_prefix(trimmed) {
    let drive = trimmed.as_bytes()[0].to_ascii_uppercase() as char;
    let after = trimmed.get(2..).unwrap_or_default();
    if !after.is_empty() && !after.starts_with('/') {
      return None;
    }
    (AbsRoot::WindowsDrive(drive), after)
  } else if let Some(after) = trimmed.strip_prefix('/') {
    (AbsRoot::Posix, after)
  } else {
    return None;
  };

  let mut segments: Vec<String> = Vec::new();
  for seg in rest.split('/') {
    if seg.is_empty() || seg == "." {
      continue;
    }
    if seg == ".." {
      segments.pop();
      continue;
    }
    segments.push(seg.to_string());
  }
  Some((root, segments))
}

/// Canonical string key for matching external paths in an explicit transfer map across OS/case differences.
#[must_use]
pub fn normalize_media_lookup_key(raw: &str) -> Option<String> {
  let candidate = decode_media_url(raw).unwrap_or_else(|| js_trim(raw).to_string());
  if let Some((root, segments)) = parse_absolute_any_os(&candidate) {
    let joined = segments.join("/");
    return Some(match root {
      AbsRoot::WindowsDrive(drive) => format!("{drive}:/{}", joined.to_lowercase()),
      AbsRoot::Posix => format!("/{joined}"),
    });
  }
  normalize_portable_media_rel(&candidate)
}

/// Convert a local path or `media://` URL into portable `media/<rel>` when it lies inside `<library_dir>/media/`.
///
/// Works for both Windows (`C:\...`, `C:/...`) and POSIX (`/...`) paths on any host OS.
/// Values outside `<library_dir>/media/` are returned unchanged.
#[must_use]
pub fn to_portable_media_ref(raw: &str, library_dir: &str) -> String {
  if let Some(rel) = normalize_portable_media_rel(raw) {
    return rel;
  }
  let candidate = decode_media_url(raw).unwrap_or_else(|| js_trim(raw).to_string());
  let (Some((cand_root, cand_segs)), Some((lib_root, lib_segs))) = (
    parse_absolute_any_os(&candidate),
    parse_absolute_any_os(library_dir),
  ) else {
    return raw.to_string();
  };
  if cand_root != lib_root || cand_segs.len() <= lib_segs.len() + 1 {
    return raw.to_string();
  }
  let case_insensitive = matches!(cand_root, AbsRoot::WindowsDrive(_));
  let seg_eq = |left: &str, right: &str| {
    if case_insensitive {
      left.eq_ignore_ascii_case(right)
    } else {
      left == right
    }
  };
  let prefix_matches = lib_segs
    .iter()
    .zip(cand_segs.iter())
    .all(|(lib, cand)| seg_eq(lib, cand));
  if !prefix_matches || !seg_eq(&cand_segs[lib_segs.len()], "media") {
    return raw.to_string();
  }
  format!("media/{}", cand_segs[lib_segs.len() + 1..].join("/"))
}

fn find_known_rel(candidate: &str, known_media_rels: &HashSet<String>) -> Option<String> {
  if known_media_rels.contains(candidate) {
    return Some(candidate.to_string());
  }
  known_media_rels
    .iter()
    .find(|known| known.eq_ignore_ascii_case(candidate))
    .cloned()
}

/// Remap a legacy absolute Windows/POSIX path, `media://` URL, or portable `media/<rel>` reference
/// against an explicit external-media map and the set of known `media/<rel>` entries in a transfer archive.
///
/// Returns `Some("media/<rel>")` when matched, or `None` when no safe mapping exists.
#[must_use]
pub fn remap_media_ref_to_portable(
  raw: &str,
  explicit_map: &BTreeMap<String, String>,
  known_media_rels: &HashSet<String>,
) -> Option<String> {
  if raw.contains('\0') {
    return None;
  }
  // 1. Direct portable `media/<rel>` reference.
  if let Some(rel) = normalize_portable_media_rel(raw) {
    return find_known_rel(&rel, known_media_rels);
  }
  // 2. Explicit map (exact raw string or normalized cross-OS path/URL key).
  if let Some(mapped) = explicit_map.get(raw)
    && let Some(rel) = normalize_portable_media_rel(mapped)
  {
    return find_known_rel(&rel, known_media_rels).or(Some(rel));
  }
  if let Some(lookup_key) = normalize_media_lookup_key(raw) {
    for (source, mapped) in explicit_map {
      if normalize_media_lookup_key(source).as_deref() == Some(lookup_key.as_str())
        && let Some(rel) = normalize_portable_media_rel(mapped)
      {
        return find_known_rel(&rel, known_media_rels).or(Some(rel));
      }
    }
  }
  // 3. Legacy absolute path or `media://` URL containing a `/media/<rel>` suffix present in the archive.
  let decoded = decode_media_url(raw).unwrap_or_else(|| js_trim(raw).to_string());
  if decoded.contains('\0') || decoded.split(['/', '\\']).any(|seg| seg == "..") {
    return None;
  }
  let (_, segments) = parse_absolute_any_os(&decoded)?;
  for index in (0..segments.len()).rev() {
    if segments[index].eq_ignore_ascii_case("media") && index + 1 < segments.len() {
      let candidate = format!("media/{}", segments[index + 1..].join("/"));
      if let Some(found) = find_known_rel(&candidate, known_media_rels) {
        return Some(found);
      }
    }
  }
  None
}
