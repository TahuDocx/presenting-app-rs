//! presenting_core::time -- Pure epoch-ms -> ISO-8601 UTC text (JS toISOString).

/// Format Unix milliseconds as `YYYY-MM-DDTHH:MM:SS.mmmZ` using the proleptic Gregorian calendar.
#[must_use]
pub fn format_iso_timestamp(unix_millis: i64) -> String {
  let secs = unix_millis.div_euclid(1000);
  let millis = unix_millis.rem_euclid(1000);
  let days = secs.div_euclid(86_400);
  let second_of_day = secs.rem_euclid(86_400);

  // Howard Hinnant's civil-from-days algorithm, shifted to a 0000-03-01 epoch.
  let shifted = days + 719_468;
  let era = shifted.div_euclid(146_097);
  let day_of_era = shifted - era * 146_097;
  let year_of_era =
    (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
  let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
  let month_index = (5 * day_of_year + 2) / 153;
  let day = day_of_year - (153 * month_index + 2) / 5 + 1;
  let month = if month_index < 10 {
    month_index + 3
  } else {
    month_index - 9
  };
  let year = year_of_era + era * 400 + i64::from(month <= 2);

  let hour = second_of_day / 3600;
  let minute = (second_of_day % 3600) / 60;
  let second = second_of_day % 60;
  format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::format_iso_timestamp;

  #[test]
  fn core_time_iso() {
    assert_eq!(format_iso_timestamp(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(
      format_iso_timestamp(1_700_000_000_123),
      "2023-11-14T22:13:20.123Z"
    );
    assert_eq!(format_iso_timestamp(-1), "1969-12-31T23:59:59.999Z");
    assert_eq!(
      format_iso_timestamp(951_782_400_000),
      "2000-02-29T00:00:00.000Z"
    );
    assert_eq!(
      format_iso_timestamp(1_766_232_000_999),
      "2025-12-20T12:00:00.999Z"
    );
  }
}
