//! presenting_ui::state::control -- `ControlState`: the Control window workspace (React `useControlStore`).
//! Layer: ui  Rank: 3 (core types + core::ports; owns the toasts/history/settings/output sub-stores)
//! Invariant: fields are written only here (card 080); each slice card adds an `impl ControlState`
//! block in its own file. Backend calls go through `&dyn Backend`; time comes from `now_ms`.

use std::collections::BTreeMap;

use presenting_core::bible::BibleVerse;
use presenting_core::content::{DeckItem, Presentation, PresentationSummary, Song, SongSummary};
use presenting_core::displays::DisplayInfo;
use presenting_core::fonts::{BUNDLED_FONT_FAMILIES, FontCatalog};
use presenting_core::group_colors::{SectionTypeDef, default_section_types};
use presenting_core::library_types::BackupArchiveInfo;
use presenting_core::lock::{LibraryLockStatus, LockState};
use presenting_core::media::{MediaItem, MediaTranscodeProgress};
use presenting_core::messages::SavedMessage;
use presenting_core::recovery::RecoverySessionSnapshot;
use presenting_core::remote_model::RemoteServerStatus;
use presenting_core::service::{ServicePlaylist, ServicePlaylistSummary};
use presenting_core::shortcuts::{
  ShortcutArrowPreset, ShortcutsConfig, create_default_shortcuts_config,
};
use presenting_core::timers::{ClockStyle, create_default_timers};
use presenting_core::transfer::{
  ImportTransferOptions, TransferConflictPolicy, TransferInspectResult,
};
use presenting_core::types::{
  StageLayout, Template, TimerState, default_stage_layout, default_template,
};
use presenting_core::workspace::{EditModeTarget, InspectorTabId, StudioMode, WindowsOpenState};

use crate::filters::LibrarySmartFilter;
use crate::state::history::HistoryState;
use crate::state::output::OutputStore;
use crate::state::settings::SettingsState;
use crate::state::toasts::ToastsState;

mod audio;
mod backup_recovery;
mod bible;
mod canvas_drag;
mod dispatch;
mod edit_draft;
mod init_shortcuts;
mod live_deck;
mod media;
mod messages;
mod modals;
mod outputs;
mod playlist_save;
mod presentations;
mod remote;
mod service_plan;
mod settings_draft;
mod settings_lock;
mod shell;
mod shortcut_dispatch;
mod slide_draft;
mod song_edit;
mod songs;
mod stage_draft;
mod stage_drag;
mod stage_items;
mod template_draft;
mod templates_stage;
/// Timer run and configuration actions.
pub mod timers;
mod transfer;
mod video;
mod windows;

pub use bible::BibleDisplayPatch;
pub use canvas_drag::{CanvasGesture, CanvasLayer, CanvasSpot, SAFE_AREA_REFERENCE_PCT};
pub use edit_draft::{
  EDIT_HISTORY_SCOPE, ElementPatch, SLIDE_HISTORY_SCOPE, SlideDraft, SlideSnapshot, StylePatch,
  TemplateDraft, apply_element_patch, apply_style_patch,
};
pub use playlist_save::{
  PLAYLIST_HISTORY_SCOPE, PlaylistMutationOptions, PlaylistRuntime, sync_playlist_summary_in_list,
};
pub use settings_draft::SettingsDraft;
pub use stage_draft::{
  PaletteEntry, STAGE_HISTORY_SCOPE, STAGE_PALETTE, StageItemPatch, stage_accent_hex,
  stage_kind_name, stage_kind_title,
};

/// Slides panel layout (`viewMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
  /// Thumbnail grid.
  Grid,
  /// Text list.
  List,
}

/// Settings modal tab (`SettingsTabId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTabId {
  /// General.
  General,
  /// Display.
  Display,
  /// Media.
  Media,
  /// Bible.
  Bible,
  /// Audio.
  Audio,
  /// Remote.
  Remote,
  /// Reliability.
  Reliability,
  /// Shortcuts.
  Shortcuts,
  /// Clicker.
  Clicker,
}

/// Backup work on another thread (React `busy` of `BackupRestoreModal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupWork {
  /// An archive is being written.
  Create,
  /// An archive is being unpacked into the library.
  Restore,
}

/// Backup modal mode (`backupModalMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupModalMode {
  /// Create a backup.
  Backup,
  /// Restore a backup.
  Restore,
}

