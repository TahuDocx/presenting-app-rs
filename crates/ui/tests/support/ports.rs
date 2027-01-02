//! support::ports -- `FakeBackend` impl of every `core::ports` trait (generated, card 175).
//! Layer: ui tests  Rank: -
//! Invariant: each method records `(camelName, args JSON array)` and answers from the script.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod app_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::displays::DisplayInfo;
  use presenting_core::error::AppResult;
  use presenting_core::ports::app::AppPort;
  use presenting_core::settings::MachineSettings;
  use presenting_core::workspace::{AppInfo, WindowKind, WindowsOpenPatch};

  impl AppPort for FakeBackend {
    fn get_app_info(&self) -> AppResult<AppInfo> {
      self.answer("getAppInfo", json!([]))
    }
    fn log_error(&self, message: &str, detail: Option<&str>) -> AppResult<()> {
      self.answer("logError", json!([message, detail]))
    }
    fn force_test_error(&self) -> AppResult<()> {
      self.answer("forceTestError", json!([]))
    }
    fn minimize_window(&self) -> AppResult<()> {
      self.answer("minimizeWindow", json!([]))
    }
    fn maximize_window(&self) -> AppResult<()> {
      self.answer("maximizeWindow", json!([]))
    }
    fn close_window(&self) -> AppResult<()> {
      self.answer("closeWindow", json!([]))
    }
    fn confirm_window_close(&self) -> AppResult<()> {
      self.answer("confirmWindowClose", json!([]))
    }
    fn toggle_window(&self, kind: WindowKind) -> AppResult<WindowsOpenPatch> {
      self.answer("toggleWindow", json!([kind]))
    }
    fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
      self.answer("listDisplays", json!([]))
    }
    fn set_output_display(&self, display_id: Option<&str>) -> AppResult<MachineSettings> {
      self.answer("setOutputDisplay", json!([display_id]))
    }
    fn set_stage_display(&self, display_id: Option<&str>) -> AppResult<MachineSettings> {
      self.answer("setStageDisplay", json!([display_id]))
    }
    fn set_confidence_display(&self, display_id: Option<&str>) -> AppResult<MachineSettings> {
      self.answer("setConfidenceDisplay", json!([display_id]))
    }
  }
}

mod settings_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::group_colors::SectionTypeDef;
  use presenting_core::ports::settings::SettingsPort;
  use presenting_core::settings::{LibrarySettings, MachineSettings};
  use presenting_core::shortcuts::{ShortcutArrowPreset, ShortcutsConfig};
  use presenting_core::workspace::Settings;

  impl SettingsPort for FakeBackend {
    fn get_settings(&self) -> AppResult<Settings> {
      self.answer("getSettings", json!([]))
    }
    fn save_machine_settings(&self, patch: &serde_json::Value) -> AppResult<MachineSettings> {
      self.answer("saveMachineSettings", json!([patch]))
    }
    fn save_library_settings(&self, patch: &serde_json::Value) -> AppResult<LibrarySettings> {
      self.answer("saveLibrarySettings", json!([patch]))
    }
    fn get_section_types(&self) -> AppResult<Vec<SectionTypeDef>> {
      self.answer("getSectionTypes", json!([]))
    }
    fn save_section_types(&self, types: &[SectionTypeDef]) -> AppResult<Vec<SectionTypeDef>> {
      self.answer("saveSectionTypes", json!([types]))
    }
    fn get_shortcuts(&self) -> AppResult<ShortcutsConfig> {
      self.answer("getShortcuts", json!([]))
    }
    fn save_shortcuts(&self, config: &ShortcutsConfig) -> AppResult<ShortcutsConfig> {
      self.answer("saveShortcuts", json!([config]))
    }
    fn reset_shortcuts(&self, preset: Option<ShortcutArrowPreset>) -> AppResult<ShortcutsConfig> {
      self.answer("resetShortcuts", json!([preset]))
    }
  }
}

