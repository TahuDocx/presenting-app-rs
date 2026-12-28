//! presenting_app::local_time -- The system's offset from UTC and its way to write the time.
//! Layer: app  Rank: 4 (presenting_core; asks system programs)
//! Invariant: read once per run; UTC and a 12-hour clock when the system does not tell.

use std::process::Command;
use std::sync::OnceLock;

use presenting_core::timers::ClockStyle;

/// Local time minus UTC, in minutes; 0 when the system does not tell.
///
/// shortcut: read once; read it again when a clock change while open must count.
pub fn utc_offset_minutes() -> i32 {
  static OFFSET: OnceLock<i32> = OnceLock::new();
  *OFFSET.get_or_init(read_offset)
}

/// How the system writes the time of day.
///
/// shortcut: only Windows is asked; other systems get the default.
pub fn clock_style() -> ClockStyle {
  static STYLE: OnceLock<ClockStyle> = OnceLock::new();
  *STYLE.get_or_init(|| {
    if !cfg!(windows) {
      return ClockStyle::default();
    }
    let key = r"HKCU\Control Panel\International";
    let text = output_of("reg", &["query", key, "/v", "sTimeFormat"]);
    let style = text.and_then(|text| parse_time_format(&text));
    style.unwrap_or_default()
  })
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

/// `sTimeFormat    REG_SZ    HH:mm:ss`: `H` counts to 23 and `h` to 12; the separator is the one before
/// the minutes. A separator that is a word, as in `HH' h 'mm`, becomes `:`.
fn parse_time_format(text: &str) -> Option<ClockStyle> {
  let format = text.split_once("REG_SZ")?.1.trim();
  format.contains(['H', 'h']).then_some(())?;
  let before_minutes = format[..format.find('m')?].chars().last();
  let is_mark = |mark: &char| mark.is_ascii_punctuation() && *mark != '\'';
  Some(ClockStyle {
    uses_12h: !format.contains('H'),
    separator: before_minutes.filter(is_mark).unwrap_or(':'),
  })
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

  #[test]
  fn the_time_format_of_windows_is_read() {
    let query =
      "\r\nHKEY_CURRENT_USER\\Control Panel\\International\r\n    sTimeFormat    REG_SZ    ";
    let style = |format: &str| parse_time_format(&format!("{query}{format}\r\n\r\n"));
    let dots = |uses_12h| ClockStyle {
      uses_12h,
      separator: '.',
    };
    assert_eq!(style("HH:mm:ss"), Some(ClockStyle::H24));
    assert_eq!(style("H:mm:ss"), Some(ClockStyle::H24));
    assert_eq!(style("h:mm:ss tt"), Some(ClockStyle::H12));
    assert_eq!(style("tt h:mm:ss"), Some(ClockStyle::H12));
    assert_eq!(style("HH.mm.ss"), Some(dots(false)));
    assert_eq!(style("hh.mm.ss tt"), Some(dots(true)));
    assert_eq!(style("HH' h 'mm' min 'ss"), Some(ClockStyle::H24));
    assert_eq!(style(""), None);
    assert_eq!(parse_time_format("ERROR: no such key"), None);
  }
}
