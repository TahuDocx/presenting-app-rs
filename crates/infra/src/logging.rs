//! infra::logging -- Size-rotating `app.log` writer and the tracing subscriber that feeds it.
//! Layer: infra  Rank: 2  (imports infra::error, tracing, tracing-subscriber, tracing-appender)
//! Invariant: Each event is one `[ISO-8601 UTC] [LEVEL] message fields` line; app.log rotates to app.1.log..app.<max_files>.log before a write once it reaches max_bytes.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::{AppError, AppErrorCode, AppResult};
use tracing::Subscriber;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{self, FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{Layer, filter::LevelFilter};

use crate::error::from_io;

/// Startup message logged by `init_logging`; the E2E test greps for this exact text.
pub const STARTUP_MESSAGE: &str = "Application started";
/// Default size at which `app.log` rotates (5 MiB, matching the TypeScript app).
pub const DEFAULT_MAX_BYTES: u64 = 5 * 1024 * 1024;
/// Default number of rotated files kept (matching the TypeScript app).
pub const DEFAULT_MAX_FILES: u32 = 5;

/// File name of the active log inside `logs_dir`.
const ACTIVE_LOG_NAME: &str = "app.log";

/// Path of the active log file inside `logs_dir`.
pub fn log_file_path(logs_dir: &Path) -> PathBuf {
  logs_dir.join(ACTIVE_LOG_NAME)
}

/// Format Unix milliseconds as `YYYY-MM-DDTHH:MM:SS.mmmZ` using the proleptic Gregorian calendar.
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

/// Open `app.log` in append mode, creating it if needed.
fn open_active_log(logs_dir: &Path) -> io::Result<File> {
  OpenOptions::new()
    .create(true)
    .append(true)
    .open(log_file_path(logs_dir))
}

/// Delete `path`, treating a missing file as success.
fn remove_if_exists(path: &Path) -> io::Result<()> {
  match fs::remove_file(path) {
    Ok(()) => Ok(()),
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    Err(err) => Err(err),
  }
}

/// Size-rotating file writer used as the sink for the non-blocking tracing worker.
#[derive(Debug)]
pub struct RotatingFile {
  logs_dir: PathBuf,
  /// `None` only while a rotation has the active file closed (Windows cannot rename open files).
  file: Option<File>,
  max_bytes: u64,
  max_files: u32,
}

impl RotatingFile {
  /// Create `logs_dir` if needed and open `app.log` in append mode.
  ///
  /// # Errors
  /// Returns `IoError` when the directory or file cannot be created.
  ///
  /// # Side Effects
  /// Creates `logs_dir` and `app.log`.
  pub fn open(logs_dir: &Path, max_bytes: u64, max_files: u32) -> AppResult<Self> {
    fs::create_dir_all(logs_dir).map_err(|err| {
      from_io(
        &err,
        format!("Failed to create logs dir: {}", logs_dir.display()),
      )
    })?;
    let file = open_active_log(logs_dir).map_err(|err| {
      from_io(
        &err,
        format!("Failed to open log file in: {}", logs_dir.display()),
      )
    })?;
    Ok(Self {
      logs_dir: logs_dir.to_path_buf(),
      file: Some(file),
      max_bytes,
      max_files,
    })
  }

  /// Path of the active `app.log`.
  pub fn path(&self) -> PathBuf {
    log_file_path(&self.logs_dir)
  }

  /// Shift `app.N.log` to `app.N+1.log`, drop the oldest, and move the active file to `app.1.log`.
  /// With `max_files == 0` the active file is simply deleted.
  fn rotate(&mut self) -> io::Result<()> {
    self.file = None;
    let dir = &self.logs_dir;
    if self.max_files == 0 {
      remove_if_exists(&log_file_path(dir))?;
    } else {
      remove_if_exists(&dir.join(format!("app.{}.log", self.max_files)))?;
      for idx in (1..self.max_files).rev() {
        let source = dir.join(format!("app.{idx}.log"));
        if source.exists() {
          fs::rename(&source, dir.join(format!("app.{}.log", idx + 1)))?;
        }
      }
      if log_file_path(dir).exists() {
        fs::rename(log_file_path(dir), dir.join("app.1.log"))?;
      }
    }
    self.file = Some(open_active_log(dir)?);
    Ok(())
  }
}

impl Write for RotatingFile {
  /// Rotate if the active file has reached `max_bytes`, then append `buf`.
  ///
  /// # Side Effects
  /// May rename or delete rotated log files inside `logs_dir`.
  fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
    let size = match self.file.as_ref() {
      Some(file) => file.metadata()?.len(),
      None => 0,
    };
    if size >= self.max_bytes {
      self.rotate()?;
    }
    match self.file.as_mut() {
      Some(file) => file.write(buf),
      None => Err(io::Error::other("log file is not open")),
    }
  }

  /// Flush the active file.
  fn flush(&mut self) -> io::Result<()> {
    match self.file.as_mut() {
      Some(file) => file.flush(),
      None => Ok(()),
    }
  }
}

/// Event format: `[ISO-8601 UTC] [LEVEL] message fields`, one line per event.
struct IsoLineFormat;

impl<S, N> FormatEvent<S, N> for IsoLineFormat
where
  S: Subscriber + for<'a> LookupSpan<'a>,
  N: for<'a> FormatFields<'a> + 'static,
{
  fn format_event(
    &self,
    ctx: &FmtContext<'_, S, N>,
    mut writer: Writer<'_>,
    event: &tracing::Event<'_>,
  ) -> std::fmt::Result {
    let now_millis = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map_or(0, |elapsed| {
        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
      });
    write!(
      writer,
      "[{}] [{}] ",
      format_iso_timestamp(now_millis),
      event.metadata().level()
    )?;
    ctx.format_fields(writer.by_ref(), event)?;
    writeln!(writer)
  }
}

/// Build the subscriber that writes formatted events to `writer` at INFO and above.
pub fn build_subscriber(writer: NonBlocking) -> impl tracing::Subscriber + Send + Sync + 'static {
  tracing_subscriber::registry().with(
    fmt::layer()
      .with_writer(writer)
      .with_ansi(false)
      .event_format(IsoLineFormat)
      .with_filter(LevelFilter::INFO),
  )
}

/// Install the global subscriber that logs to `logs_dir/app.log` and log `STARTUP_MESSAGE`.
///
/// # Errors
/// Returns `IoError` when the log file cannot be opened, or `Internal` when a global subscriber is already set.
///
/// # Side Effects
/// Creates `logs_dir`, spawns the non-blocking writer thread, and installs a global tracing subscriber.
/// Keep the returned guard alive for the whole process; dropping it flushes and stops the writer.
pub fn init_logging(logs_dir: &Path) -> AppResult<WorkerGuard> {
  let rotating = RotatingFile::open(logs_dir, DEFAULT_MAX_BYTES, DEFAULT_MAX_FILES)?;
  let (writer, guard) = tracing_appender::non_blocking(rotating);
  tracing::subscriber::set_global_default(build_subscriber(writer)).map_err(|err| {
    AppError::new(
      AppErrorCode::Internal,
      "A global logging subscriber is already set.",
    )
    .with_detail(err.to_string())
  })?;
  tracing::info!("{}", STARTUP_MESSAGE);
  Ok(guard)
}