/// Transfer Library / Service Bundle modal tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferModalMode {
  /// Export full library transfer archive.
  ExportLibrary,
  /// Inspect and import a full library transfer or single service bundle archive.
  ImportArchive,
}

/// Transfer archive work running on a background thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferWork {
  /// Writing a full library transfer `.zip`.
  ExportLibrary,
  /// Writing a single service bundle `.zip`.
  ExportBundle,
  /// Inspecting a `.zip` for dry-run preview.
  Inspect,
  /// Importing a `.zip` into the active library.
  Import,
}

/// Lyrics handed to the New Song modal (`NewSongDraft`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSongDraft {
  /// Raw lyrics text.
  pub lyrics_text: String,
  /// Title used when the lyrics carry none.
  pub title_fallback: String,
}

/// Bible passage currently on the Bible tab (`ActiveBiblePassage`).
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveBiblePassage {
  /// Translation id.
  pub translation_id: String,
  /// Translation abbreviation.
  pub translation_abbreviation: String,
  /// Verses in order.
  pub verses: Vec<BibleVerse>,
}

/// Deck slide on air (`liveSlide`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSlide {
  /// Live deck id.
  pub deck_id: String,
  /// Song slug when the deck is a library song.
  pub song_slug: Option<String>,
  /// Flat slide index.
  pub index: usize,
}

/// What a danger confirmation runs on accept (React `onConfirm` closures, by caller).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DangerAction {
  /// Flush autosave, then confirm the window close (`requestAppClosePrompt`).
  CloseApp,
  /// `restoreBackup(zip_path)` (BackupRestoreModal).
  RestoreBackup {
    /// Archive path.
    zip_path: String,
  },
  /// `importTransferArchive(options)` (TransferModal destructive replace).
  ImportTransfer {
    /// Archive import options.
    options: ImportTransferOptions,
  },
  /// `removeMedia(media_id)` (MediaTab).
  RemoveMedia {
    /// Media id.
    media_id: String,
  },
  /// `deletePlaylist(id)` (ServicePanel).
  DeletePlaylist {
    /// Playlist id.
    id: String,
  },
  /// Delete a saved message (Messages tab).
  DeleteMessage {
    /// Message id.
    id: String,
  },
  /// `resetShortcuts()` (ShortcutsModal, SettingsModal).
  ResetShortcuts,
  /// `overrideLibraryLock()` (SettingsModal).
  OverrideLibraryLock,
  /// Reset a presentation slide to its template (SlideEditor).
  ResetSlideToTemplate {
    /// Slide id.
    slide_id: String,
  },
  /// Delete a presentation slide (SlideEditor).
  DeletePresentationSlide {
    /// Slide id.
    slide_id: String,
  },
  /// `deleteSlide(slide_id)` on the active deck (SlidesPanel).
  DeleteSlide {
    /// Slide id.
    slide_id: String,
  },
  /// `deleteStageLayout(id)` (StageMode).
  DeleteStageLayout {
    /// Stage layout id.
    id: String,
  },
}

/// Pending danger confirmation (`DangerConfirmRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DangerConfirmRequest {
  /// Dialog title.
  pub title: String,
  /// Dialog description.
  pub description: String,
  /// Extra detail line.
  pub detail: Option<String>,
  /// Confirm button label.
  pub confirm_label: String,
  /// Cancel button label.
  pub cancel_label: Option<String>,
  /// Prompt even when `confirmOnDelete` is off.
  pub always_prompt: bool,
  /// Action run on accept.
  pub action: DangerAction,
}

/// The Stage mode view state (React `StageMode`: `draft`, `selected_id`, `is_dirty`).
#[derive(Debug, Clone, PartialEq)]
pub struct StageDraft {
  /// The layout the draft was copied from (React `source_layout`).
  pub source: StageLayout,
  /// The layout being edited.
  pub layout: StageLayout,
  /// Selected item id.
  pub selected_id: Option<String>,
  /// Edited since it was loaded or saved.
  pub dirty: bool,
  /// Edits made so far; makes history ids unique.
  pub edit_count: u32,
}

impl StageDraft {
  /// A fresh draft of `source` with its first item selected.
  #[must_use]
  pub fn load(source: &StageLayout) -> Self {
    Self {
      source: source.clone(),
      layout: source.clone(),
      selected_id: source.items.first().map(|item| item.id.clone()),
      dirty: false,
      edit_count: 0,
    }
  }
}

