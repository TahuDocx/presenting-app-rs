//! build -- gives the Windows program its icon, name and version (Explorer, Task Manager, firewall question).
//! Layer: app  Rank: build script
//! Invariant: writes a `.res` file by hand, so no resource compiler and no crate is needed; other systems
//!   get nothing.

use std::error::Error;
use std::path::PathBuf;

const ICON_FILE: &str = "../../resources/icons/app/icon.ico";
const PRODUCT: &str = "Presenting App RS";

const TYPE_ICON: u16 = 3;
const TYPE_ICON_GROUP: u16 = 14;
const TYPE_VERSION: u16 = 16;

/// Links the resources into the program on Windows.
///
/// # Errors
/// Fails when the icon cannot be read or the output folder cannot be written.
///
/// # Side Effects
/// Writes `app.res` to `OUT_DIR`.
fn main() -> Result<(), Box<dyn Error>> {
  println!("cargo:rerun-if-changed=build.rs");
  println!("cargo:rerun-if-changed={ICON_FILE}");
  if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
    return Ok(());
  }
  let mut resources = resource(0, 0, &[]); // a .res file starts with an empty one
  resources.extend(icon_resources(&std::fs::read(ICON_FILE)?)?);
  resources.extend(resource(
    TYPE_VERSION,
    1,
    &version_info(&std::env::var("CARGO_PKG_VERSION")?),
  ));
  let file = PathBuf::from(std::env::var("OUT_DIR")?).join("app.res");
  std::fs::write(&file, resources)?;
  println!("cargo:rustc-link-arg-bins={}", file.display());
  Ok(())
}

/// One resource: header, data, and zeros up to a multiple of four bytes.
fn resource(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
  let language: u16 = if kind == 0 { 0 } else { 0x0409 };
  let mut out = Vec::new();
  out.extend((data.len() as u32).to_le_bytes());
  out.extend(32u32.to_le_bytes()); // size of this header
  for number in [0xFFFF, kind, 0xFFFF, id, 0, 0, 0, language, 0, 0, 0, 0] {
    out.extend(u16::to_le_bytes(number));
  }
  out.extend(data);
  pad(&mut out);
  out
}

/// Every picture of an `.ico` file as its own resource, and the group that lists them.
fn icon_resources(ico: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
  let count = u16::from_le_bytes([ico[4], ico[5]]);
  let mut group = ico[..6].to_vec();
  let mut out = Vec::new();
  for id in 1..=count {
    let entry = &ico[6 + 16 * (usize::from(id) - 1)..][..16];
    let size = u32::from_le_bytes(entry[8..12].try_into()?) as usize;
    let start = u32::from_le_bytes(entry[12..16].try_into()?) as usize;
    out.extend(resource(TYPE_ICON, id, &ico[start..start + size]));
    group.extend(&entry[..12]);
    group.extend(id.to_le_bytes());
  }
  out.extend(resource(TYPE_ICON_GROUP, 1, &group));
  Ok(out)
}

/// The `VS_VERSIONINFO` block with the name and the version of the app.
fn version_info(version: &str) -> Vec<u8> {
  let mut parts = version
    .split(['.', '-', '+'])
    .map(|part| part.parse().unwrap_or(0));
  let [major, minor, patch] = [(); 3].map(|()| parts.next().unwrap_or(0u32));
  let (high, low) = (major << 16 | minor, patch << 16);
  // signature, structure version, file version, product version, flags mask, flags, Windows, program
  let fixed = [
    0xFEEF_04BD,
    0x0001_0000,
    high,
    low,
    high,
    low,
    0x3F,
    0,
    0x0004_0004,
    1,
    0,
    0,
    0,
  ];
  let fixed: Vec<u8> = fixed.iter().flat_map(|part| part.to_le_bytes()).collect();
  let strings = [
    ("FileDescription", PRODUCT),
    ("ProductName", PRODUCT),
    ("FileVersion", version),
    ("ProductVersion", version),
    ("InternalName", "presenting-app"),
    ("OriginalFilename", "presenting-app.exe"),
    ("LegalCopyright", "GNU General Public License v3.0"),
  ];
  let strings = strings.map(|(name, text)| {
    let value = wide(text);
    block(name, 1, (value.len() / 2) as u16, &value, &[])
  });
  let table = block("040904B0", 1, 0, &[], &strings); // US English, Unicode
  let translation = block("Translation", 0, 4, &[0x09, 0x04, 0xB0, 0x04], &[]);
  let children = [
    block("StringFileInfo", 1, 0, &[], &[table]),
    block("VarFileInfo", 1, 0, &[], &[translation]),
  ];
  block("VS_VERSION_INFO", 0, fixed.len() as u16, &fixed, &children)
}

/// A block of the version tree: length, length of the value, kind, name, value, child blocks.
fn block(name: &str, kind: u16, value_len: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
  let mut out = vec![0, 0];
  out.extend(value_len.to_le_bytes());
  out.extend(kind.to_le_bytes());
  out.extend(wide(name));
  pad(&mut out);
  out.extend(value);
  for child in children {
    pad(&mut out);
    out.extend(child);
  }
  let length = out.len() as u16;
  out[..2].copy_from_slice(&length.to_le_bytes());
  out
}

/// UTF-16 text with its final zero.
fn wide(text: &str) -> Vec<u8> {
  let units = text.encode_utf16().chain([0]);
  units.flat_map(u16::to_le_bytes).collect()
}

/// Zeros up to a multiple of four bytes.
fn pad(out: &mut Vec<u8>) {
  out.resize(out.len().next_multiple_of(4), 0);
}