mod songs_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::content::Song;
  use presenting_core::error::AppResult;
  use presenting_core::library_types::{
    CreateSongInput, ImportSongInput, SaveSongInput, SongListResult, UpdateSongPropertiesInput,
  };
  use presenting_core::ports::songs::SongsPort;
  use presenting_core::types::BackgroundSpec;

  impl SongsPort for FakeBackend {
    fn list_songs(&self) -> AppResult<SongListResult> {
      self.answer("listSongs", json!([]))
    }
    fn read_song(&self, slug: &str) -> AppResult<Song> {
      self.answer("readSong", json!([slug]))
    }
    fn save_song(&self, input: &SaveSongInput) -> AppResult<Song> {
      self.answer("saveSong", json!([input]))
    }
    fn import_song(&self, input: &ImportSongInput) -> AppResult<Song> {
      self.answer("importSong", json!([input]))
    }
    fn create_song(&self, input: &CreateSongInput) -> AppResult<Song> {
      self.answer("createSong", json!([input]))
    }
    fn update_song_properties(&self, input: &UpdateSongPropertiesInput) -> AppResult<Song> {
      self.answer("updateSongProperties", json!([input]))
    }
    fn mark_song_presented(&self, slug: &str) -> AppResult<Song> {
      self.answer("markSongPresented", json!([slug]))
    }
    fn set_song_collections(&self, slug: &str, collections: &[String]) -> AppResult<Song> {
      self.answer("setSongCollections", json!([slug, collections]))
    }
    fn duplicate_song(&self, slug: &str) -> AppResult<Song> {
      self.answer("duplicateSong", json!([slug]))
    }
    fn delete_song(&self, slug: &str) -> AppResult<()> {
      self.answer("deleteSong", json!([slug]))
    }
    fn set_song_section_type(
      &self,
      slug: &str,
      section_label: &str,
      type_id: &str,
    ) -> AppResult<Song> {
      self.answer("setSongSectionType", json!([slug, section_label, type_id]))
    }
    fn set_song_arrangement(&self, slug: &str, arrangement: Option<&[String]>) -> AppResult<Song> {
      self.answer("setSongArrangement", json!([slug, arrangement]))
    }
    fn set_song_slide_background(
      &self,
      slug: &str,
      slide_key: &str,
      background: Option<&BackgroundSpec>,
    ) -> AppResult<Song> {
      self.answer(
        "setSongSlideBackground",
        json!([slug, slide_key, background]),
      )
    }
    fn reveal_song(&self, slug: &str) -> AppResult<()> {
      self.answer("revealSong", json!([slug]))
    }
  }
}

mod presentations_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::content::Presentation;
  use presenting_core::error::AppResult;
  use presenting_core::library_types::{
    CreatePresentationInput, PresentationListResult, SavePresentationInput,
  };
  use presenting_core::ports::presentations::PresentationsPort;

  impl PresentationsPort for FakeBackend {
    fn list_presentations(&self) -> AppResult<PresentationListResult> {
      self.answer("listPresentations", json!([]))
    }
    fn read_presentation(&self, slug: &str) -> AppResult<Presentation> {
      self.answer("readPresentation", json!([slug]))
    }
    fn create_presentation(&self, input: &CreatePresentationInput) -> AppResult<Presentation> {
      self.answer("createPresentation", json!([input]))
    }
    fn save_presentation(&self, input: &SavePresentationInput) -> AppResult<Presentation> {
      self.answer("savePresentation", json!([input]))
    }
    fn duplicate_presentation(&self, slug: &str) -> AppResult<Presentation> {
      self.answer("duplicatePresentation", json!([slug]))
    }
    fn delete_presentation(&self, slug: &str) -> AppResult<()> {
      self.answer("deletePresentation", json!([slug]))
    }
    fn set_presentation_collections(
      &self,
      slug: &str,
      collections: &[String],
    ) -> AppResult<Presentation> {
      self.answer("setPresentationCollections", json!([slug, collections]))
    }
    fn convert_song_to_presentation(&self, song_slug: &str) -> AppResult<Presentation> {
      self.answer("convertSongToPresentation", json!([song_slug]))
    }
    fn reveal_presentation(&self, slug: &str) -> AppResult<()> {
      self.answer("revealPresentation", json!([slug]))
    }
  }
}