/// One undo/redo direction payload (React history closures, by kind).
#[derive(Debug, Clone, PartialEq)]
pub enum HistoryAction {
  /// Put the Stage mode draft back (`pushStageHistory`, both directions).
  StageDraft {
    /// Draft layout to restore.
    layout: Box<StageLayout>,
    /// Item to select.
    selected_id: Option<String>,
  },
  /// Put a Slide editor draft back (`pushSlideHistory`: undo and redo both restore a snapshot).
  SlideDraft {
    /// Draft content to restore.
    snapshot: Box<SlideSnapshot>,
    /// Layer to select.
    selected_id: Option<String>,
  },
  /// Put a Template editor draft back (`pushEditHistory`).
  TemplateDraft {
    /// Draft template to restore.
    template: Box<Template>,
    /// Layer to select.
    selected_id: Option<String>,
  },
  /// Apply a playlist snapshot (`applyPlaylistMutation`).
  Playlist {
    /// Playlist to make active.
    playlist: ServicePlaylist,
    /// Service item to select.
    item_id: Option<String>,
    /// Status line (`Undo: <label>` / `Redo: <label>`).
    status_message: String,
  },
  /// Save lyrics onto a song base (`saveQuickEditLyrics`).
  QuickEditLyrics {
    /// Song slug.
    slug: String,
    /// Lyrics to save.
    lyrics_raw: String,
    /// Song the lyrics are saved onto.
    base: Box<Song>,
  },
  /// Set a song arrangement (`setSongArrangement`).
  SongArrangement {
    /// Song slug.
    slug: String,
    /// Section labels, or `None` to clear.
    arrangement: Option<Vec<String>>,
  },
}

/// `DEFAULT_DEMO_DECK` (control-store.ts 256-318) as React JSON.
const DEFAULT_DEMO_DECK_JSON: &str = r#"{"id":"demo-amazing-grace","kind":"song","title":"Amazing Grace","author":"John Newton","key":"G","ccli":"22025","copyright":"Public Domain","sections":[{"id":"sec-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"ag-v1-1","lines":["Amazing grace how sweet the sound","That saved a wretch like me"]},{"id":"ag-v1-2","lines":["I once was lost, but now am found","Was blind, but now I see"]}]},{"id":"sec-chorus","label":"Chorus","type":"chorus","slides":[{"id":"ag-c-1","lines":["My chains are gone, I’ve been set free","My God, my Savior has ransomed me"]}]},{"id":"sec-verse-2","label":"Verse 2","type":"verse","slides":[{"id":"ag-v2-1","lines":["Through many dangers, toils, and snares","I have already come"]},{"id":"ag-v2-2","lines":["’Tis grace has brought me safe thus far","And grace will lead me home"]}]},{"id":"sec-bridge","label":"Bridge","type":"bridge","slides":[{"id":"ag-b-1","lines":["When we’ve been there ten thousand years","Bright shining as the sun"]}]}]}"#;

/// A fresh copy of `DEFAULT_DEMO_DECK`.
#[must_use]
pub fn default_demo_deck() -> DeckItem {
  serde_json::from_str(DEFAULT_DEMO_DECK_JSON).unwrap_or_else(|_| DeckItem {
    id: "demo-amazing-grace".to_string(),
    kind: presenting_core::content::DeckItemKind::Song,
    title: "Amazing Grace".to_string(),
    author: None,
    key: None,
    ccli: None,
    copyright: None,
    sections: Vec::new(),
    arrangement: None,
  })
}

