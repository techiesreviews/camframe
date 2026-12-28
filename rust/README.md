# CamFrame Rust

The Rust app's Phosphor icon assets use the MIT license; their copyright notice and the complete
terms are in the included LICENSE.txt (downloads) and the repository [LICENSE](https://github.com/techiesreviews/camframe/blob/dev/LICENSE). The older Electron icons retain their own notice.

CamFrame rebuilt in Rust with GPUI: the floating camera bubble, for Windows (`camframe-rust.exe`)
and macOS (`CamFrame Rust.app`, beta until a person has tried it). This is the current CamFrame. Electron 0.9.0 is retired
and stays as the comparison for our checks ([ADR 0053](../docs/adr/0053-retire-electron.md)).

- **Runs beside CamFrame 0.9.0.** It keeps its own Preferences in a "CamFrame Rust" folder next to
  0.9.0's "CamFrame" folder (`%APPDATA%` on Windows, `~/Library/Application Support` on macOS). On
  its first start with no Rust file it copies a valid 0.9.0 Preferences file once. It leaves the original and its backup alone.
  The copy keeps the camera border. New installs start without one. Settings from an earlier Rust test
  build reset the border once (ADR 0043, ADR 0054).
- **Unsigned downloads, released beside 0.9.0.** Each version is a GitHub release named
  `rust-v<version>` (ADR 0046); nothing updates itself. The macOS app carries only the ad-hoc signature Apple Silicon needs to start a program.

## What works now

- The camera in a see-through bubble, in the same four shapes, sizes, border and
  window layout as 0.9.0 (84 px of room above the camera for the toolbar, 18 px on the other
  sides). Drag the camera to move it; the place is saved.
  When changes cannot be saved, every Settings tab says why until a save works.
- Hover the bubble: the toolbar and four corner handles appear. The six buttons are Quit, Full
  screen, Shape, Camera framing, Prompter link and Settings. Shape steps through Circle, Rounded
  square, Portrait and Landscape, keeping the centre. Drag a corner handle to resize.
- Clicks pass through the empty corners around the circle, the room around the toolbar and every
  other empty part of the window (allowed improvement 1). Only the camera shape, the toolbar and
  the handles take clicks.
- Camera messages in the bubble, in 0.9.0's words: "Starting camera.", or why the camera cannot
  start (blocked, busy, or none found). The moving test picture appears only with
  `--demo-pattern`.
- The tray (menu bar on macOS): controls, Help & onboarding, Show camera, Scenes with the active
  Scene marked, and Quit. Windows double-click opens the controls.
- One CamFrame at a time (ADR 0050): starting it again shows the running camera, also when it was
  hidden, and the new copy ends. A copy with its own `--settings-dir` runs beside it.

Part 2 adds inline Camera and Style controls: camera selection with a default fallback and device
rescans, 480p through 2160p quality requests, Mirror, Always on top, the frame width, Glow with
custom hex colour and presets, and Progressive blur. Changes to quality settle for 200 ms before
the capture thread applies them; a refused format restores the previous format. The crosshair
button switches to framing: drag to pan, scroll to zoom, double-click to reset, Escape to leave.
One thread reads camera frames as they arrive and a second decodes only the newest one, so frames
never wait in the camera driver while a slow frame is decoded (that wait can make the picture
late, so the microphone seems early). A clap test showed that lag. The fix ships in 0.1.1 and Lex
judged it by eye; a measured repeat clap test is still to come (see
`docs/experiments/2026-12-03-picture-lags-behind-the-sound.md`). Blur works on a small shaped copy
of that frame.
The sliders also take arrow, Home and End keys. The custom colour field takes native text input,
including IME composition, and applies on Enter.

Part 3 adds Full screen without reopening the camera, return to Compact, animated moves,
display-change recovery, global shortcuts and the expanded tray menu. Shortcut registration
failures appear in Camera settings. The old Shape click checks follow the expanded toolbar.

The Scenes tab includes starter Scenes, apply, Save look and Replace, autosave with 10-second Undo,
delete with 6-second Undo, rename, reorder, list/grid and import/export. Its miniatures use the
same display-opening rules as applying a Scene. Keyboard controls include arrows, Enter, F2,
Delete, Ctrl/Cmd+Z and Escape; Alt+arrows reorder. Global Ctrl/Cmd+Shift+P cycles Scenes, and 1–6
apply by number. The other global shortcuts remain C (controls), H (show/hide), F (Full screen).

Prompter link implements API 2 on 127.0.0.1:47833, off by default, from its toolbar button. Status,
view cues, layout Scene saves and small-size changes use the same Scene and geometry rules as the
controls. Host/Origin checks and the restricted `Origin: null` responses follow 0.9.0. Only one of
the two CamFrame apps can use that port at a time.

The Help guide has four tips and progress, Back, Skip and Done, and no ghost mouse. Skip/Done is remembered, and Back returns to the previous tip,
and Help reopens it. Native reduced-motion and high-contrast settings are checked while running.
Controls expose names, states and focus to screen readers; Scene changes have a live announcement.
NVDA and VoiceOver still require a human check.

### Keyboard

Every control works without a mouse. Tab and Shift+Tab walk through the controls, also when the
toolbar is hidden, and Enter or Space presses the focused one.

| Where | Keys | What happens |
| --- | --- | --- |
| Compact | Arrows | Move the Overlay 10 pixels, or 50 with Shift |
| Compact | `+` (or `=`) and `-` | Make the Overlay 10 pixels larger or smaller |
| Camera framing | Arrows | Pan the camera picture, in larger steps with Shift |
| Camera framing | `+` and `-`, `0` | Zoom in and out, and reset the framing |
| Settings | Arrows, Home, End | Change the focused slider |
| Scenes | Arrows, Enter or Space | Pick a Scene and apply it |
| Scenes | Alt+arrows, F2, Delete, Ctrl/Cmd+Z | Reorder, rename, delete, and undo the delete |
| Settings lists | Enter or Space, arrows, Enter | Open the list, choose, and pick the option |
| Settings switches | Space or Enter | Turn the option on or off |
| Guide | Tab, Enter | Walk through Back, Next and Skip, and press one. Escape ends the guide |
| Anywhere | Escape | Close the innermost open layer. Full screen closes last |
| Any app | Ctrl/Cmd+Shift with C, H, F, P or 1 to 6 | Controls, show or hide, Full screen, next Scene, a Scene by number |

Full screen has no move or resize keys. Opening settings with the keyboard puts focus on the Camera
tab, and closing them puts it back on the control that opened them.

The guide opens only from "Help &
onboarding" in the tray menu. It has no shortcut of its own.

Screen readers hear one short message for a new position, size, zoom or framing, for Full screen on
and off, for showing the camera again, and for camera, Prompter and Scene changes. While a key is
held down, only the last value is read. Hiding the camera is not announced, because the message
lives in the window that disappears (ADR 0049).

CI produces a Windows per-user NSIS installer and a single-file Portable executable, and Mac DMG
and ZIP downloads for both ARM and Intel, with a separate identity from 0.9.0. Installation and
uninstallation do not remove 0.9.0 or either settings folder. These test builds publish nothing; a
`rust-v<version>` tag runs the same jobs and publishes their installers as a release. Rust leaves any old login entry alone.

Real camera quality, hot-plug recovery and effect appearance still need Windows and Mac hardware
checks; Linux tests exercise the portable rules and drawing inputs. Decoding and resampling run
on the decode thread, so 2160p smoothness and full-app size/startup/memory claims need real-camera
measurements. Electron's camera ids are origin-specific; a copied selection falls back to a
matching camera label, then the default if that is unavailable or ambiguous. Rust selections use
the native device's stable id afterwards.

## Layout

- `core/`: everything that does not touch a window: Preferences (read, cleaned and written exactly
  like 0.9.0's `preferences.json`), shapes and window geometry, framing, Scenes, the pointer rules.
  Its tests run on any machine (`kit rust`).
- `app/`: the GPUI app: the bubble (`overlay.rs`), the camera (`camera.rs`), the tray, Preferences
  on disk, and the Windows and macOS window fixes (`win32_overlay.rs`, `mac_overlay.rs`).
- `scripts/verify-windows.ps1`, `scripts/verify-macos.swift`: real-desktop checks the CI jobs run.
- `scripts/verify-macos-retry.sh`: repeats the Mac check when the late Full screen toolbar (KG-21 in
  `docs/known-gaps.md`) is its only failure, at most three tries.

## Checks

- `scripts/agents/kit rust` runs the tests and Clippy (Linux covers `core/` and the portable app
  code).
- `.github/workflows/rust-windows.yml` and `rust-macos.yml` build, test and check the app on real
  Windows and macOS desktops. A magenta window sits behind the bubble and the checks read real
  screen pixels: everything around each shape is see-through, hovering shows the toolbar and
  handles, the empty corner and the room beside the toolbar let clicks through, real clicks on the Shape button switch the shape
  with the centre kept, the last shape is saved in the app's own Preferences file, and on macOS
  the bubble stays visible with another app active and moves when dragged. They upload unsigned builds. Windows also downloads the 0.9.0 Portable app
  to compare size, start time and memory.
- Command-line options for the checks: `--demo-pattern` (a moving test picture instead of the
  camera, and the 1 to 4 keys switch shapes), `--position x,y` (open there and never save the
  place), `--metrics-file path` and `--settings-dir path`.

## macOS first start

From the GitHub release, download `CamFrame-Rust-<version>-macOS-arm64-beta.dmg` (Apple Silicon)
or the `x64` one (Intel), open it and drag `CamFrame Rust.app` to Applications. From a macOS CI
run, download `camframe-rust-macos-arm64-beta`, unzip it and the zip inside it instead.

- The app is not signed with an Apple Developer ID or notarized, so macOS blocks it the first
  time. Double-click it and press **Done**, then open System Settings → Privacy & Security, press
  **Open Anyway** next to "CamFrame Rust" and confirm. On macOS 14 or older, right-click the app
  and choose **Open**.
- macOS asks once for camera access. Until you answer, the bubble says "Starting camera.".

## Why transparency works in GPUI

**Windows.** GPUI's `WindowKind::PopUp` created the window with `WS_OVERLAPPED`, so Windows 11 drew
a rounded border and shadow, and its transparent background mode painted an opaque black backdrop.
`app/src/win32_overlay.rs` fixes both right after the window is created: `WS_POPUP`, no DWM
non-client rendering, corner rounding, border colour or system backdrop, and
`SetWindowCompositionAttribute` reset to `ACCENT_DISABLED`, while GPUI's DirectComposition swap
chain keeps clearing to transparent. Every shape is clipped per pixel on the GPU, so no window
region is needed and everything outside the shape stays see-through. Click-through switches the
window's `WS_EX_TRANSPARENT` style on and off as the pointer moves over empty or drawn parts.

**macOS.** GPUI makes a pop-up an `NSPanel` with the titled style, so macOS keeps a shadow and a
hidden title-bar area. `app/src/mac_overlay.rs` makes it borderless and non-activating, without a
shadow, clear, visible when another app is active, at the pop-up level and on every Space.
Click-through uses `setIgnoresMouseEvents`. The macOS backend ignores GPUI's drag areas, so a left
mouse-down on the camera starts a native window drag.

## 0.9.0 parity checks

The native verifiers now exercise the Full screen toolbar button, all four display corners,
Escape back to Compact and a real corner resize. Native window changes explicitly synchronize
GPUI's viewport: synchronous native resize callbacks cannot re-enter a window already in use.
On macOS the window also draws itself again 40, 150 and 500 ms after a move ends, because a
frame drawn just before a resize has stayed on screen in CI.
Settings keep 0.9.0's 240 px maximum width, three tabs, selects, switches and sliders, and scroll
inside the current native window. They do not enlarge the window.

Full screen animates the native bounds and camera surface together for 280 ms. Camera offsets,
size and corners change continuously; the surface follows 0.9.0's CSS easing, while the window
keeps its original cubic curve. Reduced motion skips both geometry animations. The camera has
no additional high-contrast outline; its frame is controlled by the Frame setting.

`kit parity <output> <native captures>` captures the unchanged 0.9.0 Electron source beside the
Rust app on each CI desktop. It extracts the resolved `v0.9.0` tag into a temporary folder, so
the baseline stays fixed. The test-only `--demo-pattern --settings-panel` values are `camera`,
`style`, `style-glow`, `style-blur`, `scenes`, `scenes-list`, `small-menu` and `large-menu`.
The latter two show the 180 px Portrait and 640 px Landscape toolbar. Native text/icon pixel
checks reject blank selected tabs and missing toolbar icons. Synthetic video sources differ;
this is not proof of physical-camera quality or exact pixel equality across rendering engines.

Downloads include `LICENSE.txt`. The Mac application also includes it in `Contents/Resources`.

### Always on top

Full screen stays above other windows through the exit animation. Changing Always on top
sets the level for Compact. Every start opens the camera on top, in Compact, with its last
size and place. If the display is gone, the camera returns to the primary display. If the computer
reports no display for a moment, the camera stays where it is.

### Scenes in Full screen

A Scene chosen from the tray, a shortcut or Settings changes the look immediately.
Leaving Full screen restores its size and place. A Scene without a place uses the place
from before Full screen. Prompter Scene cues and saves with apply enabled return to Compact.

### Scene cameras

A Scene looks up its camera in the newest device list. If the camera is missing,
CamFrame uses the first available camera with the Scene's quality. If a running camera
disconnects, CamFrame waits for that camera to return (ADR 0051).