mod library_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::fonts::FontCatalog;
  use presenting_core::lock::LibraryLockStatus;
  use presenting_core::ports::library::LibraryPort;
  use presenting_core::search::{RebuildSearchIndexResult, SearchItemKind, SearchLibraryResponse};
  use presenting_core::workspace::RelocateLibraryResult;

  impl LibraryPort for FakeBackend {
    fn search_library(
      &self,
      query: &str,
      kind: Option<SearchItemKind>,
    ) -> AppResult<SearchLibraryResponse> {
      self.answer("searchLibrary", json!([query, kind]))
    }
    fn rebuild_search_index(&self) -> AppResult<RebuildSearchIndexResult> {
      self.answer("rebuildSearchIndex", json!([]))
    }
    fn list_fonts(&self) -> AppResult<FontCatalog> {
      self.answer("listFonts", json!([]))
    }
    fn get_library_lock_status(&self) -> AppResult<LibraryLockStatus> {
      self.answer("getLibraryLockStatus", json!([]))
    }
    fn override_library_lock(&self) -> AppResult<LibraryLockStatus> {
      self.answer("overrideLibraryLock", json!([]))
    }
    fn pick_folder(
      &self,
      title: Option<&str>,
      default_path: Option<&str>,
    ) -> AppResult<Option<String>> {
      self.answer("pickFolder", json!([title, default_path]))
    }
    fn relocate_library_folder(
      &self,
      library_folder: Option<&str>,
    ) -> AppResult<RelocateLibraryResult> {
      self.answer("relocateLibraryFolder", json!([library_folder]))
    }
  }
}

mod bible_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::bible::{
    BibleBook, BibleLookupResult, BibleSearchResult, BibleTranslationInfo, BibleVerse,
  };
  use presenting_core::error::AppResult;
  use presenting_core::ports::bible::BiblePort;

  impl BiblePort for FakeBackend {
    fn list_bible_translations(&self) -> AppResult<Vec<BibleTranslationInfo>> {
      self.answer("listBibleTranslations", json!([]))
    }
    fn get_bible_books(&self, translation_id: &str) -> AppResult<Vec<BibleBook>> {
      self.answer("getBibleBooks", json!([translation_id]))
    }
    fn get_bible_chapter(
      &self,
      translation_id: &str,
      book_id: u32,
      chapter: u32,
    ) -> AppResult<Vec<BibleVerse>> {
      self.answer("getBibleChapter", json!([translation_id, book_id, chapter]))
    }
    fn lookup_bible_reference(
      &self,
      translation_id: &str,
      reference_query: &str,
    ) -> AppResult<BibleLookupResult> {
      self.answer(
        "lookupBibleReference",
        json!([translation_id, reference_query]),
      )
    }
    fn search_bible(&self, translation_id: &str, query: &str) -> AppResult<BibleSearchResult> {
      self.answer("searchBible", json!([translation_id, query]))
    }
    fn pick_bible_file(&self) -> AppResult<Option<String>> {
      self.answer("pickBibleFile", json!([]))
    }
    fn import_bible_xml(&self, file_path: &str) -> AppResult<BibleTranslationInfo> {
      self.answer("importBibleXml", json!([file_path]))
    }
  }
}

mod media_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::media::{ImportMediaResult, MediaLibrarySnapshot};
  use presenting_core::ports::media::MediaPort;

  impl MediaPort for FakeBackend {
    fn list_media(&self) -> AppResult<MediaLibrarySnapshot> {
      self.answer("listMedia", json!([]))
    }
    fn import_media_files(
      &self,
      file_paths: &[String],
      collection: Option<&str>,
    ) -> AppResult<ImportMediaResult> {
      self.answer("importMediaFiles", json!([file_paths, collection]))
    }
    fn pick_media_files(&self) -> AppResult<Vec<String>> {
      self.answer("pickMediaFiles", json!([]))
    }
    fn copy_media_to_folder(&self, media_id: &str) -> AppResult<MediaLibrarySnapshot> {
      self.answer("copyMediaToFolder", json!([media_id]))
    }
    fn transcode_media(
      &self,
      media_id: &str,
      keep_original: Option<bool>,
    ) -> AppResult<MediaLibrarySnapshot> {
      self.answer("transcodeMedia", json!([media_id, keep_original]))
    }
    fn cancel_media_transcode(&self, media_id: &str) -> AppResult<()> {
      self.answer("cancelMediaTranscode", json!([media_id]))
    }
    fn create_media_collection(&self, name: &str) -> AppResult<MediaLibrarySnapshot> {
      self.answer("createMediaCollection", json!([name]))
    }
    fn set_media_collections(
      &self,
      media_id: &str,
      collections: &[String],
    ) -> AppResult<MediaLibrarySnapshot> {
      self.answer("setMediaCollections", json!([media_id, collections]))
    }
    fn set_media_loop(
      &self,
      media_id: &str,
      loop_playback: bool,
    ) -> AppResult<MediaLibrarySnapshot> {
      self.answer("setMediaLoop", json!([media_id, loop_playback]))
    }
    fn reveal_media(&self, media_id: &str) -> AppResult<()> {
      self.answer("revealMedia", json!([media_id]))
    }
    fn remove_media(&self, media_id: &str) -> AppResult<MediaLibrarySnapshot> {
      self.answer("removeMedia", json!([media_id]))
    }
  }
}