/// Control window state (React `ControlStoreState` data fields; actions live in slice files).
#[derive(Debug)]
pub struct ControlState {
  /// Clock for this call: epoch ms set by the app before each action (`Date.now()`).
  pub now_ms: i64,
  /// Local UTC offset in minutes, east positive, set by the shell (React reads the local clock).
  pub utc_offset_minutes: i32,
  /// How the system writes the time, set by the shell (React asks `Intl`).
  pub clock_style: ClockStyle,
  /// Toast queue and error log (`useToastsStore`).
  pub toasts: ToastsState,
  /// Undo/redo stacks (`useHistoryStore`).
  pub history: HistoryState<HistoryAction>,
  /// Unsaved Slide editor draft (`useState` of `SlideEditor`).
  pub slide_draft: SlideDraft,
  /// Unsaved Template editor draft (`useState` of `EditMode`).
  pub template_draft: TemplateDraft,
  /// Running drag on the canvas of Edit mode or Stage mode.
  pub canvas: CanvasGesture,
  /// Machine + library settings (`useSettingsStore`).
  pub settings: SettingsState,
  /// Output state broadcast to windows (`useOutputStore`).
  pub output: OutputStore,
  /// `mode`.
  pub mode: StudioMode,
  /// `viewMode`.
  pub view_mode: ViewMode,
  /// `inspectorTab`.
  pub inspector_tab: InspectorTabId,
  /// `librarySearch`.
  pub library_search: String,
  /// `outputsOpen`.
  pub outputs_open: WindowsOpenState,
  /// The Live Preview shows the second output while that is on (M12).
  pub preview_shows_second: bool,
  /// Parts of the second output's look that no longer exist; the user knows about them.
  missing_look: Vec<&'static str>,
  /// `lastShortcut`.
  pub last_shortcut: String,
  /// `statusMessage`.
  pub status_message: String,
  /// `activeDeck`.
  pub active_deck: Option<DeckItem>,
  /// `activeSlideIndex`.
  pub active_slide_index: Option<usize>,
  /// `selectedSlideIndex`.
  pub selected_slide_index: Option<usize>,
  /// `outputLocked`.
  pub output_locked: bool,
  /// `sectionTypes`.
  pub section_types: Vec<SectionTypeDef>,
  /// The saved messages of the Messages tab.
  pub messages: Vec<SavedMessage>,
  /// False after `messages.json` could not be read: then it is not saved over.
  pub(crate) messages_readable: bool,
  /// Id of the message that the Messages tab edits.
  pub(crate) selected_message_id: Option<String>,
  /// Id of the saved message that the output got last.
  pub(crate) sent_message_id: Option<String>,
  /// `songs`.
  pub songs: Vec<SongSummary>,
  /// `activeSongSlug`.
  pub active_song_slug: Option<String>,
  /// `activeSong`.
  pub active_song: Option<Song>,
  /// `presentations`.
  pub presentations: Vec<PresentationSummary>,
  /// `activePresentationSlug`.
  pub active_presentation_slug: Option<String>,
  /// `activePresentation`.
  pub active_presentation: Option<Presentation>,
  /// `newPresentationModalOpen`.
  pub new_presentation_modal_open: bool,
  /// `quickSlideOpen`.
  pub quick_slide_open: bool,
  /// `activeBiblePassage`.
  pub active_bible_passage: Option<ActiveBiblePassage>,
  /// `mediaItems`.
  pub media_items: Vec<MediaItem>,
  /// `mediaCollections`.
  pub media_collections: Vec<String>,
  /// `mediaActiveCollection`.
  pub media_active_collection: String,
  /// `mediaFolder`.
  pub media_folder: String,
  /// `previewMediaId`.
  pub preview_media_id: Option<String>,
  /// A previewed media item waits for `show_wanted_media_tab` to open the collapsed bin (not in React).
  pub is_media_tab_wanted: bool,
  /// `videoVolume`.
  pub video_volume: f64,
  /// Volume of sounds when they are not muted (not in React).
  pub audio_volume: f64,
  /// Sounds are muted (not in React).
  pub is_audio_muted: bool,
  /// Id of the service item whose video was presented last (not in React).
  pub live_video_item_id: Option<String>,
  /// `videoError`.
  pub video_error: Option<String>,
  /// `transcodeJobs` (by media id).
  pub transcode_jobs: BTreeMap<String, MediaTranscodeProgress>,
  /// `playlists`.
  pub playlists: Vec<ServicePlaylistSummary>,
  /// `activePlaylist`.
  pub active_playlist: Option<ServicePlaylist>,
  /// `activeServiceItemId`.
  pub active_service_item_id: Option<String>,
  /// `playlistSaveStatus`.
  pub playlist_save_status: String,
  /// React module vars of the Service Plan autosave.
  pub playlist_runtime: PlaylistRuntime,
  /// `newSongModalOpen`.
  pub new_song_modal_open: bool,
  /// `newSongDraft`.
  pub new_song_draft: Option<NewSongDraft>,
  /// `songPropertiesTarget`.
  pub song_properties_target: Option<Song>,
  /// `quickEditSongTarget`.
  pub quick_edit_song_target: Option<Song>,
  /// `shortcuts`.
  pub shortcuts: ShortcutsConfig,
  /// `shortcutsModalOpen`.
  pub shortcuts_modal_open: bool,
  /// `settingsModalOpen`.
  pub settings_modal_open: bool,
  /// `settingsActiveTab`.
  pub settings_active_tab: SettingsTabId,
  /// `pendingConfirm`.
  pub pending_confirm: Option<DangerConfirmRequest>,
  /// `libraryLock`.
  pub library_lock: LibraryLockStatus,
  /// `fontCatalog`.
  pub font_catalog: FontCatalog,
  /// `clickerIgnoredVisible`.
  pub clicker_ignored_visible: bool,
  /// `clickerIgnoredCount`.
  pub clicker_ignored_count: u32,
  /// `clickerDetectActive`.
  pub clicker_detect_active: bool,
  /// Deadline in ms when the clicker badge hides (React `clicker_flash_timer`).
  pub clicker_flash_until_ms: Option<i64>,
  /// `librarySmartFilter`.
  pub library_smart_filter: LibrarySmartFilter,
  /// `libraryCollection`.
  pub library_collection: Option<String>,
  /// `lastMarkedSongSlug`.
  pub last_marked_song_slug: Option<String>,
  /// `liveSlide`.
  pub live_slide: Option<LiveSlide>,
  /// `displays`.
  pub displays: Vec<DisplayInfo>,
  /// `templates`.
  pub templates: Vec<Template>,
  /// `editingTemplateId`.
  pub editing_template_id: String,
  /// `editModeTarget`.
  pub edit_mode_target: EditModeTarget,
  /// `editingSlideId`.
  pub editing_slide_id: Option<String>,
  /// `activeTemplateOverrideId`.
  pub active_template_override_id: Option<String>,
  /// `stageLayouts`.
  pub stage_layouts: Vec<StageLayout>,
  /// `activeStageLayoutId`.
  pub active_stage_layout_id: String,
  /// Stage mode draft (view state of React `StageMode`); `None` until the mode is shown.
  pub stage_draft: Option<StageDraft>,
  /// `timers`.
  pub timers: Vec<TimerState>,
  /// `selectedTimerId`.
  pub selected_timer_id: String,
  /// `remoteStatus`.
  pub remote_status: Option<RemoteServerStatus>,
  /// `remotePopoverOpen`.
  pub remote_popover_open: bool,
  /// `backupModalMode`.
  pub backup_modal_mode: Option<BackupModalMode>,
  /// `backups`.
  pub backups: Vec<BackupArchiveInfo>,
  /// Unsaved changes of the Settings dialog; `None` while it is closed.
  pub settings_draft: Option<SettingsDraft>,
  /// The search index is being built again.
  pub is_rebuilding_index: bool,
  /// Backup work that runs now.
  pub backup_busy: Option<BackupWork>,
  /// Percentage of the Bible import that runs now.
  pub bible_import: Option<u8>,
  /// Transfer Library / Service Bundle modal mode.
  pub transfer_modal_mode: Option<TransferModalMode>,
  /// Transfer archive work running now.
  pub transfer_busy: Option<TransferWork>,
  /// Dry-run inspection preview for the selected transfer archive.
  pub transfer_preview: Option<TransferInspectResult>,
  /// Selected conflict policy for transfer import.
  pub transfer_policy: TransferConflictPolicy,
  /// `recoverySnapshot`.
  pub recovery_snapshot: Option<RecoverySessionSnapshot>,
  /// `hasCheckedRecovery`.
  pub has_checked_recovery: bool,
}

