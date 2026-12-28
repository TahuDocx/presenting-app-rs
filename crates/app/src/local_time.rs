//! presenting_app::local_time -- The system's offset from UTC, asked with a system program.
//! Layer: app  Rank: 4 (std only)
//! Invariant: read once per run; 0 when the system does not tell.

use std::process::Command;
use std::sync::OnceLock;

/// Local time minus UTC, in minutes; 0 when the system does not tell.
///
/// shortcut: read once; read it again when a clock change while open must count.
pub fn utc_offset_minutes() -> i32 {
  static OFFSET: OnceLock<i32> = OnceLock::new();
  *OFFSET.get_or_init(read_offset)
}

fn read_offset() -> i32 {
  if cfg!(windows) {
    let key = r"HKLM\SYSTEM\CurrentControlSet\Control\TimeZoneInformation";
    let text = output_of("reg", &["query", key, "/v", "ActiveTimeBias"]);
    text.and_then(|text| parse_time_bias(&text)).unwrap_or(0)
  } else {
    let text = output_of("date", &["+%z"]);
    text.and_then(|text| parse_date_offset(&text)).unwrap_or(0)
  }
}

fn output_of(program: &str, args: &[&str]) -> Option<String> {
  let mut command = Command::new(program);
  command.args(args);
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up
  }
  let output = command.output().ok()?;
  String::from_utf8(output.stdout).ok()
}

/// `ActiveTimeBias    REG_DWORD    0xfffffe5c` is UTC minus local time.
fn parse_time_bias(text: &str) -> Option<i32> {
  let hex = text.split_whitespace().last()?.strip_prefix("0x")?;
  let bias = u32::from_str_radix(hex, 16).ok()?.cast_signed();
  bias.checked_neg()
}

/// `+0730` or `-0330`.
fn parse_date_offset(text: &str) -> Option<i32> {
  let value: i32 = text.trim().parse().ok()?;
  Some(value / 100 * 60 + value % 100)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn the_utc_offset_is_read() {
    let query = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\r\n    ActiveTimeBias    REG_DWORD    ";
    let bias = |hex: &str| parse_time_bias(&format!("{query}{hex}\r\n"));
    assert_eq!(bias("0xfffffe5c"), Some(420));
    assert_eq!(bias("0x12c"), Some(-300));
    assert_eq!(parse_time_bias("ERROR"), None);
    assert_eq!(parse_date_offset("+0730\n"), Some(450));
    assert_eq!(parse_date_offset("-0330\n"), Some(-210));
    assert!(utc_offset_minutes().abs() <= 14 * 60);
  }
}