mod playlists_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::ports::playlists::PlaylistsPort;
  use presenting_core::service::{PlaylistListResult, ServiceItem, ServicePlaylist};

  impl PlaylistsPort for FakeBackend {
    fn list_playlists(&self) -> AppResult<PlaylistListResult> {
      self.answer("listPlaylists", json!([]))
    }
    fn read_playlist(&self, id: &str) -> AppResult<ServicePlaylist> {
      self.answer("readPlaylist", json!([id]))
    }
    fn create_playlist(
      &self,
      name: &str,
      items: Option<&[ServiceItem]>,
    ) -> AppResult<ServicePlaylist> {
      self.answer("createPlaylist", json!([name, items]))
    }
    fn save_playlist(&self, playlist: &ServicePlaylist) -> AppResult<ServicePlaylist> {
      self.answer("savePlaylist", json!([playlist]))
    }
    fn delete_playlist(&self, id: &str) -> AppResult<()> {
      self.answer("deletePlaylist", json!([id]))
    }
  }
}

mod layouts_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::library_types::StageLayoutListResult;
  use presenting_core::ports::layouts::LayoutsPort;
  use presenting_core::types::{ConfidenceLayout, StageLayout};

  impl LayoutsPort for FakeBackend {
    fn get_confidence_layout(&self) -> AppResult<ConfidenceLayout> {
      self.answer("getConfidenceLayout", json!([]))
    }
    fn list_stage_layouts(&self) -> AppResult<StageLayoutListResult> {
      self.answer("listStageLayouts", json!([]))
    }
    fn save_stage_layout(&self, layout: &StageLayout) -> AppResult<StageLayout> {
      self.answer("saveStageLayout", json!([layout]))
    }
    fn duplicate_stage_layout(&self, id: &str) -> AppResult<StageLayout> {
      self.answer("duplicateStageLayout", json!([id]))
    }
    fn delete_stage_layout(&self, id: &str) -> AppResult<()> {
      self.answer("deleteStageLayout", json!([id]))
    }
  }
}

mod messages_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::messages::SavedMessage;
  use presenting_core::ports::messages::MessagesPort;

  impl MessagesPort for FakeBackend {
    fn list_messages(&self) -> AppResult<Vec<SavedMessage>> {
      self.answer("listMessages", json!([]))
    }
    fn save_messages(&self, messages: &[SavedMessage]) -> AppResult<Vec<SavedMessage>> {
      self.answer("saveMessages", json!([messages]))
    }
  }
}

mod templates_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::library_types::TemplateListResult;
  use presenting_core::ports::templates::TemplatesPort;
  use presenting_core::types::Template;

  impl TemplatesPort for FakeBackend {
    fn list_templates(&self) -> AppResult<TemplateListResult> {
      self.answer("listTemplates", json!([]))
    }
    fn read_template(&self, id: &str) -> AppResult<Template> {
      self.answer("readTemplate", json!([id]))
    }
    fn save_template(&self, template: &Template) -> AppResult<Template> {
      self.answer("saveTemplate", json!([template]))
    }
    fn duplicate_template(&self, id: &str) -> AppResult<Template> {
      self.answer("duplicateTemplate", json!([id]))
    }
    fn delete_template(&self, id: &str) -> AppResult<()> {
      self.answer("deleteTemplate", json!([id]))
    }
  }
}