impl ControlState {
  /// React's initial store values (control-store.ts 862-925, 3974-3977).
  #[must_use]
  pub fn new() -> Self {
    let template = default_template();
    let stage_layout = default_stage_layout();
    Self {
      now_ms: 0,
      utc_offset_minutes: 0,
      clock_style: ClockStyle::default(),
      toasts: ToastsState::new(),
      history: HistoryState::new(),
      slide_draft: SlideDraft::default(),
      template_draft: TemplateDraft::default(),
      canvas: CanvasGesture::default(),
      settings: SettingsState::new(),
      output: OutputStore::new(),
      mode: StudioMode::Show,
      view_mode: ViewMode::Grid,
      inspector_tab: InspectorTabId::Groups,
      library_search: String::new(),
      outputs_open: WindowsOpenState::default(),
      preview_shows_second: false,
      missing_look: Vec::new(),
      last_shortcut: "None".to_string(),
      status_message: "Ready".to_string(),
      active_deck: Some(default_demo_deck()),
      active_slide_index: None,
      selected_slide_index: None,
      output_locked: false,
      section_types: default_section_types(),
      messages: Vec::new(),
      messages_readable: true,
      selected_message_id: None,
      sent_message_id: None,
      songs: Vec::new(),
      active_song_slug: None,
      active_song: None,
      presentations: Vec::new(),
      active_presentation_slug: None,
      active_presentation: None,
      new_presentation_modal_open: false,
      quick_slide_open: false,
      active_bible_passage: None,
      media_items: Vec::new(),
      media_collections: vec![
        "Backgrounds".to_string(),
        "Foregrounds".to_string(),
        "Stills".to_string(),
      ],
      media_active_collection: "All Media".to_string(),
      media_folder: String::new(),
      preview_media_id: None,
      is_media_tab_wanted: false,
      video_volume: 1.0,
      audio_volume: 1.0,
      is_audio_muted: false,
      live_video_item_id: None,
      video_error: None,
      transcode_jobs: BTreeMap::new(),
      playlists: Vec::new(),
      active_playlist: None,
      active_service_item_id: None,
      playlist_save_status: "Ready".to_string(),
      playlist_runtime: PlaylistRuntime::default(),
      new_song_modal_open: false,
      new_song_draft: None,
      song_properties_target: None,
      quick_edit_song_target: None,
      shortcuts: create_default_shortcuts_config(ShortcutArrowPreset::LeftRight),
      shortcuts_modal_open: false,
      settings_modal_open: false,
      settings_active_tab: SettingsTabId::General,
      pending_confirm: None,
      library_lock: LibraryLockStatus {
        state: LockState::Acquired,
        read_only: false,
        stale: false,
        holder: None,
      },
      font_catalog: FontCatalog {
        bundled: BUNDLED_FONT_FAMILIES
          .iter()
          .map(|name| (*name).to_string())
          .collect(),
        system: Vec::new(),
      },
      clicker_ignored_visible: false,
      clicker_ignored_count: 0,
      clicker_detect_active: false,
      clicker_flash_until_ms: None,
      library_smart_filter: LibrarySmartFilter::All,
      library_collection: None,
      last_marked_song_slug: None,
      live_slide: None,
      displays: Vec::new(),
      editing_template_id: template.id.clone(),
      templates: vec![template],
      edit_mode_target: EditModeTarget::Template,
      editing_slide_id: None,
      active_template_override_id: None,
      active_stage_layout_id: stage_layout.id.clone(),
      stage_draft: None,
      stage_layouts: vec![stage_layout],
      timers: create_default_timers(),
      selected_timer_id: "timer-countdown".to_string(),
      remote_status: None,
      remote_popover_open: false,
      backup_modal_mode: None,
      settings_draft: None,
      is_rebuilding_index: false,
      backup_busy: None,
      transfer_modal_mode: None,
      bible_import: None,
      transfer_busy: None,
      transfer_preview: None,
      transfer_policy: TransferConflictPolicy::MergeKeepNewer,
      backups: Vec::new(),
      recovery_snapshot: None,
      has_checked_recovery: false,
    }
  }
}

