//! app::single_instance -- process-wide lock, port handoff, and focus messages.
//! Layer: app  Rank: 4 (depends on core + std only)
//! Invariant: at most one primary instance holds `instance.lock` per app data dir; a secondary
//!   launch connects to the primary's `instance.port` and sends one `focus` line, then exits.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use presenting_core::{AppError, AppErrorCode, AppResult};

/// How long a secondary instance waits to reach the primary before giving up.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);

/// How long the listener waits for a focus line before dropping the connection.
const READ_TIMEOUT: Duration = Duration::from_secs(2);

/// File name of the advisory lock held by the primary instance for its whole lifetime.
pub const LOCK_FILE_NAME: &str = "instance.lock";

/// File name holding the decimal TCP port the primary instance listens on.
pub const PORT_FILE_NAME: &str = "instance.port";

/// The single line a secondary instance sends to ask the primary to bring its window forward.
pub const FOCUS_MESSAGE: &str = "focus";

/// The primary instance: owns the lock, the listener thread, and the focus counter.
///
/// Dropping it releases the lock file; the listener thread ends when the process exits.
pub struct PrimaryInstance {
  _lock: File,
  port: u16,
  focus_requests: Arc<AtomicU64>,
}

/// Outcome of trying to become the primary instance.
pub enum InstanceRole {
  /// This process holds the lock and serves focus requests.
  Primary(PrimaryInstance),
  /// Another process holds the lock; the caller should send a focus request and exit.
  Secondary,
}

impl PrimaryInstance {
  /// The loopback TCP port this instance accepts focus requests on.
  #[must_use]
  pub fn port(&self) -> u16 {
    self.port
  }

  /// Number of `focus` messages received so far.
  #[must_use]
  pub fn focus_requests(&self) -> u64 {
    self.focus_requests.load(Ordering::SeqCst)
  }
}

/// Try to take the instance lock in `app_data_dir`; on success bind a loopback listener and
/// publish its port in `instance.port`.
///
/// `on_focus` runs on the listener thread with the new focus-request count, once per focus
/// message. It must not block for long; the app uses it to post work to the Slint event loop.
///
/// # Errors
/// Returns `IoError` when the lock file, listener, or port file cannot be created or bound.
///
/// # Side Effects
/// Creates `instance.lock` and `instance.port`, binds `127.0.0.1:0`, and spawns a listener thread.
pub fn acquire(
  app_data_dir: &Path,
  on_focus: impl Fn(u64) + Send + 'static,
) -> AppResult<InstanceRole> {
  fs::create_dir_all(app_data_dir)
    .map_err(|err| io_error("Failed to create the app data folder", &err))?;
  let lock = OpenOptions::new()
    .create(true)
    .read(true)
    .write(true)
    .truncate(false)
    .open(lock_path(app_data_dir))
    .map_err(|err| io_error("Failed to open the instance lock file", &err))?;
  match lock.try_lock() {
    Ok(()) => {}
    Err(TryLockError::WouldBlock) => return Ok(InstanceRole::Secondary),
    Err(TryLockError::Error(err)) => {
      return Err(io_error("Failed to lock the instance lock file", &err));
    }
  }

  let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
    .map_err(|err| io_error("Failed to bind the focus listener", &err))?;
  let port = listener
    .local_addr()
    .map_err(|err| io_error("Failed to read the focus listener address", &err))?
    .port();
  write_port_file(app_data_dir, port)?;

  let focus_requests = Arc::new(AtomicU64::new(0));
  let counter = Arc::clone(&focus_requests);
  thread::Builder::new()
    .name("instance-focus-listener".to_string())
    .spawn(move || serve_focus(&listener, &counter, on_focus))
    .map_err(|err| io_error("Failed to start the focus listener thread", &err))?;

  Ok(InstanceRole::Primary(PrimaryInstance {
    _lock: lock,
    port,
    focus_requests,
  }))
}

/// Accepts loopback connections forever, counting each `focus` line and calling `on_focus`.
fn serve_focus(listener: &TcpListener, counter: &AtomicU64, on_focus: impl Fn(u64)) {
  for stream in listener.incoming() {
    let Ok(stream) = stream else {
      continue;
    };
    if !is_focus_line(stream) {
      continue;
    }
    let count = counter.fetch_add(1, Ordering::SeqCst) + 1;
    on_focus(count);
  }
}

/// Reads one line from a connection and reports whether it is the focus message.
///
/// A read timeout keeps a silent client from blocking the listener.
fn is_focus_line(stream: TcpStream) -> bool {
  let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
  let mut line = String::new();
  match BufReader::new(stream).read_line(&mut line) {
    Ok(_) => line.trim() == FOCUS_MESSAGE,
    Err(_) => false,
  }
}

