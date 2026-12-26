//! remote_server::static_files -- Serves React's built phone bundle (`out/remote`) unchanged.
//! Layer: remote-server  Rank: 0 (std only)
//! Invariant: no request path can read a file outside the static folder.

use std::path::{Path, PathBuf};

const HTML: &str = "text/html; charset=utf-8";
const PLAIN: &str = "text/plain; charset=utf-8";

/// Response for one static request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticResponse {
  /// HTTP status.
  pub status: u16,
  /// `Content-Type` value.
  pub content_type: &'static str,
  /// `Cache-Control` value, on success only.
  pub cache_control: Option<&'static str>,
  /// Body bytes.
  pub body: Vec<u8>,
}

fn plain(status: u16, text: &str) -> StaticResponse {
  StaticResponse {
    status,
    content_type: PLAIN,
    cache_control: None,
    body: text.as_bytes().to_vec(),
  }
}

fn mime_for(extension: &str) -> &'static str {
  match extension {
    "html" => HTML,
    "js" | "mjs" => "application/javascript; charset=utf-8",
    "css" => "text/css; charset=utf-8",
    "json" => "application/json; charset=utf-8",
    "svg" => "image/svg+xml",
    "png" => "image/png",
    "ico" => "image/x-icon",
    "woff2" => "font/woff2",
    _ => "application/octet-stream",
  }
}

/// JS `decodeURIComponent`; `None` for a bad escape or invalid UTF-8.
#[must_use]
pub fn percent_decode(text: &str) -> Option<String> {
  let mut bytes = Vec::with_capacity(text.len());
  let mut rest = text.bytes();
  while let Some(byte) = rest.next() {
    if byte == b'%' {
      let high = char::from(rest.next()?).to_digit(16)?;
      let low = char::from(rest.next()?).to_digit(16)?;
      bytes.push(u8::try_from(high * 16 + low).ok()?);
    } else {
      bytes.push(byte);
    }
  }
  String::from_utf8(bytes).ok()
}

/// `relative` under `root` with `.` and `..` resolved; `None` when it would leave `root`.
fn resolve_inside(root: &Path, relative: &str) -> Option<PathBuf> {
  let mut parts: Vec<&str> = Vec::new();
  for part in relative.split(['/', '\\']) {
    match part {
      "" | "." => {}
      ".." => {
        parts.pop()?;
      }
      _ if part.contains(':') => return None,
      _ => parts.push(part),
    }
  }
  Some(root.join(parts.iter().collect::<PathBuf>()))
}

/// Answer a GET for `url_path` (still percent-encoded, no query) from `static_root`.
/// Paths without a file extension that match no file get `index.html` (SPA routes).
///
/// # Side Effects
/// Reads one file.
#[must_use]
pub fn serve_static_asset(static_root: &Path, url_path: &str) -> StaticResponse {
  let Some(decoded) = percent_decode(url_path) else {
    return plain(400, "Bad Request");
  };
  let relative = decoded.trim_start_matches('/');
  let Some(candidate) = resolve_inside(static_root, relative) else {
    return plain(403, "Forbidden");
  };
  let target = if candidate.is_file() {
    candidate
  } else if !candidate.exists() && candidate.extension().is_some() {
    return plain(404, "Not Found");
  } else {
    static_root.join("index.html")
  };

  let Ok(body) = std::fs::read(&target) else {
    return plain(
      503,
      "Remote SPA bundle not built. Run npm run build:remote.",
    );
  };
  let extension = target
    .extension()
    .map(|e| e.to_string_lossy().to_lowercase())
    .unwrap_or_default();
  StaticResponse {
    status: 200,
    content_type: mime_for(&extension),
    cache_control: Some(if extension == "html" {
      "no-cache"
    } else {
      "public, max-age=300"
    }),
    body,
  }
}