impl Default for ControlState {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  #[test]
  fn control_stage_history_puts_a_draft_back() {
    let mut s = ControlState::new();
    s.apply_stage_history(&default_stage_layout(), None);
    assert!(s.stage_draft.is_none());
    s.stage_draft = Some(StageDraft::load(&default_stage_layout()));
    let renamed = StageLayout {
      name: "Edited".to_string(),
      ..default_stage_layout()
    };
    let action = HistoryAction::StageDraft {
      layout: Box::new(renamed),
      selected_id: Some("stage-next".to_string()),
    };
    let HistoryAction::StageDraft {
      layout,
      selected_id,
    } = action
    else {
      return;
    };
    s.apply_stage_history(&layout, selected_id);
    let draft = s.stage_draft.unwrap();
    assert_eq!(draft.layout.name, "Edited");
    assert_eq!(draft.selected_id.as_deref(), Some("stage-next"));
    assert!(draft.dirty);
    assert_eq!(draft.source, default_stage_layout());
  }

  use super::*;

  #[test]
  fn control_draft_history_undo_redo() {
    use crate::state::history::HistoryCommand;
    use presenting_core::ports::{
      app::AppPort, backup::BackupPort, bible::BiblePort, layouts::LayoutsPort,
      library::LibraryPort, media::MediaPort, messages::MessagesPort, output::OutputPort,
      playlists::PlaylistsPort, presentations::PresentationsPort, remote::RemotePort,
      settings::SettingsPort, songs::SongsPort, templates::TemplatesPort,
    };
    struct Quiet;
    impl AppPort for Quiet {}
    impl BackupPort for Quiet {}
    impl BiblePort for Quiet {}
    impl LayoutsPort for Quiet {}
    impl LibraryPort for Quiet {}
    impl MediaPort for Quiet {}
    impl MessagesPort for Quiet {}
    impl OutputPort for Quiet {}
    impl PlaylistsPort for Quiet {}
    impl PresentationsPort for Quiet {}
    impl RemotePort for Quiet {}
    impl SettingsPort for Quiet {}
    impl SongsPort for Quiet {}
    impl TemplatesPort for Quiet {}

    let be = Quiet;
    let mut s = ControlState::new();
    let snap = |line: &str| SlideSnapshot {
      lines: vec![line.to_string()],
      ..SlideSnapshot::default()
    };
    s.slide_draft.snapshot = snap("after");
    s.history.push(HistoryCommand {
      id: "s1".to_string(),
      label: "Edit layer properties".to_string(),
      scope: Some(SLIDE_HISTORY_SCOPE.to_string()),
      undo: HistoryAction::SlideDraft {
        snapshot: Box::new(snap("before")),
        selected_id: Some("p".to_string()),
      },
      redo: HistoryAction::SlideDraft {
        snapshot: Box::new(snap("after")),
        selected_id: None,
      },
    });
    assert!(s.undo(&be));
    assert_eq!(s.slide_draft.snapshot, snap("before"));
    assert_eq!(s.slide_draft.selected_id.as_deref(), Some("p"));
    assert!(s.slide_draft.is_dirty);
    assert!(s.redo(&be));
    assert_eq!(s.slide_draft.snapshot, snap("after"));
    assert_eq!(s.slide_draft.selected_id, None);

    let mut named = default_template();
    named.name = "Named".to_string();
    s.history.push(HistoryCommand {
      id: "t1".to_string(),
      label: "Rename template".to_string(),
      scope: Some(EDIT_HISTORY_SCOPE.to_string()),
      undo: HistoryAction::TemplateDraft {
        template: Box::new(default_template()),
        selected_id: Some("q".to_string()),
      },
      redo: HistoryAction::TemplateDraft {
        template: Box::new(named.clone()),
        selected_id: None,
      },
    });
    s.template_draft.template = named;
    assert!(s.undo(&be));
    assert_eq!(s.template_draft.template.name, "Default Center");
    assert_eq!(s.template_draft.selected_id.as_deref(), Some("q"));
    s.history.clear_scope(EDIT_HISTORY_SCOPE);
    assert_eq!(s.history.undo_label(), Some("Edit layer properties"));
    s.history.clear_scope(SLIDE_HISTORY_SCOPE);
    assert!(!s.history.can_undo() && !s.history.can_redo());
  }

