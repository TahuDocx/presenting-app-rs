# KNOWN_ISSUES.md

Problems found in the app and not fixed yet. Delete an entry when its fix is checked in the real window.

"Seen" means tested in the real window; "from code" means read in the source, not tested.

I3, I4, I6, I8, I9, I10 and I11 were fixed and checked in the real window on 2026-12-25
([PLAN-known-issues.md](../wire/PLAN-known-issues.md)).

## Fixed, waits for your check

### I7. Splitters flicker and do not follow the pointer

- **Fixed** 2026-12-25: the pointer is measured from the window. Tested with several moves in one drag, not with a real mouse.
- **Check**: drag all three splitters; the line stays under the pointer. Part of M1-2.

### I12. The window cannot be resized by its edges

- **Fixed** 2026-12-25: the outer 6 px of the window resize it, except when it is maximized. Not tested with a real mouse.
- **Minimum**: 1280 x 500. A window snapped to half the screen becomes 1280 px wide at once and stays on the screen.
- **Check**: snap the window left and right (Win + arrow); drag an edge and a corner, then click the close button and use a scroll bar at the right edge.

### I5. Gallery: the sample Slide Card had no menu

- **Fixed** 2026-12-25, with the other missing samples. The rest was seen in the real window; this right-click was not.
- **Check** (only when you use the gallery): `cargo run -p presenting-app -- --ui-gallery`, right-click the Slide Card.

## App

### I2. The keyboard does not reach menus and lists

- **Fixed** 2026-12-25: Tab now reaches buttons, toggles, checkboxes, chips, number fields, sliders, tabs, selects, the menu bar, the preview tiles and dialogs, with a focus ring. Enter and Space press, arrow keys change values and tabs, a dialog keeps the focus, and Escape closes it.
- **Still missing**: arrow keys inside an open menu or select list; Tab to the rows of lists (songs, slides, service plan, decks, media, verses), the splitters and the minimize, maximize and close buttons.
- **Useful for**: operating the app without a mouse; [PRODUCT.md](../specs/PRODUCT.md) requires it. No Phase 1 manual check tests it.

### I13. A low window hides part of the preview column

- **Seen** 2026-12-25 at 516 px high (a quarter of a 1920 x 1080 screen): the lower part of the preview column is hidden until the bottom bin is made smaller.
- The cut Edit toolbar at 960 px wide no longer applies: the window is at least 1280 px wide (user, 2026-12-25).

### I14. The live preview is not 16:9 when the right panel is wide

- **Seen** 2026-12-26 (user, screenshot).
- **Steps**: drag the splitter of the right panel to make the panel wider.
- **Expected**: the preview keeps 16:9 at every panel width.
- **Actual**: the preview gets wider but not higher (about 436 x 190 px in the screenshot, 2.3:1).
- **Cause** (from code): [preview_panel.slint](../../crates/ui/ui/panels/preview_panel.slint) line 213 limits the
  height to 124-190 px, but the width has no limit. The ratio is wrong when the panel is wider than about 422 px.

### I15. A presented Bible verse does not show its reference

- **Seen** 2026-12-26 (user).
- **Steps**: open the Bible tab, choose a verse, click Present.
- **Expected**: the reference is below the verse, for example "John 3:16 (KJV)", as in the React app (half the verse
  text size, 85 % opacity).
- **Actual**: only the verse text is shown.
- **Cause** (from code): the slide data has the reference, but the live preview does not draw it.
  [preview.rs](../../crates/ui/src/bind/preview.rs) line 97 reads only the text lines, and
  [preview_panel.slint](../../crates/ui/ui/panels/preview_panel.slint) has no field for the reference.
- **Also missing** (from code): the small verse number that React draws before each verse. So the `Superscript` switch
  changes nothing in the live preview or on the slide cards (M4-2).
- **Related**: the planned stage renderer includes both ([PLAN-stage.md](../wire/PLAN-stage.md)).

### I16. Drag and drop does not work anywhere

- **Seen** 2026-12-26 (user).
- **Steps**: drag a song row to the Service Plan, or any other drag in the list below.
- **Expected**, as in the React app:
  - songs, presentations, Bible verses and media cards go into the Service Plan;
  - Service Plan rows and arrangement sections change order;
  - a media card dropped on a slide becomes its background;
  - files from Windows are imported: `.txt` lyrics in Songs, media files in Media.
- **Actual**: nothing happens.
- **Cause** (from code): the window has no drag and drop code, for its own items or for files. The code that changes
  the service order exists (`reorder_service_item`), but no drag calls it.
- **Until fixed**: use `+ Service`, and Move Up / Move Down in the right-click menu.
- **Blocks**: M9.1-2, M3-1, M5-1 (the drop parts). M5-3 can use Move Up / Move Down.

### I17. Dialogs are missing: their buttons and menu items do nothing

- **Seen** 2026-12-26 (user: the unchecked items in [TEST_CASES.md](TEST_CASES.md) are not in the app). The list is
  from code.
- **Expected**: the dialog opens, as in the React app.
- **Actual**: nothing opens.
- **Cause** (from code): the click is saved in the app state, but the window has no dialog that shows it. The wire
  plan left these dialogs out ([PLAN-wire.md](../wire/PLAN-wire.md), "Left out").

