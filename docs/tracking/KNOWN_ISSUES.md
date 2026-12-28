# KNOWN_ISSUES.md

Problems found in the app and not fixed yet. Delete an entry when its fix is checked in the real window.

"Seen" means tested in the real window; "from code" means read in the source, not tested.

I3, I4, I6, I8, I9, I10 and I11 were fixed and checked in the real window on 2026-12-25
([PLAN-known-issues.md](../wire/PLAN-known-issues.md)). I5, I7, I12 to I23 and I25 to I27 were checked by the user
from 2026-12-26 to 2026-12-28.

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

### I31. An audio item of the Service Plan stops the live video

- **Seen** by the user 2026-12-28 while checking M32a.
- **Steps**: present a video of the Service Plan, then start or pause an audio item of the same plan.
- **Expected**: the sound starts or pauses; the video goes on, and the center panel stays the video player.
- **Actual**: the video stops, the center panel changes to the slides, and the Output shows the last slide that was live.
- **Cause** (from code): `select_service_item` (`state/control/service_plan.rs`) makes every clicked row the selected item, and a
  selected item other than the live video stops the video. One click is enough, and a note, a countdown or an image does the
  same. The last slide comes back because it stays in the output state behind the video.
- React does the same (`selectServiceItem` in `control-store.ts`), so the fix is a difference from React.
- **Until then**: start or pause the sound from the Media tab. That way does not stop the video (from code).

## Not built yet

The M0.1 and M0.2 manual checks were removed from [TEST_CASES.md](TEST_CASES.md) on 2026-12-24 (user decision) because of I2, I4, I5 and the missing dev harness. The live preview now does the harness's work (2026-12-26).