  #[test]
  fn control_fields_initial_values() {
    let s = ControlState::new();
    let deck = s.active_deck.as_ref().unwrap();
    assert_eq!(deck.id, "demo-amazing-grace");
    assert_eq!(deck.sections.len(), 4);
    assert_eq!(
      deck
        .sections
        .iter()
        .map(|sec| sec.slides.len())
        .sum::<usize>(),
      6
    );
    assert_eq!(
      deck.sections[1].slides[0].lines[0],
      "My chains are gone, I\u{2019}ve been set free"
    );
    assert_eq!(s.mode, StudioMode::Show);
    assert_eq!(s.last_shortcut, "None");
    assert_eq!(s.status_message, "Ready");
    assert_eq!(s.media_active_collection, "All Media");
    assert_eq!(
      s.media_collections,
      vec!["Backgrounds", "Foregrounds", "Stills"]
    );
    assert_eq!(s.selected_timer_id, "timer-countdown");
    assert_eq!(s.templates.len(), 1);
    assert_eq!(s.editing_template_id, s.templates[0].id);
    assert_eq!(s.active_stage_layout_id, s.stage_layouts[0].id);
    assert_eq!(s.font_catalog.bundled.len(), 7);
    assert_eq!(s.library_lock.state, LockState::Acquired);
    assert!(s.timers.iter().any(|t| t.id == "timer-countdown"));
    assert_eq!(s.library_smart_filter, LibrarySmartFilter::All);
  }
}