| Missing dialog | Opened from | Blocks |
|---|---|---|
| New Song (also imports lyrics) | `+ New Song`, File > New Song, `Ctrl+N` | M9.1-2, M3-1, M3.1-1 |
| Song Properties | right-click a song, Inspector > Metadata | M3.1-1, M6.1-1 (adding tags) |
| Keyboard Shortcuts | Edit > Keyboard Shortcuts… | M6-3 |
| Service note | `+ Note` (does nothing), Edit Note… (always grey) | M5-2, M5-3 |
| New Service Plan, Rename Service Plan | `+` and pencil buttons of the Service Plan | |
| Quick Edit | right-click a song or slide | |
| New Presentation, Quick Slide | Presentations tab, File menu, Slides panel | |
| Settings | File > Settings…, `Ctrl+,` | |
| Backup, Restore | File menu | |
| Wireless Remote | title bar, Window menu | |

The first item of a new library creates the plan "Sunday Service"; that is the only way to get a plan now.

M3-1 also names File > Import Song…. The React app does not have this item either: the text of the test is old.

### I18. Backgrounds, video and fades are not drawn

- **Seen** 2026-12-26 (user: not in the app). Details from code.
- **Expected**: a background image or video shows behind the lyrics; backgrounds fade in and lyrics cross-dissolve; the
  Media preview plays and scrubs the clip.
- **Actual** (from code): the live preview shows a fixed dark gradient for every background and changes without a fade.
  The Media preview shows a colour instead of the picture; its Play button and slider do not control a video.
- **Cause**: the stage renderer is not built ([PLAN-stage.md](../wire/PLAN-stage.md)), and there is no video decoder yet
  ([PLAN-wire.md](../wire/PLAN-wire.md)).
- **Also not drawn** (from code): the picture and the template style on slide cards, pictures on media cards, the logo
  picture (a "LOGO SCREEN" text shows instead), lower-third messages, alerts and props.
- **Blocks**: M6-2, M6-1 (fades, logo picture), M5-4 (video loop), and the playback parts of M5-1.

I19 to I24 come from the comparison of every manual test with the React code on 2026-12-26
([PLAN-parity-audit.md](../wire/PLAN-parity-audit.md)). They are from code; none was tested in the window.

### I19. Output, Stage and Confidence windows do not open

- **Steps**: click Output, Stage or Confidence in the title bar, press F2 to F4, or use the Window menu.
- **Expected**: the window opens on its display and the button shows a lit dot.
- **Actual**: an error toast; no window opens.
- **Cause**: the app has no code for `toggleWindow`, so the call returns "Port not wired: toggleWindow"
  ([app.rs](../../crates/core/src/ports/app.rs) line 42). The windows are Phase 2 work
  ([PLAN-stage.md](../wire/PLAN-stage.md)).
- **Blocks**: M1-3.

### I20. No sound: audio does not play

- **Steps**: right-click an audio item in Media > Play Audio, or present an audio item from the Service Plan.
- **Expected**: the audio plays; it repeats when Loop Playback is on and stops at the end when it is off.
- **Actual**: the item shows LIVE, but there is no sound. Without a loop it stays LIVE, because nothing reports the end.
  The preview pane has no Play button and no slider for audio.
- **Cause**: the app has no audio player. React plays the sound in `ControlRoot.tsx`.
- **Blocks**: M5-4.

### I21. A video in the Service Plan has no player

- **Steps**: click a video item in the Service Plan.
- **Expected**: the Slides panel changes to the video player: play, seek, loop, mute, volume, skip to the next item.
- **Actual**: the Slides panel stays a slide grid. The state changes, but nothing plays.
- **Cause**: React's `VideoPlayerPanel` and `VideoPlaybackHost` have no Rust version.

### I22. Two right-click menus do nothing

- **Text fields** (search, Bible reference, timers): Undo, Redo, Cut, Copy, Paste, Paste as Plain Text and Select All
  close the menu without an action. The keyboard shortcuts are handled by the text field itself.
- **Timer rows**: Start/Pause, Reset, Rename… and the Show/Hide items do nothing.
- **Cause**: the list `ROW_MENUS` in [mod.rs](../../crates/ui/src/bind/mod.rs) has no entry for these two menus.

### I23. Edit mode and Stage mode show sample content

- **Steps**: switch to Edit or Stage; or use Edit Slide, Open in Slide Editor or Edit Template.
- **Expected**: the editor opens the chosen slide, template or stage layout and saves changes.
- **Actual**: the layout is there, but it is not connected to the app: the chosen item is not loaded and nothing is saved.
- **Cause**: [edit_mode.slint](../../crates/ui/ui/panels/edit_mode.slint) and
  [stage_mode.slint](../../crates/ui/ui/panels/stage_mode.slint) have no binding in `crates/ui/src/bind`. These editors
  are Phase 2 work.

### I24. Small parts of the main window are missing

- **Service Plan**: no text and no `+ New Service Plan` button when there is no plan, no text when the plan is empty;
  a row does not show its note; Alt+Up and Alt+Down do not move a row.
- **Slides panel**: no text "Select a song or presentation" when nothing is open.
- **Media**: the line between the cards and the preview pane cannot be dragged to change the width.
- **Title bar**: no "Clicker blocked" / "Clicker ignored" badge when clicker rejection is on.

## Not built yet

- **M0.1 dev harness** for `OutputStage`: part of the stage renderer ([PLAN-stage.md](../wire/PLAN-stage.md)).

The M0.1 and M0.2 manual checks were removed from [TEST_CASES.md](TEST_CASES.md) on 2026-12-24 (user decision) because of I2, I4, I5 and the missing harness.
