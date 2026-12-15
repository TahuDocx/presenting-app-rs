//! build -- compiles the Slint sources of the ui crate into Rust modules.
//! Layer: ui  Rank: build script
//! Invariant: every .slint entry point under `ui/` is compiled; a compile error fails the build.

use std::error::Error;

/// Compiles `ui/control_window.slint` for `slint::include_modules!()`.
///
/// # Errors
/// Returns the Slint compiler error when a .slint file fails to compile.
///
/// # Side Effects
/// Writes generated Rust code to `OUT_DIR`.
fn main() -> Result<(), Box<dyn Error>> {
  // Debug builds keep element ids so headless tests can find elements via `find_by_element_id`.
  let is_debug = std::env::var("PROFILE").is_ok_and(|profile| profile == "debug");
  let config = slint_build::CompilerConfiguration::new()
    .with_edition((1, 19))
    .with_debug_info(is_debug);
  slint_build::compile_with_config("ui/control_window.slint", config)?;
  Ok(())
}
