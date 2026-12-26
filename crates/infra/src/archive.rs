//! infra::archive -- ZIP entry name sanitization and PKZIP archive writer.
//! Layer: infra  Rank: 1 (depends only on core)
//! Invariant: Every entry name written to a ZIP is relative, slash-normalized, and free of traversal segments; all zip/io failures surface as AppError with code IoError.

use std::io::{Cursor, Read, Write};

use presenting_core::js_text::js_trim;

use crate::error::{AppError, AppErrorCode, AppResult};

/// One file of an archive (React `ZipEntryInput` / `ZipEntry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
  /// Relative slash-separated path of the entry inside the archive.
  pub name: String,
  /// Raw file payload bytes.
  pub data: Vec<u8>,
}

/// Local date/time written into each entry (DOS format, 2 s steps). Default = 1980-01-01 00:00:00.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZipTime {
  /// Calendar year (DOS range 1980..=2107).
  pub year: u16,
  /// Month of year (1..=12).
  pub month: u8,
  /// Day of month (1..=31).
  pub day: u8,
  /// Hour of day (0..=23).
  pub hour: u8,
  /// Minute of hour (0..=59).
  pub minute: u8,
  /// Second of minute (0..=59, encoded in 2 s steps).
  pub second: u8,
}

impl Default for ZipTime {
  fn default() -> Self {
    Self {
      year: 1980,
      month: 1,
      day: 1,
      hour: 0,
      minute: 0,
      second: 0,
    }
  }
}

fn zip_write_err(err: &dyn std::fmt::Display) -> AppError {
  AppError::new(AppErrorCode::IoError, "Failed to write ZIP archive.").with_detail(err.to_string())
}

/// Normalize and validate a ZIP entry relative path, rejecting zip-slip traversal and absolute/drive paths.
///
/// # Errors
/// Returns `AppErrorCode::InvalidInput` if `raw_name` contains a NUL byte, is empty after trimming,
/// starts with `/` or a Windows drive prefix, has no path segments left, or contains a `..` segment.
pub fn sanitize_zip_entry_name(raw_name: &str) -> AppResult<String> {
  if raw_name.contains('\0') {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "ZIP entry name is invalid.",
    ));
  }
  let replaced = raw_name.replace('\\', "/");
  let slash_normalized = js_trim(&replaced);
  if slash_normalized.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "ZIP entry name cannot be empty.",
    ));
  }
  let bytes = slash_normalized.as_bytes();
  let has_drive_prefix = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
  if slash_normalized.starts_with('/') || has_drive_prefix {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("ZIP entry path must be relative: \"{raw_name}\""),
    ));
  }
  let segments: Vec<&str> = slash_normalized
    .split('/')
    .filter(|seg| !seg.is_empty() && *seg != ".")
    .collect();
  if segments.is_empty() || segments.contains(&"..") {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("ZIP entry path traversal blocked: \"{raw_name}\""),
    ));
  }
  Ok(segments.join("/"))
}

/// Pack `entries` into a standard PKZIP 2.0 `.zip` byte vector (no zip64, UTF-8 names).
///
/// # Errors
/// Returns `AppErrorCode::InvalidInput` if any entry name fails [`sanitize_zip_entry_name`].
/// Returns `AppErrorCode::IoError` if building the timestamp or writing the archive fails.
pub fn create_zip_buffer(entries: &[ZipEntry], time: ZipTime) -> AppResult<Vec<u8>> {
  let modified = ::zip::DateTime::from_date_and_time(
    time.year,
    time.month,
    time.day,
    time.hour,
    time.minute,
    time.second,
  )
  .map_err(|err| zip_write_err(&err))?;

  let mut writer = ::zip::ZipWriter::new(Cursor::new(Vec::new()));
  for entry in entries {
    let safe_name = sanitize_zip_entry_name(&entry.name)?;
    let method = if entry.data.is_empty() {
      ::zip::CompressionMethod::Stored
    } else {
      ::zip::CompressionMethod::Deflated
    };
    let opts = ::zip::write::SimpleFileOptions::default()
      .compression_method(method)
      .last_modified_time(modified)
      .large_file(false);
    writer
      .start_file(safe_name, opts)
      .map_err(|err| zip_write_err(&err))?;
    writer
      .write_all(&entry.data)
      .map_err(|err| zip_write_err(&err))?;
  }
  let cursor = writer.finish().map_err(|err| zip_write_err(&err))?;
  Ok(cursor.into_inner())
}

