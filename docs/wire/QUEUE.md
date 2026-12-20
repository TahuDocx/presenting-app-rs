# Wire queue

Plan: `PLAN-wire.md` (row = its port-map id). Any executor agent starts a given card with
`wire.py start NNN` (no-arg `start` takes the first `todo` row). Status: `plan` (row planned, card
file not written yet) · `todo` · `doing` · `done` · `blocked` · `hold` (waits for a reviewer or
user decision; agents skip it). Only `wire.py` and the reviewer edit this table. The card writer
writes the card file, then sets `plan` -> `todo`. Card rules: `CARD-TEMPLATE.md`.
Tier: lowest executor that may run the card (`small` = haiku, local Qwen or similar; `mid` =
sonnet, other strong agents or the user; `lead` = orchestrator or user only; table in
`PLAN-wire.md`). Two fails move a card one tier up. Same crate = one card at a time; up to 3
cards at once in different crates, any mix of agents.

| id | status | milestone | card | row | scope (React source -> Rust target) | tier | deps |
|----|--------|-----------|------|-----|-------------------------------------|------|------|
| 001 | done | M3 | cards/001-slugify-ascii.md | 1a | lyrics.ts slugifyAscii, allocateUniqueSlug -> core::slug | small | - |
| 002 | done | M3 | cards/002-strip-inline-chords.md | 1a | lyrics.ts stripInlineChords -> core::lyrics | small | - |
| 003 | done | M3 | cards/003-infer-section-type.md | 1a | lyrics.ts inferSectionTypeFromLabel -> core::lyrics | small | - |
| 004 | done | M2 | cards/004-group-colors.md | 1d | group-colors.ts section types -> core::group_colors | small | - |
| 005 | done | M2 | cards/005-section-color-lookup.md | 1d | group-colors.ts resolveSectionType, getSectionColorVar -> core::group_colors | small | - |
| 006 | done | M3 | cards/006-deck-copyright.md | 1a | lyrics.ts formatDeckCopyright, slideBackgroundKey -> core::lyrics (spike, step 0.3) | small | - |
| 007 | done | M10 | cards/007-timer-durations.md | 1c | timers.ts durations -> core::timers | small | - |
| 008 | done | M3 | cards/008-parse-lyrics-text.md | 1a | lyrics.ts parseLyricsText -> core::lyrics | small | 006, 144 |
| 009 | done | M3 | cards/009-serialize-lyrics.md | 1a | lyrics.ts serializeLyrics -> core::lyrics | small | 008 |
| 010 | done | M3 | cards/010-song-to-deck-item.md | 1a | lyrics.ts songToDeckItem -> core::lyrics | small | 008, 144, 145 |
| 011 | done | M6 | cards/011-shortcut-binding.md | 1b | shortcuts.ts normalizeShortcutBinding, parseKeyboardEventToShortcut, matchesShortcutBinding, formatShortcutLabel -> core::shortcuts | small | - |
| 012 | done | M6 | cards/012-shortcut-config.md | 1b | shortcuts.ts SHORTCUT_ACTION_IDS/META, createDefaultShortcutsConfig, resolveShortcutAction, assign/removeShortcutBinding, applyArrowPresetToShortcuts -> core::shortcuts | small | 011 |
| 013 | done | M6 | cards/013-clicker-rejection.md | 1b | shortcuts.ts normalizeClickerKeys, isClickerRejectedEvent, findClickerShortcutConflicts -> core::shortcuts | small | 011, 012 |
| 014 | done | M6 | cards/014-ui-shortcuts-use-core.md | 1b | ui/src/shortcuts.rs routes through core::shortcuts | small | 011, 012 |
| 015 | done | M10 | cards/015-timer-evaluate.md | 1c | timers.ts createDefaultTimers, resolveTargetEpochMs, evaluateTimerAt, formatTimerClock -> core::timers (large: ~450 lines with tests) | small | 007 |
| 016 | done | M10 | cards/016-timer-actions.md | 1c | timers.ts start/pause/toggle/resetTimer -> core::timers (nudge, duration, target time moved to 146) | small | 015 |
| 017 | done | M10 | cards/017-apply-timer-names.md | 1c | timer-names.ts applyTimerNames -> core::timer_names | small | 015 |
| 018 | done | M8 | cards/018-stage-helpers.md | 1c | stage-helpers.ts computeTimerDisplayMs, formatStageTimer -> core::stage_helpers (other 3 fns: later cards) | small | 007 |
| 019 | done | M2 | cards/019-ordered-sections.md | 1d | group-colors.ts resolveOrderedSections, buildOutputDeckSections, buildOutputDeckArrangement -> core::group_colors | small | 144, 145 |
| 020 | done | M2 | cards/020-flat-deck-slides.md | 1d | group-colors.ts buildFlatDeckSlides -> core::group_colors | small | 019, 144 |
| 021 | done | M2 | cards/021-next-slide-action.md | 1d | group-colors.ts computeNextSlideAction -> core::group_colors | small | 020 |
| 022 | done | M9 | cards/022-geometry-rects.md | 1e | geometry.ts clampRect, computeSafeAreaRect, moveRect, resizeRect -> core::geometry | small | - |
| 023 | done | M23 | cards/023-geometry-snap-align.md | 1e | geometry.ts snapRect, alignRect, reorderElementZ -> core::geometry | small | 022 |
| 024 | done | M9 | cards/024-autofit.md | 1e | autofit.ts estimateWrappedLineCount, doesTextFitAtSize, computeAutoFitFontSize + TextWidthMeasurer trait -> core::autofit | small | - |
| 025 | done | M23 | cards/025-slide-element-resolve.md | 1f | slide-elements.ts hasSlideElementOverride, resolveSlideElements -> core::slide_elements (clone = Rust `.clone()`) | small | 144 |
| 026 | done | M23 | cards/026-slide-element-edit.md | 1f | slide-elements.ts createSlideElement, duplicateSlideElement, toggleElementLock, toggleElementVisibility -> core::slide_elements | small | 025, 022 |
| 027 | done | M23 | cards/027-slide-in-presentation.md | 1f | slide-elements.ts applySlideOverrideToPresentation, addSlideToPresentation, duplicateSlideInPresentation, deleteSlideFromPresentation -> core::slide_elements | small | 025, 026, 144 |
| 028 | done | M5 | cards/028-types-media-helpers.md | 1g | types.ts resolveMediaLoop, resolveLogoMedia, resolveEmptyBackground, extractSlideBackground -> core::types (MediaKind from core::media) | small | 151 |
| 029 | done | M2 | cards/029-types-defaults.md | 1g | types.ts ConfidenceLayout, DEFAULT_STAGE_LAYOUT, DEFAULT_CONFIDENCE_LAYOUT -> core::types (the rest exists) | small | - |
| 030 | done | M5 | cards/030-service-plan-list-ops.md | 1h | data/playlists.ts insertServiceItemAt, createServiceItemId, reorderList, moveServiceItemInList, findNextPresentableServiceItem -> core::service_plan | small | 150 |
| 031 | done | M23.2 | cards/031-presentation-deck.md | 1h | data/presentations.ts presentationToDeckItem, buildQuickSlideContent -> core::presentations | small | 144 |
| 032 | done | M23.2 | cards/032-presentation-filters.md | 1h | data/presentations.ts collectPresentationTags/Collections, filterPresentations -> core::presentations | small | 031, 144 |
| 033 | done | M4 | cards/033-scripture-slides.md | 1h | data/scripture.ts formatVerseRangeRef, versesToSlides, versesToDeckItem, formatCopyPassageText -> core::scripture | small | 144, 152 |
| 034 | done | M19 | cards/034-remote-model.md | 1h | data/remote.ts resolveRemoteInsertIndex, buildRemoteServiceSnapshot + remote-model.ts snapshot/tab helpers -> core::remote_model (countdown helpers: 153) | small | 150 |
| 035 | done | M33 | cards/035-misc-helpers.md | 1h | songs.ts appendUniqueTags, errors.ts isAppError/formatAppError -> core::{tags, error} (recovery snapshot: 154) | small | - |
| 036 | done | M6.1 | cards/036-song-filters.md | 1i | library-filters.ts collectSongTags, collectSongCollections, filterSongs, formatLastUsed -> ui::filters | small | 145 |
| 037 | done | M5 | cards/037-media-filter-list-scroll.md | 1i | media-filter.ts, list-scroll.ts -> ui::{filters, list_scroll} | small | 036, 151 |
| 038 | done | M1 | cards/038-resize-rest.md | 1i | lib/resize.ts computeVerticalSplitPct, computeMediaPreviewWidth, clampWorkspaceLayout, WORKSPACE_LIMITS -> ui::resize | small | - |
| 039 | done | M0.1 | cards/039-audit-output-diff-settings.md | 1j | audit output-diff.test.ts, config.test.ts; add the one missing library-settings case to infra tests/config.rs | mid | - |
| 040 | done | M11 | cards/040-core-lock.md | 2a | lock.ts LibraryLockInfo/Status types, parseLockInfo, isLockStale (+ ISO parse) -> core::lock (pure) | small | - |
| 041 | done | M11 | cards/041-library-lock-io.md | 2a | infra/lock.ts inspect/acquire/refresh/releaseLibraryLock(+Sync) file I/O -> infra::lock | small | 040 |
| 042 | done | M6.1 | cards/042-watcher-classify.md | 2b | infra/watcher.ts LibraryChange types, classifyLibraryPath, createChangeAggregator (clock passed in) -> core::library_change (pure) | small | - |
| 043 | done | M6.1 | cards/043-watcher-notify.md | 2b | infra/watcher.ts watchLibraryFolder (notify 9) -> infra::watcher | small | 042 |
| 044 | done | M33 | cards/044-zip-write.md | 2c | infra/zip.ts sanitizeZipEntryName, createZipBuffer (zip crate) -> infra::archive | small | - |
| 045 | done | M33 | cards/045-zip-extract.md | 2c | infra/zip.ts extractZipEntries (zip crate) -> infra::archive | small | 044 |
| 046 | done | M11 | cards/046-font-catalog.md | 2d | infra/fonts.ts FontCatalog, BUNDLED_FONT_FAMILIES, parseWindowsFontRegistryOutput, mergeFontFamilies -> core::fonts (pure; I/O moved to 157) | small | - |
| 047 | done | M5 | cards/047-media-kind-codec.md | 2e | infra/ffmpeg.ts inferMediaKindFromPath, classifyMediaCodec, buildTranscodeToMp4Args, progress lines -> infra::media_probe | small | - |
| 048 | done | M5 | cards/048-media-probe-run.md | 2e | infra/ffmpeg.ts tool paths, probeMediaFile -> infra::media_probe | small | 047 |
| 049 | done | M5 | cards/049-media-transcode-run.md | 2e | infra/ffmpeg.ts transcodeMediaToMp4 (progress, cancel) -> infra::media_probe | mid | 048, 155 |
| 050 | done | M4 | cards/050-bible-db-schema.md | 2f | infra/db.ts initBibleDatabaseSchema, getDatabaseUserVersion, validateBibleDatabase, read-only open -> infra::db | small | - |
| 051 | done | M7 | cards/051-displays-close-guard.md | 2g | infra/displays.ts pickOutputDisplay, computeWindowedOutputBounds; close-guard.ts -> core::displays | small | - |
| 052 | todo | M2 | cards/052-services-section-types.md | 3a | services/section-types.ts -> services::section_types | small | 004 |
| 053 | todo | M6 | cards/053-services-shortcuts.md | 3a | services/shortcuts.ts -> services::shortcuts | small | 012 |
| 054 | todo | M33 | cards/054-services-recovery.md | 3a | services/recovery.ts -> services::recovery | small | 154 |
| 055 | todo | M11 | cards/055-services-settings.md | 3b | services/settings.ts updateMachineSettings, updateLibrarySettings -> services::settings | small | - |
| 056 | todo | M3 | cards/056-storage-list-read.md | 3c | services/storage.ts resolveSongFilePath, listSongs, readSong + meta normalize -> services::storage | small | 010, 162 |
| 057 | todo | M3.1 | cards/057-storage-create-import.md | 3c | services/storage.ts importSong, createNewSong -> services::storage | small | 056, 160 |
| 058 | todo | M3.1 | cards/058-storage-save-props.md | 3c | services/storage.ts saveSong, updateSongProperties, duplicateSong, deleteSong -> services::storage | small | 057 |
| 059 | todo | M11 | cards/059-storage-section-arrangement.md | 3c | services/storage.ts updateSongSectionType, updateSongArrangement, setSongSlideBackground -> services::storage | small | 058 |
| 060 | todo | M6.1 | cards/060-storage-mark-collections.md | 3c | services/storage.ts markSongPresented, setSongCollections -> services::storage | small | 059 |
| 061 | todo | M23.2 | cards/061-presentations-list-read.md | 3d | services/presentations.ts resolvePresentationFilePath, listPresentations, readPresentation -> services::presentations | small | 031, 162 |
| 062 | todo | M23.2 | cards/062-presentations-create-save.md | 3d | services/presentations.ts create, save, duplicate, deletePresentation -> services::presentations | small | 061, 160 |
| 063 | todo | M23.2 | cards/063-presentations-collections-convert.md | 3d | services/presentations.ts setPresentationCollections, convertSongToPresentation -> services::presentations | small | 062, 057 |
| 064 | todo | M5 | cards/064-playlists-list-read-create.md | 3e | services/playlists.ts listPlaylists, readPlaylist, createPlaylist -> services::playlists | small | 030 |
| 065 | todo | M5 | cards/065-playlists-save-delete.md | 3e | services/playlists.ts savePlaylist, deletePlaylist -> services::playlists | small | 064 |
| 066 | todo | M9 | cards/066-templates-builtin-list.md | 3f | services/templates.ts BUILT_IN_TEMPLATES (JSON fixture), migration, validation, ensure, list, read -> services::templates | small | 029, 162 |
| 067 | todo | M9 | cards/067-templates-save-dup-delete.md | 3f | services/templates.ts saveTemplate, duplicateTemplate, deleteTemplate -> services::templates | small | 066 |
| 068 | todo | M10 | cards/068-stage-layouts.md | 3f | services/stage-layouts.ts (4 fns) -> services::stage_layouts | small | 029, 162 |
| 069 | todo | M8.1 | cards/069-confidence-layouts.md | 3f | services/confidence-layouts.ts -> services::confidence_layouts | small | 029 |
| 070 | todo | M33 | cards/070-backup-create-list.md | 3g | services/backup.ts createLibraryBackup, listLibraryBackups, prune, createAutoCloseBackup -> services::backup | small | 044, 045, 162 |
| 071 | todo | M33 | cards/071-backup-restore.md | 3g | services/backup.ts restoreLibraryBackup -> services::backup | small | 070 |
| 072 | todo | M5 | cards/072-media-list-paths.md | 3h | services/media.ts resolveEffectiveMediaFolder, pathToMediaUrl, isPathInsideDir, listMedia, getRegisteredMediaFilePaths, getMediaItemFilePath -> services::media | small | 151 |
| 073 | todo | M5 | cards/073-media-import-copy-remove.md | 3h | services/media.ts importMediaFiles, copyMediaIntoFolder, removeMediaItem -> services::media | small | 072, 048 |
| 074 | todo | M5 | cards/074-media-collections-transcode.md | 3h | services/media.ts createMediaCollection, setMediaItemCollections, setMediaItemLoop, transcodeMediaItem -> services::media | small | 073, 049 |
| 075 | todo | M4 | cards/075-bible-reference-parse.md | 3i | services/bible.ts normalizeBibleLookupToken, parseReference -> core::bible (pure) | small | 152 |
| 076 | todo | M4 | cards/076-bible-bundled-list.md | 3i | services/bible.ts ensureBundledBibles, listBibleTranslations, getBibleBooks -> services::bible | small | 050 |
| 077 | todo | M4 | cards/077-bible-chapter-lookup.md | 3i | services/bible.ts getBibleChapter, lookupBibleReference -> services::bible | small | 075, 076 |
| 078 | todo | M15 | cards/078-song-search-fts.md | 3j | search types, buildFtsMatchQuery, fold, server/library-query.ts searchSongHits -> core::search (pure) | small | 145 |
| 079 | plan | M1 | cards/079-ports-traits.md | 4.0 | preload/index.ts + shared/ipc.ts -> core::ports::* (one file per domain) | lead | 078 |
| 080 | plan | M1 | cards/080-control-state-fields.md | 4.0 | control-store.ts ControlStoreState fields -> ui::state::control::mod | lead | 079 |
| 081 | plan | M1 | cards/081-toasts-state.md | 4a | toasts-store.ts -> ui::state::toasts | small | 079 |
| 082 | plan | M33 | cards/082-history-state.md | 4a | history-store.ts -> ui::state::history | small | 079 |
| 083 | plan | M11 | cards/083-settings-state-load-update.md | 4b | settings-store.ts loadSettings, updateMachineSettings, updateLibrarySettings -> ui::state::settings | small | 079 |
| 084 | plan | M1 | cards/084-settings-state-layout-theme.md | 4b | settings-store.ts updateWorkspaceLayout, toggleTheme, reset -> ui::state::settings | small | 083 |
| 085 | plan | M2 | cards/085-output-state-present.md | 4c | output-store.ts setOutput, presentSlide, setDeckSections -> ui::state::output | small | 079, 021 |
| 086 | plan | M6 | cards/086-output-state-layers.md | 4c | output-store.ts toggleClearHold, clearLayer, setBackground, setEmptyBackground, setLogoMedia, setIdleOutput, resetOutput -> ui::state::output | small | 085 |
| 087 | plan | M12 | cards/087-output-state-screens.md | 4c | output-store.ts toggle/setScreenOverride, setTemplate, setStageLayout, setTimers, setSafeAreaPct, setBackgroundPriority -> ui::state::output | small | 086 |
| 088 | plan | M1 | cards/088-ctl-shell-modes.md | 4d | control-store.ts 2717-2786 setMode..toggleTheme -> control::shell | small | 080 |
| 089 | plan | M11 | cards/089-ctl-shell-modals-danger.md | 4d | control-store.ts 3520-3589 settings modal, danger confirm -> control::shell | small | 088 |
| 090 | plan | M6.1 | cards/090-ctl-songs-library.md | 4d | control-store.ts 869-933, 1158-1173 filters, collections, handleLibraryChanged, loadSongs -> control::library_songs | small | 080 |
| 091 | plan | M3 | cards/091-ctl-songs-select.md | 4d | control-store.ts 2030-2100 selectSong, setDefaultSongEmptySlide -> control::library_songs | small | 090 |
| 092 | plan | M3.1 | cards/092-ctl-songs-crud.md | 4d | control-store.ts 2215-2392 import/new/create/properties/duplicate/delete/reveal song -> control::library_songs | small | 091 |
| 093 | plan | M11 | cards/093-ctl-songs-quickedit-arrangement.md | 4d | control-store.ts 3326-3519 quick edit, setSongArrangement, setSongSlideBackground -> control::library_songs | small | 092 |
| 094 | plan | M23.2 | cards/094-ctl-presentations-crud.md | 4d | control-store.ts 1174-1311 -> control::presentations | small | 080 |
| 095 | plan | M23.2 | cards/095-ctl-presentations-service.md | 4d | control-store.ts 1312-1352 addPresentationToService, new/quick modals -> control::presentations | small | 094 |
| 096 | plan | M23.2 | cards/096-ctl-quick-slide.md | 4d | control-store.ts 1353-1389 presentQuickSlide, saveQuickSlideAsPresentation -> control::presentations | small | 095 |
| 097 | plan | M5 | cards/097-ctl-media-load-import.md | 4d | control-store.ts 1390-1455 -> control::media | small | 080 |
| 098 | plan | M5 | cards/098-ctl-media-transcode-collections.md | 4d | control-store.ts 1456-1591 -> control::media | small | 097 |
| 099 | plan | M5 | cards/099-ctl-media-present.md | 4d | control-store.ts 1592-1657 presentMediaBackground, playMediaAudio, transcode progress -> control::media | small | 098 |
| 100 | plan | M5 | cards/100-ctl-playlists.md | 4d | control-store.ts 1658-1768 -> control::service_plan | small | 080 |
| 101 | plan | M5 | cards/101-ctl-service-add.md | 4d | control-store.ts 1769-1848 add song/media/note to service -> control::service_plan | small | 100 |
| 102 | plan | M5 | cards/102-ctl-service-select-edit.md | 4d | control-store.ts 1849-2029 select/reorder/move/duplicate/note/remove item -> control::service_plan | small | 101 |
| 103 | plan | M4 | cards/103-ctl-bible.md | 4d | control-store.ts 2101-2214 -> control::bible | small | 080 |
| 104 | plan | M2 | cards/104-ctl-deck-present.md | 4d | control-store.ts 2393-2498 setActiveDeck, presentSlideAt -> control::live_deck | small | 080, 085 |
| 105 | plan | M2 | cards/105-ctl-deck-step-jump.md | 4d | control-store.ts 2499-2553 stepSlide, jumpToSection -> control::live_deck | small | 104 |
| 106 | plan | M2 | cards/106-ctl-deck-slide-edit.md | 4d | control-store.ts 2554-2716 setSectionType, duplicate/deleteSlide, toggleOutputLock -> control::live_deck | small | 105 |
| 107 | plan | M7 | cards/107-ctl-windows-displays.md | 4d | control-store.ts 2787-2851 -> control::windows | small | 080 |
| 108 | plan | M10 | cards/108-ctl-stage-layouts.md | 4d | control-store.ts 2852-2980 loadTemplates, stage layouts -> control::templates_stage | small | 080 |
| 109 | plan | M23 | cards/109-ctl-edit-mode.md | 4d | control-store.ts 3103-3207 edit-mode target, slide editor, slide override, sections -> control::templates_stage | small | 108 |
| 110 | plan | M9 | cards/110-ctl-templates-crud.md | 4d | control-store.ts 3208-3321 templates CRUD, applyTemplateToLive, default template, safe area -> control::templates_stage | small | 109 |
| 111 | plan | M10 | cards/111-ctl-timers-run.md | 4d | control-store.ts 2981-3048 -> control::timers | small | 080, 016 |
| 112 | plan | M10 | cards/112-ctl-timers-config.md | 4d | control-store.ts 3049-3102 updateTimerConfig, renameTimer, hideTimerById -> control::timers | small | 111 |
| 113 | plan | M11 | cards/113-ctl-settings-apply.md | 4d | control-store.ts 3590-3680 applySettingsUpdate -> control::settings_lock | small | 080 |
| 114 | plan | M11 | cards/114-ctl-library-lock-fonts.md | 4d | control-store.ts 3681-3768 library lock, relocate, fonts, clicker -> control::settings_lock | small | 113 |
| 115 | plan | M33 | cards/115-ctl-backup.md | 4d | control-store.ts 3769-3853 -> control::backup_recovery | small | 080 |
| 116 | plan | M33 | cards/116-ctl-recovery-autosave.md | 4d | control-store.ts 3854-3927 -> control::backup_recovery | small | 115 |
| 117 | plan | M18 | cards/117-ctl-remote-status.md | 4d | control-store.ts 3928-4002 -> control::remote | small | 080 |
| 118 | plan | M19 | cards/118-ctl-remote-command.md | 4d | control-store.ts 4003-4120 handleRemoteCommand -> control::remote | small | 117, 102, 105 |
| 119 | plan | M6 | cards/119-ctl-shortcut-dispatch.md | 4d | control-store.ts 1010-1157 shortcuts load/save, dispatchShortcutAction, setLogoMedia, section types -> control::init_shortcuts | small | 106, 014 |
| 120 | plan | M1 | cards/120-ctl-initialize-studio.md | 4d | control-store.ts 934-1009 initializeStudio -> control::init_shortcuts | small | 088-119 |
| 121 | plan | M1 | cards/121-app-ports-impl.md | 5 | crates/app implements core::ports with services | mid | 120 |
| 122 | plan | M1 | cards/122-bind-titlebar-menus.md | 5 | TitleBar + menus -> control_state | mid | 121 |
| 123 | plan | M5 | cards/123-bind-service-panel.md | 5 | ServicePanel -> control_state | mid | 122 |
| 124 | plan | M2 | cards/124-bind-slides-panel.md | 5 | SlidesPanel -> control_state | small | 123 |
| 125 | plan | M2 | cards/125-bind-preview-panel.md | 5 | PreviewPanel -> output_state | small | 124 |
| 126 | plan | M11 | cards/126-bind-inspector.md | 5 | InspectorPanel + ArrangementEditor -> control_state | small | 123 |
| 127 | plan | M3 | cards/127-bind-songs-tab.md | 5 | SongsTab -> control_state | small | 123 |
| 128 | plan | M23.2 | cards/128-bind-presentations-tab.md | 5 | PresentationsTab -> control_state | small | 123 |
| 129 | plan | M5 | cards/129-bind-media-tab.md | 5 | MediaTab -> control_state | small | 123 |
| 130 | plan | M4 | cards/130-bind-bible-tab.md | 5 | BibleTab -> control_state | small | 123 |
| 131 | plan | M10 | cards/131-bind-timers-tab.md | 5 | TimersTab -> control_state | small | 123 |
| 132 | plan | M9 | cards/132-bind-templates-tab.md | 5 | TemplatesTab -> control_state | small | 123 |
| 133 | plan | M23 | cards/133-bind-edit-mode.md | 5 | EditMode + ElementProps -> control_state | small | 132 |
| 134 | plan | M10 | cards/134-bind-stage-mode.md | 5 | StageMode -> control_state | small | 131 |
| 135 | plan | M6 | cards/135-bind-shortcuts-toasts.md | 5 | global key router + toasts -> control_state | small | 122 |
| 136 | plan | M18 | cards/136-remote-auth-pin.md | 6a | server/auth.ts clampPinLength, generateNumericPin, normalizeClientIp, isAllowedLanAddress -> remote-server::auth | small | - |
| 137 | plan | M18 | cards/137-remote-auth-manager.md | 6a | server/auth.ts createRemoteAuthManager (lockout, sessions) -> remote-server::auth | small | 136 |
| 138 | plan | M18 | cards/138-remote-network.md | 6a | server/network.ts listLanInterfaces, generateRemoteQrSvg, parseClientDeviceLabel -> remote-server::network | small | - |
| 139 | plan | M19 | cards/139-remote-parse.md | 6b | server/index.ts parseRemoteCommand, parseRemoteQuery -> remote-server::protocol | small | - |
| 140 | plan | M18 | cards/140-remote-server-http-ws.md | 6b | server/index.ts HTTP + WS plumbing (axum, tokio-tungstenite) -> remote-server | mid | 137, 138, 139 |
| 141 | plan | M19 | cards/141-remote-server-handlers.md | 6b | server/index.ts query/command handlers -> remote-server | mid | 140, 078 |
| 142 | plan | M18 | cards/142-remote-serve-spa.md | 6b | serve React built `out/remote` bundle unchanged | mid | 140 |
| 143 | hold | M7 | cards/143-output-broadcast.md | 6c | infra/state.ts broadcast + output windows (waits for crates/stage plan) | lead | 121 |
| 144 | done | M3 | cards/144-content-types.md | 1g | types.ts Slide, Section, DeckItem(Kind), Presentation, PresentationSummary -> core::content | small | - |
| 145 | done | M3 | cards/145-song-types.md | 1g | types.ts SongMeta, Song, SongSummary -> core::content | small | 144 |
| 146 | done | M10 | cards/146-timer-adjust.md | 1c | timers.ts nudgeTimer, setTimerDurationMs, setTimerTargetTime -> core::timers | small | 016 |
| 150 | done | M5 | cards/150-service-types.md | 1g | types.ts ServiceItem, ServiceItemKind, ServicePlaylist, summaries -> core::service | small | 151, 152 |
| 151 | done | M5 | cards/151-media-types.md | 1g | types.ts MediaKind, MediaRecord, MediaItem, library/progress types -> core::media | small | - |
| 152 | done | M4 | cards/152-bible-types.md | 1g | types.ts BibleVerse, translation, book, lookup types -> core::bible | small | - |
| 153 | todo | M19 | cards/153-remote-countdown.md | 1h | remote-model.ts countdown list/remaining/text, reorder -> core::remote_model | small | 034, 030 |
| 154 | todo | M33 | cards/154-recovery-snapshot.md | 1h | reliability.ts buildRecoverySnapshot -> core::recovery | small | - |
| 156 | plan | M19 | cards/156-remote-deck-label.md | 1h | remote-model.ts formatRemoteDeckLabel + RemoteDeckSnapshot kind (React added 2026-12-19 16:43, after card 034) -> core::remote_model | small | 034 |
| 155 | done | M0 | cards/155-error-code-ffmpeg.md | 1g | types.ts AppErrorCode FFMPEG_FAILED -> core::error (serde name of MediaFailed) | small | 035 |
| 157 | todo | M11 | cards/157-font-discovery.md | 2d | infra/fonts.ts reg query / font folders, listFontCatalog cache -> infra::fonts | small | 046 |
| 158 | todo | M15 | cards/158-search-record-fields.md | 3j | services/search.ts IndexedRecord, extractSong/PresentationSearchFields -> core::search (pure) | small | 078 |
| 159 | todo | M15 | cards/159-search-index-rebuild.md | 3j | services/search.ts schema, record writes, read from disk, rebuildSearchIndex -> services::search | small | 158, 050 |
| 160 | todo | M15 | cards/160-search-index-sync.md | 3j | services/search.ts syncSearchIndex, upsertSong/PresentationInIndex, removeSearchItem -> services::search | small | 159 |
| 161 | todo | M15 | cards/161-search-index-query.md | 3j | services/search.ts querySearchIndex, searchRemoteSongs -> services::search | small | 160 |
| 162 | todo | M3 | cards/162-library-io-types.md | 1g | types.ts song/presentation inputs, list results, template/layout list results, backup types -> core::library_types | small | - |