/// Builds an `IoError` with a message and the OS detail text.
fn io_error(message: &str, err: &std::io::Error) -> AppError {
  AppError::new(AppErrorCode::IoError, message).with_detail(err.to_string())
}

/// Connect to the primary instance's port and send one `focus` line.
///
/// # Errors
/// Returns `IoError` when `instance.port` is missing or the primary cannot be reached.
///
/// # Side Effects
/// Opens one loopback TCP connection and writes one line to it.
pub fn send_focus(app_data_dir: &Path) -> AppResult<()> {
  let port = read_port_file(app_data_dir)?;
  let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
  let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)
    .map_err(|err| io_error("The primary instance is not reachable", &err))?;
  stream
    .write_all(format!("{FOCUS_MESSAGE}\n").as_bytes())
    .map_err(|err| io_error("Failed to send the focus request", &err))?;
  stream
    .flush()
    .map_err(|err| io_error("Failed to send the focus request", &err))
}

/// Write `port` as decimal text into `<app_data_dir>/instance.port`.
///
/// # Errors
/// Returns `IoError` when the file cannot be written.
///
/// # Side Effects
/// Creates or overwrites `instance.port`.
pub fn write_port_file(app_data_dir: &Path, port: u16) -> AppResult<()> {
  fs::write(app_data_dir.join(PORT_FILE_NAME), port.to_string())
    .map_err(|err| io_error("Failed to write the instance port file", &err))
}

/// Read the port written by `write_port_file`.
///
/// # Errors
/// Returns `NotFound` when the file is missing, or `CorruptData` when it is not a port number.
pub fn read_port_file(app_data_dir: &Path) -> AppResult<u16> {
  let text = fs::read_to_string(app_data_dir.join(PORT_FILE_NAME)).map_err(|err| {
    if err.kind() == std::io::ErrorKind::NotFound {
      AppError::new(
        AppErrorCode::NotFound,
        "No primary instance port file exists.",
      )
    } else {
      io_error("Failed to read the instance port file", &err)
    }
  })?;
  text.trim().parse::<u16>().map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      "The instance port file is not a port number.",
    )
    .with_detail(err.to_string())
  })
}

/// Path of the lock file for `app_data_dir`.
#[must_use]
pub fn lock_path(app_data_dir: &Path) -> PathBuf {
  app_data_dir.join(LOCK_FILE_NAME)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use std::time::{Duration, Instant};

  fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
      if condition() {
        return true;
      }
      thread::sleep(Duration::from_millis(10));
    }
    condition()
  }

  #[test]
  fn lock_is_acquired_once_and_second_acquire_is_secondary() {
    let dir = tempfile::tempdir().unwrap();
    let first = acquire(dir.path(), |_| {}).unwrap();
    assert!(matches!(first, InstanceRole::Primary(_)));
    let second = acquire(dir.path(), |_| {}).unwrap();
    assert!(matches!(second, InstanceRole::Secondary));
    assert!(lock_path(dir.path()).exists());
  }

  #[test]
  fn port_file_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    write_port_file(dir.path(), 4242).unwrap();
    assert_eq!(read_port_file(dir.path()).unwrap(), 4242);
  }

  #[test]
  fn missing_port_file_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let err = read_port_file(dir.path()).unwrap_err();
    assert_eq!(err.code, AppErrorCode::NotFound);
  }

  #[test]
  fn focus_message_increments_counter_and_calls_callback() {
    let dir = tempfile::tempdir().unwrap();
    let seen = Arc::new(AtomicU64::new(0));
    let seen_in_callback = Arc::clone(&seen);
    let InstanceRole::Primary(primary) = acquire(dir.path(), move |count| {
      seen_in_callback.store(count, Ordering::SeqCst);
    })
    .unwrap() else {
      panic!("first acquire must be primary");
    };
    send_focus(dir.path()).unwrap();
    assert!(wait_until(|| primary.focus_requests() == 1));
    assert!(wait_until(|| seen.load(Ordering::SeqCst) == 1));
  }

  #[test]
  fn send_focus_without_primary_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(send_focus(dir.path()).is_err());
  }

  #[test]
  fn bound_port_is_loopback_and_matches_port_file() {
    let dir = tempfile::tempdir().unwrap();
    let InstanceRole::Primary(primary) = acquire(dir.path(), |_| {}).unwrap() else {
      panic!("first acquire must be primary");
    };
    let port_on_disk = read_port_file(dir.path()).unwrap();
    assert_eq!(port_on_disk, primary.port());
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port_on_disk));
    assert!(TcpStream::connect(addr).is_ok());
  }
}
