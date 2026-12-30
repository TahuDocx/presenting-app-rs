//! infra::paths -- Two-phase data path resolution: machine files under appData, portable content under the library folder.
//! Layer: infra  Rank: 1  (imports infra::error, presenting_core, directories, std::path)
//! Invariant: settings.machine.json, logs, backups, and recovery stay in app_data_dir; library content follows library_dir.

use std::path::{Component, Path, PathBuf};

use presenting_core::js_text::js_trim;
use presenting_core::{AppError, AppErrorCode};

use crate::error::{AppResult, from_io};

/// Every absolute path the app needs, resolved once from the appData dir and the library folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPaths {
  /// OS application data root (machine-local files).
  pub app_data_dir: PathBuf,
  /// Portable library root (defaults to `app_data_dir`).
  pub library_dir: PathBuf,
  /// `<app_data>/settings.machine.json`.
  pub settings_machine: PathBuf,
  /// `<library>/settings.library.json`.
  pub settings_library: PathBuf,
  /// `<app_data>/logs`.
  pub logs_dir: PathBuf,
  /// `<app_data>/backups`.
  pub backups_dir: PathBuf,
  /// `<library>/songs`.
  pub songs_dir: PathBuf,
  /// `<library>/presentations`.
  pub presentations_dir: PathBuf,
  /// `<library>/bibles`.
  pub bibles_dir: PathBuf,
  /// `<library>/templates`.
  pub templates_dir: PathBuf,
  /// `<library>/playlists`.
  pub playlists_dir: PathBuf,
  /// `<library>/media`.
  pub media_dir: PathBuf,
  /// `<library>/media.json`.
  pub media_file: PathBuf,
  /// `<library>/stagelayouts`.
  pub stage_layouts_dir: PathBuf,
  /// `<library>/confidencelayouts`.
  pub confidence_layouts_dir: PathBuf,
  /// `<library>/library.sqlite`.
  pub library_db: PathBuf,
  /// `<library>/library.lock`.
  pub library_lock: PathBuf,
  /// `<library>/sectiontypes.json`.
  pub section_types_file: PathBuf,
  /// `<library>/shortcuts.json`.
  pub shortcuts_file: PathBuf,
  /// `<library>/messages.json`.
  pub messages_file: PathBuf,
  /// `<app_data>/session.recovery.json`.
  pub recovery_file: PathBuf,
}

/// Validate and normalize the application data root given as text.
///
/// # Errors
/// Returns `InvalidInput` when `base_dir` is empty or whitespace-only.
pub fn get_app_data_dir(base_dir: &str) -> AppResult<PathBuf> {
  if js_trim(base_dir).is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "App data directory cannot be empty.",
    ));
  }
  Ok(lexical_normalize(Path::new(base_dir)))
}

/// Resolve the appData root: the `PRESENTING_APP_USER_DATA` override value when non-blank, else the OS config dir + `presenting-app`.
///
/// The env var is read by the caller and passed in, so this function never touches process state.
///
/// # Errors
/// Returns `InvalidInput` when a non-blank override is invalid, or `IoError` when no OS config dir exists.
pub fn app_data_root(env_override: Option<&str>) -> AppResult<PathBuf> {
  match env_override.map(js_trim).filter(|value| !value.is_empty()) {
    Some(value) => get_app_data_dir(value),
    None => {
      let dirs = directories::BaseDirs::new().ok_or_else(|| {
        AppError::new(
          AppErrorCode::IoError,
          "No OS configuration directory is available.",
        )
      })?;
      Ok(dirs.config_dir().join(APP_DIR_NAME))
    }
  }
}

/// Build every machine and library path from `app_data_dir` and an optional library folder.
///
/// # Errors
/// Returns `InvalidInput` when `app_data_dir` is empty, or `IoError` when a non-blank library folder cannot be made absolute.
pub fn resolve_data_paths(
  app_data_dir: &Path,
  library_folder: Option<&str>,
) -> AppResult<DataPaths> {
  let app_data = get_app_data_dir(&app_data_dir.to_string_lossy())?;
  let library_dir = match library_folder
    .map(js_trim)
    .filter(|value| !value.is_empty())
  {
    Some(folder) => {
      let absolute = std::path::absolute(folder)
        .map_err(|err| from_io(&err, format!("Failed to resolve library folder: {folder}")))?;
      lexical_normalize(&absolute)
    }
    None => app_data.clone(),
  };
  let lib = &library_dir;
  let app = &app_data;

  Ok(DataPaths {
    settings_machine: app.join("settings.machine.json"),
    settings_library: lib.join("settings.library.json"),
    logs_dir: app.join("logs"),
    backups_dir: app.join("backups"),
    songs_dir: lib.join("songs"),
    presentations_dir: lib.join("presentations"),
    bibles_dir: lib.join("bibles"),
    templates_dir: lib.join("templates"),
    playlists_dir: lib.join("playlists"),
    media_dir: lib.join("media"),
    media_file: lib.join("media.json"),
    stage_layouts_dir: lib.join("stagelayouts"),
    confidence_layouts_dir: lib.join("confidencelayouts"),
    library_db: lib.join("library.sqlite"),
    library_lock: lib.join("library.lock"),
    section_types_file: lib.join("sectiontypes.json"),
    shortcuts_file: lib.join("shortcuts.json"),
    messages_file: lib.join("messages.json"),
    recovery_file: app.join("session.recovery.json"),
    library_dir,
    app_data_dir: app_data,
  })
}

/// Directory name under the OS config dir, matching the TypeScript app's userData folder.
const APP_DIR_NAME: &str = "presenting-app";

/// Collapse `.` and `..` lexically (no filesystem access), like Node's `path.normalize`.
///
/// `..` never climbs above a root or prefix; leading `..` on a relative path is kept.
fn lexical_normalize(path: &Path) -> PathBuf {
  let mut out = PathBuf::new();
  for component in path.components() {
    match component {
      Component::CurDir => {}
      Component::ParentDir => match out.components().next_back() {
        Some(Component::Normal(_)) => {
          out.pop();
        }
        Some(Component::RootDir | Component::Prefix(_)) => {}
        _ => out.push(".."),
      },
      other => out.push(other.as_os_str()),
    }
  }
  if out.as_os_str().is_empty() {
    PathBuf::from(".")
  } else {
    out
  }
}
