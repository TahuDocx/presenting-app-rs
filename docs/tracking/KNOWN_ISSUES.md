# KNOWN_ISSUES.md

Problems found in the app and not fixed yet. Delete an entry when its fix is checked in the real window.

"Seen" means tested in the real window; "from code" means read in the source, not tested.

I3, I4, I6, I8, I9, I10 and I11 were fixed and checked in the real window on 2026-12-25
([PLAN-known-issues.md](../wire/PLAN-known-issues.md)). I5, I7, I12 to I23 and I25 to I27 were checked by the user
from 2026-12-26 to 2026-12-28, I31 on 2026-12-29.

## App

### I2. The keyboard does not reach menus and lists

- **Fixed** 2026-12-25: Tab now reaches buttons, toggles, checkboxes, chips, number fields, sliders, tabs, selects, the menu bar, the preview tiles and dialogs, with a focus ring. Enter and Space press, arrow keys change values and tabs, a dialog keeps the focus, and Escape closes it.
- **Fixed** 2026-12-26 (step 3), checked by the user: arrow keys in menus, submenus and select lists; Tab to the
  songs, slides, service plan, decks, media and Bible lists, the splitters and the window buttons.
- **Still missing** (from code): Tab to the names in the side lists (All Songs, Recent, playlists), the template cards,
  the timer rows and the layers of the Edit mode; typing a letter to jump to a row of a menu or select list.
- **Useful for**: operating the app without a mouse; [PRODUCT.md](../specs/PRODUCT.md) requires it. No Phase 1 manual check tests it.

### I28. A thread of the AMD graphics driver sometimes uses a whole processor core

- **Seen** 2026-12-27 on the maintainer's PC: after the first click, a thread started by `amdxc64.dll` often runs at 100 %
  while the app does nothing. In other runs it does not happen.
- The last commit before step 12 does it too, with only the Control window. With Slint's software drawing
  (`SLINT_BACKEND=winit-skia-software`) the app uses 1 %.
- **Not known**: the exact cause, and whether another driver version or OpenGL drawing avoids it.

### I29. Once, the app started without showing a window

- **Seen** once, 2026-12-28, in a scripted start on a new, empty data folder: no window after 20 seconds, then the script
  ended the app.
- **Found**: `app.log` and `settings.machine.json.tmp` had 0 bytes, so it stopped at its first file writes. Windows has no
  crash report. Six more starts on new folders each took 0.8 seconds.
- **Not known**: the cause. If it happens again, look at what the main thread waits for before ending the app.

### I30. Stage mode: Ctrl+Z can stay in a text field

- **From code** 2026-12-28, not tested: type in a text field of the inspector, click one of its buttons (for example an
  align button), press Ctrl+Z.
- **Expected**: the click on the button is undone, as in React, where the button takes the keyboard.
- **Probably**: the text field keeps the keyboard, so Ctrl+Z only undoes typing. A click on the canvas or on a palette row
  gives the keyboard back; Undo in the Edit menu does not depend on it.

### I32. No fade between a service video and other items

- **Seen** by the user 2026-12-29: a change from a video to any other item, or back, has no fade.
- **Steps**: open the Output window, present a video of the Service Plan, then double-click a song; then the video again.
- **Expected**: both changes fade, as they do between two slides.
- **Actual**: the video disappears at once and only the song's text fades in over black; the video covers the song at once.
- **Cause** (from code): the renderer (`crates/stage/src/renderer.rs`) draws the video without a fade, and `ServiceVideo::follow`
  drops its last picture as soon as the video is no longer live. Its sound stops at once too.
- React has no fade here either (`OutputVideoLayer` in `OutputView.tsx`), so a fix is a difference from React.

### I33. A double click can count as one click

- **Seen** 2026-12-29 in one of three scripted runs: the first double click on a video and the first one on a song only selected the
  item. Later double clicks in the same run, and all in the other two runs, presented it.
- **Probably**: Slint counts two clicks as a double click only within 500 ms, by the time it handles them. When the first click takes
  longer than that, the second one starts a new count. Not measured yet.

## Not built yet

The M0.1 and M0.2 manual checks were removed from [TEST_CASES.md](TEST_CASES.md) on 2026-12-24 (user decision) because of I2, I4, I5 and the missing dev harness. The live preview now does the harness's work (2026-12-26).
