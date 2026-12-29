//! ui::bind::transfer_dialog -- Transfer Library & Single Service Bundle dialog binding (M33.4).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: Archive export, inspection, and import run on a background thread; `ReplaceLibrary` asks via the danger dialog first.

use std::rc::Rc;

use presenting_core::lock::parse_iso_millis;
use presenting_core::ports::Backend;
use presenting_core::time::format_iso_timestamp;
use presenting_core::transfer::{
  ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
  TransferArchiveKind, TransferConflictPolicy, TransferConflictSummary, TransferCounts,
};
use slint::ComponentHandle;

use super::Studio;
use crate::state::control::{
  ControlState, DangerAction, DangerConfirmRequest, TransferModalMode, TransferWork,
};
use crate::{ControlWindow, TransferBridge};

const MONTHS: [&str; 12] = [
  "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn format_size(bytes: u64) -> String {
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

fn format_local_date(iso: &str, utc_offset_minutes: i32) -> String {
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

fn format_counts(counts: &TransferCounts) -> String {
  let mut parts: Vec<String> = Vec::new();
  let mut push = |n: u32, singular: &str, plural: &str| {
    if n > 0 {
      parts.push(format!("{n} {}", if n == 1 { singular } else { plural }));
    }
  };
  push(counts.songs, "song", "songs");
  push(counts.presentations, "presentation", "presentations");
  push(counts.playlists, "service plan", "service plans");
  push(counts.templates, "template", "templates");
  push(counts.stage_layouts, "stage layout", "stage layouts");
  push(counts.media_files, "media file", "media files");
  push(counts.custom_bibles, "custom Bible", "custom Bibles");
  if parts.is_empty() {
    "Settings and metadata only".to_string()
  } else {
    parts.join(" \u{b7} ")
  }
}

fn format_conflicts(conflicts: &TransferConflictSummary) -> String {
  if conflicts.total == 0 {
    return "No conflicts with your current library.".to_string();
  }
  let mut parts: Vec<String> = Vec::new();
  let mut push = |n: u32, singular: &str, plural: &str| {
    if n > 0 {
      parts.push(format!("{n} {}", if n == 1 { singular } else { plural }));
    }
  };
  push(conflicts.songs, "song", "songs");
  push(conflicts.presentations, "presentation", "presentations");
  push(conflicts.playlists, "service plan", "service plans");
  push(conflicts.templates, "template", "templates");
  push(conflicts.stage_layouts, "stage layout", "stage layouts");
  push(conflicts.media_files, "media file", "media files");
  push(conflicts.custom_bibles, "custom Bible", "custom Bibles");
  format!(
    "{} existing item(s) match this archive: {}",
    conflicts.total,
    parts.join(", ")
  )
}

fn policy_from_index(index: i32) -> TransferConflictPolicy {
  match index {
    1 => TransferConflictPolicy::OverwriteConflicts,
    2 => TransferConflictPolicy::ReplaceLibrary,
    _ => TransferConflictPolicy::MergeKeepNewer,
  }
}

fn policy_to_index(policy: TransferConflictPolicy) -> i32 {
  match policy {
    TransferConflictPolicy::MergeKeepNewer => 0,
    TransferConflictPolicy::OverwriteConflicts => 1,
    TransferConflictPolicy::ReplaceLibrary => 2,
  }
}

impl Studio {
  /// Open the Transfer Library dialog in `mode`.
  pub(super) fn open_transfer_dialog(&self, mode: TransferModalMode) {
    self.dispatch(move |state, be| state.open_transfer_modal(be, mode));
  }

  /// Pick a save path and export the active Service Plan as a portable `.zip` bundle on a worker thread.
  pub(super) fn export_active_service_bundle(&self) {
    let studio = self.me.upgrade();
    let Some(studio) = studio else {
      return;
    };
    self.dispatch(move |state, be| {
      let Some(playlist) = state.active_playlist.clone() else {
        return;
      };
      let default_name = format!("{}-service-bundle.zip", playlist.id);
      let Ok(Some(destination_path)) = be.pick_transfer_export_path(&default_name) else {
        return;
      };
      if !state.begin_transfer_work(be, TransferWork::ExportBundle) {
        return;
      }
      let options = ExportServiceBundleOptions {
        playlist_id: playlist.id,
        destination_path,
      };
      studio.background(
        move |be| be.export_service_bundle(&options),
        |state, be, result| {
          state.finish_export_transfer(be, result);
        },
      );
    });
  }

  /// Pick a `.zip` transfer or service bundle archive and inspect it on a worker thread for dry-run preview.
  pub(super) fn browse_and_inspect_transfer(&self) {
    let Some(studio) = self.me.upgrade() else {
      return;
    };
    self.dispatch(move |state, be| {
      if state.library_lock.read_only {
        state.open_transfer_modal(be, TransferModalMode::ImportArchive);
        return;
      }
      let Ok(Some(zip_path)) = be.pick_transfer_import_file() else {
        return;
      };
      state.open_transfer_modal(be, TransferModalMode::ImportArchive);
      if !state.begin_transfer_work(be, TransferWork::Inspect) {
        return;
      }
      studio.background(
        move |be| be.inspect_transfer_archive(&zip_path),
        |state, be, result| {
          state.finish_inspect_transfer(be, result);
        },
      );
    });
  }

  /// Run a Full Library Transfer export on a worker thread.
  fn export_library_transfer(
    &self,
    state: &mut ControlState,
    be: &dyn Backend,
    options: ExportLibraryTransferOptions,
  ) {
    if !state.begin_transfer_work(be, TransferWork::ExportLibrary) {
      return;
    }
    self.background(
      move |be| be.export_library_transfer(&options),
      |state, be, result| {
        state.finish_export_transfer(be, result);
      },
    );
  }

  /// Import a transfer or service bundle archive on a worker thread.
  pub(super) fn import_transfer(
    &self,
    state: &mut ControlState,
    be: &dyn Backend,
    options: ImportTransferOptions,
  ) {
    if !state.begin_transfer_work(be, TransferWork::Import) {
      return;
    }
    self.background(
      move |be| be.import_transfer_archive(&options),
      |state, be, result| {
        state.finish_import_transfer(be, result);
      },
    );
  }
}

fn ask_replace_library(state: &mut ControlState, options: ImportTransferOptions, name: &str) {
  let request = DangerConfirmRequest {
    title: "Replace Active Library".to_string(),
    description: format!(
      "Replace your entire active library with \"{name}\"?"
    ),
    detail: Some(
      "Existing songs, presentations, playlists, templates, layouts, and media files not in this archive \
       will be removed. Computer monitor and window settings stay untouched."
        .to_string(),
    ),
    confirm_label: "Replace Library".to_string(),
    cancel_label: None,
    always_prompt: true,
    action: DangerAction::ImportTransfer { options },
  };
  let _ = state.request_danger_confirm(request);
}

/// Connect the Transfer dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<TransferBridge>();

  let st = Rc::clone(studio);
  bridge.on_tab_selected(move |tab| {
    let mode = if tab == 1 {
      TransferModalMode::ImportArchive
    } else {
      TransferModalMode::ExportLibrary
    };
    st.open_transfer_dialog(mode);
  });

  let weak = window.as_weak();
  let st = Rc::clone(studio);
  bridge.on_export_clicked(move || {
    let include_custom_bibles = weak
      .upgrade()
      .is_some_and(|w| w.global::<TransferBridge>().get_include_custom_bibles());
    let studio = Rc::clone(&st);
    st.dispatch(move |state, be| {
      if let Ok(Some(destination_path)) =
        be.pick_transfer_export_path("presenting-app-library-transfer.zip")
      {
        studio.export_library_transfer(
          state,
          be,
          ExportLibraryTransferOptions {
            destination_path,
            include_custom_bibles,
          },
        );
      }
    });
  });

  let st = Rc::clone(studio);
  bridge.on_browse_import_clicked(move || st.browse_and_inspect_transfer());

  let st = Rc::clone(studio);
  bridge.on_policy_selected(move |index| {
    st.dispatch(move |state, _| state.set_transfer_policy(policy_from_index(index)));
  });

  let st = Rc::clone(studio);
  bridge.on_import_clicked(move || {
    let studio = Rc::clone(&st);
    st.dispatch(move |state, be| {
      if state.library_lock.read_only {
        return;
      }
      let Some(preview) = state.transfer_preview.clone() else {
        return;
      };
      let options = ImportTransferOptions {
        zip_path: preview.source_path,
        conflict_policy: state.transfer_policy,
      };
      if options.conflict_policy == TransferConflictPolicy::ReplaceLibrary {
        ask_replace_library(state, options, &preview.file_name);
      } else {
        studio.import_transfer(state, be, options);
      }
    });
  });

  let st = Rc::clone(studio);
  bridge.on_closed(move || st.dispatch(|state, _| state.close_transfer_modal()));
}

/// Copy transfer dialog state to the Slint bridge.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<TransferBridge>();
  bridge.set_open(state.transfer_modal_mode.is_some());
  let Some(mode) = state.transfer_modal_mode else {
    return;
  };
  bridge.set_tab(i32::from(mode == TransferModalMode::ImportArchive));
  bridge.set_busy(state.transfer_busy.is_some());
  let busy_label = match state.transfer_busy {
    Some(TransferWork::ExportLibrary | TransferWork::ExportBundle) => "Exporting…",
    Some(TransferWork::Inspect) => "Inspecting…",
    Some(TransferWork::Import) => "Importing…",
    None => "Working…",
  };
  bridge.set_busy_label(busy_label.into());
  bridge.set_read_only(state.library_lock.read_only);
  bridge.set_policy_index(policy_to_index(state.transfer_policy));

  if let Some(preview) = &state.transfer_preview {
    bridge.set_has_preview(true);
    bridge.set_archive_name(preview.file_name.as_str().into());
    let kind_label = match preview.manifest.kind {
      TransferArchiveKind::FullLibrary => "Full Library",
      TransferArchiveKind::ServiceBundle => "Service Bundle",
    };
    bridge.set_archive_kind(kind_label.into());
    let mut meta_parts = vec![
      format_size(preview.size_bytes),
      format!(
        "Exported {}",
        format_local_date(&preview.manifest.exported_at, state.utc_offset_minutes)
      ),
      preview.manifest.source_platform.clone(),
    ];
    if let Some(name) = preview.manifest.playlist_name.as_deref() {
      meta_parts.insert(0, format!("Plan: {name}"));
    }
    bridge.set_archive_meta(meta_parts.join(" \u{b7} ").into());
    bridge.set_archive_counts(format_counts(&preview.manifest.counts).into());
    bridge.set_conflict_text(format_conflicts(&preview.conflicts).into());
    bridge.set_has_conflicts(preview.conflicts.total > 0);
    bridge.set_can_replace_library(preview.can_replace_library);
  } else {
    bridge.set_has_preview(false);
    bridge.set_archive_name("".into());
    bridge.set_archive_kind("".into());
    bridge.set_archive_meta("".into());
    bridge.set_archive_counts("".into());
    bridge.set_conflict_text("".into());
    bridge.set_has_conflicts(false);
    bridge.set_can_replace_library(false);
  }
}
