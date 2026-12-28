# KNOWN_ISSUES.md

Problems found in the app and not fixed yet. Delete an entry when its fix is checked in the real window.

"Seen" means tested in the real window; "from code" means read in the source, not tested.

I3, I4, I6, I8, I9, I10 and I11 were fixed and checked in the real window on 2026-12-25
([PLAN-known-issues.md](../wire/PLAN-known-issues.md)). I5, I7, I12, I14, I15, I20 and I25 to I27 were checked by the user on
2026-12-26 and 2026-12-27.

## App

### I2. The keyboard does not reach menus and lists

- **Fixed** 2026-12-25: Tab now reaches buttons, toggles, checkboxes, chips, number fields, sliders, tabs, selects, the menu bar, the preview tiles and dialogs, with a focus ring. Enter and Space press, arrow keys change values and tabs, a dialog keeps the focus, and Escape closes it.
- **Fixed** 2026-12-26 (step 3), checked by the user: arrow keys in menus, submenus and select lists; Tab to the
  songs, slides, service plan, decks, media and Bible lists, the splitters and the window buttons.
- **Still missing** (from code): Tab to the names in the side lists (All Songs, Recent, playlists), the template cards
  and the timer rows; typing a letter to jump to a menu row.
- **Useful for**: operating the app without a mouse; [PRODUCT.md](../specs/PRODUCT.md) requires it. No Phase 1 manual check tests it.

### I13. A low window hides part of the preview column

- **Seen** 2026-12-25 at 516 px high (a quarter of a 1920 x 1080 screen): the lower part of the preview column is hidden until the bottom bin is made smaller.
- The cut Edit toolbar at 960 px wide no longer applies: the window is at least 1280 px wide (user, 2026-12-25).

### I16. Arrangement sections cannot be dragged

- **Seen** 2026-12-26 (user).
- **Expected**, as in the React app: a section dragged in Inspector > Arrangement changes the order.
- **Actual**: nothing happens. Planned for step 16 of the fix plan. Every other drag was checked by the user on 2026-12-26.

### I17. Dialogs are missing: their buttons and menu items do nothing

- **Seen** 2026-12-26 (user: the unchecked items in [TEST_CASES.md](TEST_CASES.md) are not in the app). The list is
  from code.
- **Expected**: the dialog opens, as in the React app.
- **Actual**: nothing opens.
- **Cause** (from code): the click is saved in the app state, but the window has no dialog that shows it. The wire
  plan left these dialogs out ([PLAN-wire.md](../wire/PLAN-wire.md), "Left out").

| Missing dialog | Opened from | Blocks |
|---|---|---|
| Quick Edit | right-click a song or slide | |
| New Presentation, Quick Slide | Presentations tab, File menu, Slides panel | |
| Settings | File > Settings…, `Ctrl+,` | |
| Backup, Restore | File menu | |
| Wireless Remote | title bar, Window menu | |


### I18. Template cards do not show their template

- **From code**: the cards in the Templates tab do not show the template's own style. Planned for step 13 of the fix plan.
- Background pictures, videos and fades, and the pictures in Media were part of this entry; they are fixed and were checked
  by the user on 2026-12-26 and 2026-12-27.

I19 to I24 come from the comparison of every manual test with the React code on 2026-12-26
([PLAN-parity-audit.md](../wire/PLAN-parity-audit.md)). They are from code; none was tested in the window.

### I19. Stage and Confidence windows do not open

- **Steps**: click Stage or Confidence in the title bar, press F3 or F4, or use the Window menu.
- **Expected**: the window opens on its display and the button shows a lit dot.
- **Actual**: the message "The Stage window is not built yet."; no window opens. Planned for steps 17 and 18.
- The Output window (F2) was part of this entry; it is built and was checked by the user on 2026-12-28.
- **Blocks**: M1-3.

### I21. A video in the Service Plan has no player

- **Steps**: click a video item in the Service Plan.
- **Expected**: the Slides panel changes to the video player: play, seek, loop, mute, volume, skip to the next item.
- **Actual**: the Slides panel stays a slide grid. The state changes, but nothing plays.
- **Cause**: React's `VideoPlayerPanel` and `VideoPlaybackHost` have no Rust version.

### I22. The right-click menu of timer rows does nothing

- **Actual**: Start/Pause, Reset, Rename… and the Show/Hide items close the menu without an action.
- **Cause**: the list `ROW_MENUS` in [mod.rs](../../crates/ui/src/bind/mod.rs) has no entry for this menu.
- The menu of the text fields was part of this entry; it is fixed and was checked by the user on 2026-12-26.

### I23. Edit mode and Stage mode show sample content

- **Steps**: switch to Edit or Stage; or use Edit Slide, Open in Slide Editor or Edit Template.
- **Expected**: the editor opens the chosen slide, template or stage layout and saves changes.
- **Actual**: the layout is there, but it is not connected to the app: the chosen item is not loaded and nothing is saved.
- **Cause**: [edit_mode.slint](../../crates/ui/ui/panels/edit_mode.slint) and
  [stage_mode.slint](../../crates/ui/ui/panels/stage_mode.slint) have no binding in `crates/ui/src/bind`. These editors
  are Phase 2 work.

### I24. Small parts of the main window are missing

- **Title bar**: no "Clicker blocked" / "Clicker ignored" badge when clicker rejection is on.

### I28. A thread of the AMD graphics driver sometimes uses a whole processor core

- **Seen** 2026-12-27 on the maintainer's PC: after the first click, a thread started by `amdxc64.dll` often runs at 100 %
  while the app does nothing. In other runs it does not happen.
- The last commit before step 12 does it too, with only the Control window. With Slint's software drawing
  (`SLINT_BACKEND=winit-skia-software`) the app uses 1 %.
- **Not known**: the exact cause, and whether another driver version or OpenGL drawing avoids it.

## Not built yet

The M0.1 and M0.2 manual checks were removed from [TEST_CASES.md](TEST_CASES.md) on 2026-12-24 (user decision) because of I2, I4, I5 and the missing dev harness. The live preview now does the harness's work (2026-12-26).