mod backup_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::library_types::{
    BackupArchiveInfo, CreateBackupOptions, RestoreBackupResult,
  };
  use presenting_core::ports::backup::BackupPort;
  use presenting_core::recovery::RecoverySessionSnapshot;
  use presenting_core::transfer::{
    ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
    TransferExportResult, TransferImportResult, TransferInspectResult,
  };

  impl BackupPort for FakeBackend {
    fn list_backups(&self) -> AppResult<Vec<BackupArchiveInfo>> {
      self.answer("listBackups", json!([]))
    }
    fn create_backup(&self, options: Option<&CreateBackupOptions>) -> AppResult<BackupArchiveInfo> {
      self.answer("createBackup", json!([options]))
    }
    fn pick_backup_save_path(&self) -> AppResult<Option<String>> {
      self.answer("pickBackupSavePath", json!([]))
    }
    fn pick_backup_restore_file(&self) -> AppResult<Option<String>> {
      self.answer("pickBackupRestoreFile", json!([]))
    }
    fn restore_backup(&self, zip_path: &str) -> AppResult<RestoreBackupResult> {
      self.answer("restoreBackup", json!([zip_path]))
    }
    fn pick_transfer_export_path(&self, default_file_name: &str) -> AppResult<Option<String>> {
      self.answer("pickTransferExportPath", json!([default_file_name]))
    }
    fn pick_transfer_import_file(&self) -> AppResult<Option<String>> {
      self.answer("pickTransferImportFile", json!([]))
    }
    fn export_library_transfer(
      &self,
      options: &ExportLibraryTransferOptions,
    ) -> AppResult<TransferExportResult> {
      self.answer("exportLibraryTransfer", json!([options]))
    }
    fn export_service_bundle(
      &self,
      options: &ExportServiceBundleOptions,
    ) -> AppResult<TransferExportResult> {
      self.answer("exportServiceBundle", json!([options]))
    }
    fn inspect_transfer_archive(&self, zip_path: &str) -> AppResult<TransferInspectResult> {
      self.answer("inspectTransferArchive", json!([zip_path]))
    }
    fn import_transfer_archive(
      &self,
      options: &ImportTransferOptions,
    ) -> AppResult<TransferImportResult> {
      self.answer("importTransferArchive", json!([options]))
    }
    fn get_recovery_session(&self) -> AppResult<Option<RecoverySessionSnapshot>> {
      self.answer("getRecoverySession", json!([]))
    }
    fn save_recovery_session(&self, snapshot: &RecoverySessionSnapshot) -> AppResult<()> {
      self.answer("saveRecoverySession", json!([snapshot]))
    }
    fn clear_recovery_session(&self) -> AppResult<()> {
      self.answer("clearRecoverySession", json!([]))
    }
  }
}

mod remote_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::ports::remote::RemotePort;
  use presenting_core::remote_model::{
    RemoteDeckSnapshot, RemoteServerStatus, RemoteServiceSnapshot,
  };

  impl RemotePort for FakeBackend {
    fn get_remote_status(&self) -> AppResult<RemoteServerStatus> {
      self.answer("getRemoteStatus", json!([]))
    }
    fn set_remote_enabled(&self, enabled: bool) -> AppResult<RemoteServerStatus> {
      self.answer("setRemoteEnabled", json!([enabled]))
    }
    fn regenerate_remote_pin(&self) -> AppResult<RemoteServerStatus> {
      self.answer("regenerateRemotePin", json!([]))
    }
    fn revoke_remote_sessions(&self) -> AppResult<RemoteServerStatus> {
      self.answer("revokeRemoteSessions", json!([]))
    }
    fn select_remote_interface(&self, address: &str) -> AppResult<RemoteServerStatus> {
      self.answer("selectRemoteInterface", json!([address]))
    }
    fn publish_remote_service(&self, snapshot: &RemoteServiceSnapshot) -> AppResult<()> {
      self.answer("publishRemoteService", json!([snapshot]))
    }
    fn publish_remote_deck(&self, snapshot: Option<&RemoteDeckSnapshot>) -> AppResult<()> {
      self.answer("publishRemoteDeck", json!([snapshot]))
    }
  }
}

mod output_impl {
  use serde_json::json;

  use super::super::FakeBackend;
  use presenting_core::error::AppResult;
  use presenting_core::ports::output::OutputPort;
  use presenting_core::types::OutputState;

  impl OutputPort for FakeBackend {
    fn broadcast_output(&self, state: &OutputState) -> AppResult<OutputState> {
      self.answer("broadcastOutput", json!([state]))
    }
    fn get_output_state(&self) -> AppResult<OutputState> {
      self.answer("getOutputState", json!([]))
    }
  }
}
