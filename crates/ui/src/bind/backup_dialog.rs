//! ui::bind::backup_dialog -- Backup and Restore dialog (React `BackupRestoreModal.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: archives are read and written on another thread; a restore always asks first.

use std::rc::Rc;

use presenting_core::library_types::{BackupArchiveInfo, CreateBackupOptions};
use presenting_core::lock::parse_iso_millis;
use presenting_core::ports::Backend;
use presenting_core::time::format_iso_timestamp;
use slint::ComponentHandle;

use super::{Studio, sync_rows};
use crate::state::control::{BackupModalMode, ControlState, DangerAction, DangerConfirmRequest};
use crate::{BackupBridge, BackupRow, ControlWindow};

const MONTHS: [&str; 12] = [
  "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// React `formatFileSize`.
fn file_size(bytes: u64) -> String {
  // JS `toFixed(1)` rounds a half up.
  let tenth = |value: f64| (value * 10.0 + 0.5).floor() / 10.0;
  let kilobytes = bytes as f64 / 1024.0;
  if bytes < 1024 {
    format!("{bytes} B")
  } else if bytes < 1024 * 1024 {
    format!("{:.1} KB", tenth(kilobytes))
  } else {
    format!("{:.1} MB", tenth(kilobytes / 1024.0))
  }
}

/// `28 Dec 2026, 10:15` in local time; a text that is no date stays as it is. React asks the system for its
/// own form, which this app cannot.
fn local_date(iso: &str, utc_offset_minutes: i32) -> String {
  let local = parse_iso_millis(iso)
    .map(|millis| format_iso_timestamp(millis + i64::from(utc_offset_minutes) * 60_000));
  let parts = local.as_deref().and_then(|text| {
    let month: usize = text.get(5..7)?.parse().ok()?;
    let month = MONTHS.get(month.checked_sub(1)?)?;
    let day = text.get(8..10)?.trim_start_matches('0');
    Some(format!(
      "{day} {month} {}, {}",
      text.get(..4)?,
      text.get(11..16)?
    ))
  });
  parts.unwrap_or_else(|| iso.to_string())
}

fn row(archive: &BackupArchiveInfo, utc_offset_minutes: i32) -> BackupRow {
  let detail = format!(
    "{} \u{b7} {} \u{b7} {} files",
    local_date(&archive.created_at, utc_offset_minutes),
    file_size(archive.size_bytes),
    archive.entry_count
  );
  BackupRow {
    name: archive.file_name.as_str().into(),
    detail: detail.into(),
    has_media: archive.include_media,
  }
}

impl Studio {
  /// Open the dialog on one of its tabs and read the list of archives meanwhile.
  pub(super) fn open_backup_dialog(&self, mode: BackupModalMode) {
    self.dispatch(move |state, be| state.begin_backup_modal(be, mode));
    self.background(
      |be| be.list_backups(),
      |state, be, result| state.finish_load_backups(be, result),
    );
  }

  fn create_backup(
    &self,
    state: &mut ControlState,
    be: &dyn Backend,
    options: CreateBackupOptions,
  ) {
    if !state.begin_create_backup(be) {
      return;
    }
    self.background(
      move |be| {
        let made = be.create_backup(Some(&options));
        made.map(|info| (info, be.list_backups()))
      },
      |state, be, made| {
        state.finish_create_backup(be, made);
      },
    );
  }

  /// Restore `zip_path`; the user has agreed.
  pub(super) fn restore_backup(
    &self,
    state: &mut ControlState,
    be: &dyn Backend,
    zip_path: String,
  ) {
    if !state.begin_restore_backup(be) {
      return;
    }
    self.background(
      move |be| be.restore_backup(&zip_path),
      |state, be, result| {
        state.finish_restore_backup(be, result);
      },
    );
  }
}

/// Ask before `zip_path` overwrites the library.
fn ask_restore(state: &mut ControlState, zip_path: String, name: &str) {
  let request = DangerConfirmRequest {
    title: "Restore Library Backup".to_string(),
    description: format!(
      "Do you really want to restore \"{name}\" into your active library?"
    ),
    detail: Some(
      "Songs, presentations, playlists, templates, stage layouts, and library settings from this archive \
       will overwrite matching files. Computer monitor/window settings stay untouched."
        .to_string(),
    ),
    confirm_label: "Restore Backup".to_string(),
    cancel_label: None,
    always_prompt: true,
    action: DangerAction::RestoreBackup { zip_path },
  };
  // `always_prompt`: the action never comes back at once.
  let _ = state.request_danger_confirm(request);
}

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<BackupBridge>();
  let st = Rc::clone(studio);
  bridge.on_tab_selected(move |tab| {
    st.open_backup_dialog(if tab == 1 {
      BackupModalMode::Restore
    } else {
      BackupModalMode::Backup
    });
  });
  let weak = window.as_weak();
  let with_media = move || {
    let window = weak.upgrade();
    window.is_some_and(|window| window.global::<BackupBridge>().get_include_media())
  };
  let (st, has_media) = (Rc::clone(studio), with_media.clone());
  bridge.on_create_clicked(move || {
    let options = CreateBackupOptions {
      include_media: Some(has_media()),
      destination_path: None,
    };
    let studio = Rc::clone(&st);
    st.dispatch(move |state, be| studio.create_backup(state, be, options));
  });
  let st = Rc::clone(studio);
  bridge.on_save_as_clicked(move || {
    let include_media = Some(with_media());
    let studio = Rc::clone(&st);
    st.dispatch(move |state, be| {
      // React ignores an error of the file dialog too.
      if let Ok(Some(path)) = be.pick_backup_save_path() {
        let options = CreateBackupOptions {
          include_media,
          destination_path: Some(path),
        };
        studio.create_backup(state, be, options);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_browse_clicked(move || {
    st.dispatch(|state, be| {
      if let Ok(Some(path)) = be.pick_backup_restore_file() {
        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
        ask_restore(state, path, &name);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_restore_clicked(move |index| {
    st.dispatch(move |state, _| {
      let index = usize::try_from(index).ok();
      let archive = index.and_then(|index| state.backups.get(index));
      if let Some(archive) = archive.cloned() {
        ask_restore(state, archive.file_path, &archive.file_name);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_closed(move || st.dispatch(|state, _| state.close_backup_modal()));
}

/// Copy the state to the dialog.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<BackupBridge>();
  bridge.set_open(state.backup_modal_mode.is_some());
  let Some(mode) = state.backup_modal_mode else {
    return;
  };
  bridge.set_tab(i32::from(mode == BackupModalMode::Restore));
  bridge.set_busy(state.backup_busy.is_some());
  bridge.set_read_only(state.library_lock.read_only);
  bridge.set_keep_count(i32::try_from(state.settings.library.backup_keep_n).unwrap_or(i32::MAX));
  let latest = state.backups.first().map(|newest| {
    let size = file_size(newest.size_bytes);
    format!("Latest backup: {} ({size})", newest.file_name)
  });
  bridge.set_latest(latest.unwrap_or_default().into());
  let offset = state.utc_offset_minutes;
  let rows = state.backups.iter().map(|archive| row(archive, offset));
  if let Some(model) = sync_rows(&bridge.get_rows(), rows.collect()) {
    bridge.set_rows(model);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sizes_and_dates_read_as_in_react() {
    let sizes = [0, 1023, 1024, 1280, 1_048_575, 1_048_576, 5_452_595].map(file_size);
    assert_eq!(
      sizes,
      [
        "0 B",
        "1023 B",
        "1.0 KB",
        "1.3 KB",
        "1024.0 KB",
        "1.0 MB",
        "5.2 MB"
      ]
    );
    assert_eq!(
      local_date("2026-12-31T18:05:00.000Z", 420),
      "1 Jan 2027, 01:05"
    );
    assert_eq!(
      local_date("2026-03-01T02:00:00.000Z", -300),
      "28 Feb 2026, 21:00"
    );
    assert_eq!(local_date("yesterday", 420), "yesterday");
  }
}