/// Extract all file entries from a PKZIP 2.0 buffer, validating paths and CRC32 checksums.
///
/// Explicit directory entries (names ending with `/`) are skipped. Every remaining entry name
/// is validated and normalized with [`sanitize_zip_entry_name`]. Entries are returned in archive
/// order.
///
/// # Errors
/// Returns `AppErrorCode::CorruptData` if `zip_buf` is not a valid ZIP archive, an entry header or
/// name cannot be read, or decompression / CRC32 verification fails.
/// Returns `AppErrorCode::InvalidInput` if any non-directory entry name fails
/// [`sanitize_zip_entry_name`].
pub fn extract_zip_entries(zip_buf: &[u8]) -> AppResult<Vec<ZipEntry>> {
  let mut archive = ::zip::ZipArchive::new(Cursor::new(zip_buf)).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      "Backup file is not a valid ZIP archive (missing EOCD).",
    )
    .with_detail(err.to_string())
  })?;

  let mut results = Vec::with_capacity(archive.len());
  for idx in 0..archive.len() {
    let mut file = archive.by_index(idx).map_err(|err| {
      AppError::new(
        AppErrorCode::CorruptData,
        "ZIP central directory is corrupt.",
      )
      .with_detail(err.to_string())
    })?;
    let raw_name = file
      .name()
      .map_err(|err| {
        AppError::new(AppErrorCode::CorruptData, "ZIP entry name is invalid.")
          .with_detail(err.to_string())
      })?
      .into_owned();
    if raw_name.ends_with('/') {
      continue;
    }
    let safe_name = sanitize_zip_entry_name(&raw_name)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(|err| {
      AppError::new(
        AppErrorCode::CorruptData,
        format!("ZIP CRC32 integrity check failed for \"{safe_name}\"."),
      )
      .with_detail(err.to_string())
    })?;
    results.push(ZipEntry {
      name: safe_name,
      data,
    });
  }

  Ok(results)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::io::Read;

  use super::*;

  #[test]
  fn zip_write_sanitize_accepts() {
    let cases = [
      (r"songs\grace\lyrics.txt", "songs/grace/lyrics.txt"),
      (" songs//./a.txt ", "songs/a.txt"),
      (r"a\b", "a/b"),
      ("./x", "x"),
      ("a/./b/", "a/b"),
      ("a/..b", "a/..b"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        sanitize_zip_entry_name(input).unwrap(),
        expected,
        "input={input:?}"
      );
    }
  }

  #[test]
  fn zip_write_sanitize_rejects() {
    let inputs = [
      "../outside.txt",
      "songs/../../evil.json",
      "/etc/passwd",
      r"C:\Windows\system.ini",
      "..",
      ".",
      "c:x",
      "/a",
      "\0a",
      "",
      "  ",
    ];
    for input in inputs {
      let err = sanitize_zip_entry_name(input).unwrap_err();
      assert_eq!(err.code, AppErrorCode::InvalidInput, "input={input:?}");
    }
    assert_eq!(
      sanitize_zip_entry_name("").unwrap_err().message,
      "ZIP entry name cannot be empty."
    );
    assert_eq!(
      sanitize_zip_entry_name("\0a").unwrap_err().message,
      "ZIP entry name is invalid."
    );
    assert_eq!(
      sanitize_zip_entry_name("/a").unwrap_err().message,
      r#"ZIP entry path must be relative: "/a""#
    );
    assert_eq!(
      sanitize_zip_entry_name("..").unwrap_err().message,
      r#"ZIP entry path traversal blocked: "..""#
    );
  }

  #[test]
  fn zip_write_round_trip_with_zip_crate() {
    let binary_payload = vec![0x00, 0x01, 0xff, 0x42, 0x89, 0x50, 0x4e, 0x47];
    let entries = vec![
      ZipEntry {
        name: "songs/amazing-grace/lyrics.txt".into(),
        data: "Title: Amazing Grace\n[Verse 1]\nKasih setia — éàü\n"
          .as_bytes()
          .to_vec(),
      },
      ZipEntry {
        name: "songs/amazing-grace/song.json".into(),
        data: r#"{"schemaVersion":1,"title":"Amazing Grace"}"#.as_bytes().to_vec(),
      },
      ZipEntry {
        name: "media/sample.bin".into(),
        data: binary_payload,
      },
      ZipEntry {
        name: "empty.txt".into(),
        data: Vec::new(),
      },
    ];

    let buf = create_zip_buffer(&entries, ZipTime::default()).unwrap();
    assert_eq!(&buf[0..4], b"PK\x03\x04");

    let mut archive = ::zip::ZipArchive::new(Cursor::new(buf)).unwrap();
    assert_eq!(archive.len(), entries.len());
    for (idx, expected) in entries.iter().enumerate() {
      let mut file = archive.by_index(idx).unwrap();
      assert_eq!(file.name().unwrap().as_ref(), expected.name.as_str());
      let mut data = Vec::new();
      file.read_to_end(&mut data).unwrap();
      assert_eq!(data, expected.data, "entry={}", expected.name);
    }
  }

  #[test]
  fn zip_write_rejects_bad_name() {
    let err = create_zip_buffer(
      &[ZipEntry {
        name: "../x".into(),
        data: vec![],
      }],
      ZipTime::default(),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  const REACT_ZIP_HEX: &str = "504b030414000008080000508d5de3513d8d0a000000170000000b000000736f6e67732f612e747874cb48cdc9c957c8402701504b030414000008000000508d5d00000000000000000000000009000000656d7074792e747874504b030414000008000000508d5dde0758cb030000000300000005000000622e62696e0001ff504b0102140014000008080000508d5de3513d8d0a000000170000000b0000000000000000000000000000000000736f6e67732f612e747874504b0102140014000008000000508d5d000000000000000000000000090000000000000000000000000033000000656d7074792e747874504b0102140014000008000000508d5dde0758cb030000000300000005000000000000000000000000005a000000622e62696e504b05060000000003000300a3000000800000000000";

  fn decode_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
      .step_by(2)
      .map(|idx| u8::from_str_radix(&hex[idx..idx + 2], 16).unwrap())
      .collect()
  }

  #[test]
  fn zip_extract_reads_react_archive() {
    let zip_buf = decode_hex(REACT_ZIP_HEX);
    let entries = extract_zip_entries(&zip_buf).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].name, "songs/a.txt");
    assert_eq!(entries[0].data, b"hello hello hello hello");
    assert_eq!(entries[1].name, "empty.txt");
    assert!(entries[1].data.is_empty());
    assert_eq!(entries[2].name, "b.bin");
    assert_eq!(entries[2].data, vec![0, 1, 255]);
  }

  #[test]
  fn zip_extract_round_trips_card_044() {
    let binary_payload = vec![0x00, 0x01, 0xff, 0x42, 0x89, 0x50, 0x4e, 0x47];
    let entries = vec![
      ZipEntry {
        name: "songs/amazing-grace/lyrics.txt".into(),
        data: "Title: Amazing Grace\n[Verse 1]\nKasih setia — éàü\n"
          .as_bytes()
          .to_vec(),
      },
      ZipEntry {
        name: "songs/amazing-grace/song.json".into(),
        data: r#"{"schemaVersion":1,"title":"Amazing Grace"}"#.as_bytes().to_vec(),
      },
      ZipEntry {
        name: "media/sample.bin".into(),
        data: binary_payload,
      },
      ZipEntry {
        name: "empty.txt".into(),
        data: Vec::new(),
      },
    ];

    let zip_buf = create_zip_buffer(&entries, ZipTime::default()).unwrap();
    let extracted = extract_zip_entries(&zip_buf).unwrap();
    assert_eq!(extracted, entries);
  }

  #[test]
  fn zip_extract_rejects_corrupt() {
    let valid = create_zip_buffer(
      &[ZipEntry {
        name: "settings.library.json".into(),
        data: r#"{"theme":"dark","backupKeepN":10}"#.as_bytes().to_vec(),
      }],
      ZipTime::default(),
    )
    .unwrap();
    let mut tampered = valid;
    let flip_offset = 30 + "settings.library.json".len() + 2;
    tampered[flip_offset] ^= 0xff;
    let err = extract_zip_entries(&tampered).unwrap_err();
    assert_eq!(err.code, AppErrorCode::CorruptData);

    let err = extract_zip_entries(b"not a zip file at all").unwrap_err();
    assert_eq!(err.code, AppErrorCode::CorruptData);

    let err = extract_zip_entries(b"short").unwrap_err();
    assert_eq!(err.code, AppErrorCode::CorruptData);
  }

  #[test]
  fn zip_extract_rejects_traversal_name() {
    let mut bytes = decode_hex(REACT_ZIP_HEX);
    let needle = b"b.bin";
    let replacement = b"../bb";
    let mut replaced = 0usize;
    let mut idx = 0usize;
    while idx + needle.len() <= bytes.len() {
      if &bytes[idx..idx + needle.len()] == needle {
        bytes[idx..idx + needle.len()].copy_from_slice(replacement);
        replaced += 1;
        idx += needle.len();
      } else {
        idx += 1;
      }
    }
    assert_eq!(replaced, 2);

    let err = extract_zip_entries(&bytes).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  #[test]
  fn zip_bom_names() {
    assert_eq!(
      sanitize_zip_entry_name("\u{feff}songs/a.txt").unwrap(),
      "songs/a.txt"
    );
    assert_eq!(
      sanitize_zip_entry_name("songs/a.txt\u{feff}").unwrap(),
      "songs/a.txt"
    );
    assert_eq!(
      sanitize_zip_entry_name("\u{85}songs/a.txt").unwrap(),
      "\u{85}songs/a.txt"
    );
    assert_eq!(sanitize_zip_entry_name("\u{85}").unwrap(), "\u{85}");
  }

  #[test]
  fn zip_bom_errors() {
    let err = sanitize_zip_entry_name("\u{feff}").unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(err.message, "ZIP entry name cannot be empty.");

    let err = sanitize_zip_entry_name("\u{feff}/abs.txt").unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(
      err.message,
      "ZIP entry path must be relative: \"\u{feff}/abs.txt\""
    );

    let err = sanitize_zip_entry_name("\u{feff}C:/x.txt").unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(
      err.message,
      "ZIP entry path must be relative: \"\u{feff}C:/x.txt\""
    );
  }
}
