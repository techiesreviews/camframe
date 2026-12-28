# Verification strategy

CamFrame crosses browser media capture, GPU composition, native transparent windows, input forwarding, OS z-order, global shortcuts, startup registration, file dialogs, and packaging. No single test layer can validate all of it.

## Required layers

1. **Pure automated contracts** — run on every change and platform.
2. **Static UI/source contracts** — guard intentional markup/CSS/code structure, but treat them as weaker than behavior tests.
3. **Renderer smoke checks** — inspect all Overlay states and browser diagnostics.
4. **Electron integration checks** — exercise IPC and window lifecycle in a packaged-like runtime.
5. **Manual OS/hardware checks** — required for camera continuity, transparency/input, z-order, shortcuts, login startup, and installers.
6. **Artifact inspection** — confirm package contents, locale pruning, architecture, and release names. `scripts/package-check.mjs` does this in every Electron build; installing a download stays a manual check.

Every execution gets a dated file under `runs/`; never overwrite the last known result.

## Current automated suite

Commands: `npm test` for the module and static contracts (behavioral through module interfaces with fakes, plus static markup/CSS/wiring and release-version checks) and `npm run test:electron` for the real Electron integration smokes (Windows CI; they also run on a Linux X11/XWayland desktop).

| Coverage area | Tests demonstrate | Important limitation |
| --- | --- | --- |
| Preferences contract | `test/fixtures/preferences/` sanitize, load/migration, and Scene import cases; schema 14 (`prompterSmallSize`, Scene `layout`); Scene snapshot keys | Does not read/write a real Preferences directory |
| Preferences store | `test/preferences-store.test.js` on a real temporary folder (ADR 0039): a cut-off `preferences.json` loads the last good copy and its Scenes; `preferences.json` is only ever renamed into place; a crash while writing it leaves the old file and the copy whole; a failed refresh of the copy still saves; saving while the file is unreadable is refused and leaves both files alone (EACCES/EIO, missing/broken/good spare, ADR 0044); a rename blocked with `EPERM`, `EACCES` or `EBUSY` writes in place and leaves no temporary file, any other rename error throws; an unreadable file loads the copy; a broken file never replaces the copy; a missing file starts fresh; two overlapping saves use separate temporary files; the folder is flushed after a rename on Linux and macOS, not on Windows, and a refused folder flush does not fail the save; a failed save leaves no temporary file, and one it cannot remove never hides the save's result; a blocked rename of the copy keeps the older copy whole; on Linux and macOS a refused rename is reported, never written in place; both files broken start from defaults | The rename blocked by a real Windows antivirus or indexer and a real power cut are not exercised |
| Unreadable Preferences session | JavaScript keeps a session read-only after a primary load error, even when access returns before its first save. Rust mode-000 tests preserve the primary and spare across startup migration markers 0/1, later saves, and restored access. The real Electron smoke captures refused debounce/quit save logs, asserts no native error dialog, restores access before quit, and recovers the original Scene on reopening | Unix permission tests run on Linux/macOS; Windows paths use deterministic JavaScript filesystem mocks |
| Scene library | Save (live position, a seventh new Scene refused with the six kept unchanged, name/ID match still saving over a Scene at six), apply, numbered apply, cycle, delete, reorder, import notices, export format, active-Scene clearing; layout Scene save (no eviction, replace keeps id and order; saving over one from Inline settings makes it a snapshot Scene) and apply (live look kept, planned on the display the Overlay is on or heading to, or nearest its saved point) | No dialogs/filesystem round trip or UI interaction |
| Overlay window geometry | Fake window/screen/clock sequences: placement, centering, Full screen enter/exit and Always on top restore, reduced motion, onboarding reserve in every mode (including the 2026-10-11 regression), moved/position saving, drag, corner resize, pass-through, `showCompact` from Full screen (with and without a Scene position, also during the exit animation), a move during the Full screen exit animation, Prompter link corner spots on several displays | Native BrowserWindow animation, displays, focus, and z-order are not exercised |
| Prompter link | `test/prompter-link.test.js`: off by default, documented port, `127.0.0.1` only, off closes the port (also when turned off in the same tick it was turned on, and on → off → on before the port opens reuses one server), busy port reported, origins (prompter site, localhost pages, `file://` copies and sandboxed frames as `Origin: null`) and hosts (`127.0.0.1`/`localhost`, rebound names refused) through the real server, preflight and Private Network Access, strict cue checks, 404/405/413/415, cue actions for Face full / Face small; API 2 (ADR 0035): numeric sizes, points, margins and `withinRight` checks, Scene and small-size request checks, error codes, saves refused from `Origin: null`; `test/prompter-control.test.js`: the real server, control, Scene library and geometry with a fake window/screen/clock: save the original small layout, save the large one, large → small returns the original size, bottom-right corner and look signature, the older cue shapes do too, through Full screen, a narrow display clamps the large Scene inside the right 30%, a layout Scene keeps a look changed after it was saved, exact cues, the small-size route, six-Scene capacity and name conflicts refused without eviction, both Scenes survive `preferencesFromDocument`; `test/prompter-link-view.test.js`: what the toolbar button and its hidden status description show for off, starting, on and a problem (a switched-off link always reads off, a switched-on one never does); the Electron smoke flips the link from the toolbar button, its only control since ADR 0037, and checks its pressed state, its status description and that the port opens and closes; `kit shots` captures the toolbar button off/on/busy and checks its pressed, link and selected states; `test/prompter-control.test.js` also checks that a `replace` save under another spelling keeps the Scene's id and place and takes the name as sent (ADR 0040) | Chrome's Local Network Access prompt, firewalls and Safari only by hand (W-30, M-12) |
| Bridge contract | `preload.cjs` run against a fake Electron matches every channel and transport; main rejects other senders and invalid arguments; renderer patches cannot change Scenes/onboarding/schema or the Prompter link's small size (`prompterSmallSize`); QA fake completeness | Real IPC only in the Electron smoke |
| Camera session | Fake `mediaDevices`/tracks/videos: constraints (ADR 0028), overconstrained retry, missing-camera fallback, error copy, stale results, reuse, ordered quality changes (collapsed into one switch to the latest choice, skipped at the running or a refused quality, applied before a starting camera is shown, never held back or reached by an old camera's stalled switch), halo video, device scans, QA preview, a camera that drops out or is busy (message, one-second retry of the same device, ended by a switch, quitting or a refused permission), late results of an older start | No real camera, driver, frame, permission, or Chromium pipeline |
| Overlay interaction | Chrome/hide timing, activities holding interactivity, Full screen hotspot and delay, change-only messages | Real pointer forwarding is manual (W-08) |
| Single start | `test/single-instance.test.js`: the first copy shows itself on each new start, an early start is kept, macOS `activate` shows it but not on first launch, the second copy exits without a quit | The macOS event itself is manual (M-13) |
| Single start, Rust | `rust/core/src/single_start.rs` tests: each new start shows the first copy and ends, an early start is kept, a start while the first ends takes over, another program on the old port is not CamFrame. `rust/scripts/verify-windows.ps1` hides the real camera and starts CamFrame again | The macOS reopen event is manual (M-13) |
| Onboarding | Versioning/migration, step copy, reveal timing, shape and framing demos, hand-over, Back/Next restore, Escape order, reduced motion, completion, timer cleanup (fake Overlay port, view, clock) | No automated BrowserWindow focus, tray click, or visual/layout observation |
| Camera framing | Pan direction/mirroring, wheel steps, shared CSS rendering | KG-10 is not yet asserted |
| Toolchain pins | `test/toolchain-pins.test.js`: Electron, Electron Builder, Electron ASAR, Playwright Core and Vite are exact versions in `package.json`, the same in both places of `package-lock.json`, and named alike in the rebuild guide (ADR 0027) | Does not check that the pinned versions are free of advisories (`npm audit`) |
| Release version | `test/release-version.test.js`: `package.json`, both version fields of `package-lock.json`, the docs baseline's Product version and the first row of `product-history.md`'s Release timeline agree, and a dated run named `*-v<version>-*.md` exists, names the version on its `**Version:**` line and is linked from that first row (any one such run is enough, whatever order the files are listed in); in a tag build (`GITHUB_REF` starting `refs/tags/`) the tag must be exactly `v<version>` and there must be exactly one dated `docs/verification/runs/<date>-v<version>-go.md` with the lines `- **Decision:** Go` and `- **Version:** <version>` | The tag check runs only for a `refs/tags/` ref; does not check the release page, and reads only the Decision and Version lines of the dated Go file |
| Rust release | `test/rust-release.test.js` (ADR 0046): the Rust version in `rust/Cargo.toml` matches every written copy (installer and Mac file names, the NSIS display version, the release notes title and the download names in the release notes); Electron's `build-desktop.yml` runs only by hand and only `rust-v*` tags trigger Rust releases; `release-rust.yml` runs only this test (never `npm test`), reuses the Windows and macOS jobs, runs on pull requests that change the release path, and publishes only on a `rust-v` tag push, not marked latest; the six names it publishes are written in `rust/packaging/windows.nsi`, `rust-windows.yml` or `rust-macos.yml` for both Mac architectures, and the build uploads and release downloads use matching artifact names; the first row of `product-history.md`'s "Rust app releases" links a dated `rust-v<version>-*.md` run that names the version; in a `rust-v` tag build the tag must be exactly `rust-v<version>` with exactly one dated `<date>-rust-v<version>-go.md` holding `- **Decision:** Go` and `- **Version:** <version>` | Reads the workflow files as text, not through GitHub; a published name is matched anywhere in the build files, not only in the step that writes it into `dist/`; does not check the release page or the uploaded files; reads only the Decision and Version lines of the Go file |
| Package | `scripts/package-check.mjs` in the manual Electron build workflow: the unpacked app holds exactly the source, English only, the right processor; names, sizes and SHA-256 are on the run page. `test/package-check.test.js` proves on small fake Windows and Mac packages that a changed, missing or extra file, an old version, another processor, an extra language, a missing or wrongly named download and anything but exactly one unpacked app are each named | Checks the unpacked app the installers are made from. It does not open, install or start the `.exe`, `.dmg` or `.zip` |
| UI/wiring contracts | Controls/tabs/copy exist; removed controls absent; CSS variables, clip paths, high contrast, reduced motion; shortcut/tray text; a few `overlay.js` wiring lines | Regex over source; presence is not functionality |

The Electron smoke launches the actual main process with an isolated Preferences directory and Chromium's synthetic camera. It verifies the BrowserWindow/preload/IPC path, onboarding completion, Inline Camera settings, one Camera quality across Full screen, native compact/Full screen bounds, live reduced-motion and forced-color propagation, and the absence of renderer errors. A second smoke turns the Prompter link on from Preferences and drives it over HTTP on `127.0.0.1:47833` (it fails at once when that port is already busy, for example with CamFrame running): status lists the Scenes, `{size:"full"}` reaches the display bounds, `{size:"small",position:"bottom-right"}` puts the camera 40 px from the work-area corner, a Scene cue applies its bounds and makes it active, a placed cue clears the active Scene and saves its position to `preferences.json`, an unknown Scene answers 404, and turning the link off closes the port. A third smoke (ADR 0035) saves "Live small corner" and "Live right large" over HTTP, checks the real window bounds for large then small (the original 288 px, bottom-right, same look signature), quits, checks `preferences.json` (schema 14, small size 288, both Scenes after an unrelated one), relaunches and applies both again, once through the bridge (`applyPreset`) after a look change, to check a layout Scene keeps the live look, draws no toast and sends its name to the hidden announcer. The first two write four PNGs under `qa/electron-smoke/` (`04-prompter-bottom-right.png` is the link's); Windows CI retains them as the `camframe-electron-smoke-windows-x64` artifact. A fifth smoke (ADR 0038, TOOLS-156) starts from a `preferences.json` whose place and a snapshot Scene's place are off every display, and checks the Overlay opens visible with its camera at least half on a work area, stores that place, keeps the Scene's saved place, comes back after it is moved off screen and a `display-removed` event fires, and that the off-screen Scene opens clamped onto the nearest display against its edge, and that bringing the window back with that Scene on camera changes only Preferences, not the Scene (on Linux it runs through X11, because Wayland reports no window positions). A sixth smoke (ADR 0039) starts from a cut-off `preferences.json` and a whole `preferences.last-good.json` holding a Scene, and checks the Overlay opens with that Scene and no onboarding, that the quit save writes a whole `preferences.json` with it, and that the broken file never became the copy. A seventh smoke (TOOLS-295 B1) puts an exact circle Scene on camera, changes the Shape to Wide through the bridge, and checks that the Scene and Preferences saved the place the native window landed on (it keeps the camera's centre, so it moves), and that the Scene opens exactly there again after another Scene (on Linux it runs through X11 too). It does not replace any manual OS/hardware row. Another smoke starts CamFrame a second time in the same folder (ADR 0050): the hidden camera shows, the second copy ends with code 0, and it writes no Preferences file. Another smoke ends Chromium's video capture process, which ends the synthetic camera's track, and checks that the picture goes, the camera message shows and the same camera comes back, and that the only other camera can be chosen while one is gone; it writes `05-camera-lost.png` and `06-camera-back.png`.

Also run:

```bash
for f in src/*.js scripts/*.mjs; do node --check "$f"; done
node --check src/preload.cjs
git diff --check
```

## Manual Windows matrix

Record Windows version/build, GPU, display topology/scaling, camera models/drivers, Electron/app version, packaged vs development mode, observer, and evidence path.

| ID | Check | Expected result |
| --- | --- | --- |
| W-01 | Fresh launch with camera permission undecided | Overlay starts visible/topmost; permission appears; accepting starts video |
| W-02 | Deny permission, then enable desktop camera permission | Helpful blocked state; relaunch/retry works after OS permission change |
| W-03 | One camera, then attach/remove another | Device list updates; unlabeled devices have stable fallback labels |
| W-04 | Saved camera missing on launch | Selection clears and default camera starts |
| W-05 | Camera already used exclusively elsewhere | “already in use” state is visible in the Overlay |
| W-06 | Drag Overlay on each display/scaling factor | Pointer offset remains stable; final position persists after relaunch |
| W-07 | Resize all four corners for all shapes | Aspect ratio holds, opposite corner anchors, limits are 180–640 |
| W-08 | Hover then leave Overlay | Toolbar/handles appear; compact chrome clears without leaving a blocking rectangle |
| W-09 | Click underlying apps around curved/transparent regions | Input behavior matches the documented whole-window interactive state; record any blocked transparent pixels |
| W-10 | Cycle shapes | Circle, Square, Portrait, Wide geometry and clipping match spec |
| W-11 | Frame, Glow, Progressive blur at min/default/max | Effects stay outside surface; no clipping; contextual controls and colors work |
| W-12 | Mirror plus framing drag | Visible horizontal motion follows pointer in both mirror states |
| W-13 | Framing scroll/reset | 5% steps, 100–250%; double-click returns 100%/center only |
| W-14 | Enter/exit Full screen on every display | Correct display bounds, 280 ms transition, no stale compact chrome, compact bounds restore |
| W-15 | Full screen toolbar inactivity/recovery | Hides after ~200 ms; returns in padded hotspot; stays for settings/framing |
| W-16 | Rapid Full screen toggles | Final UI and bounds agree; the track profile is unchanged; no stuck animation |
| W-17 | Multiple cameras including Elgato during W-14/W-16 | Never shows another device, stale/unrelated frame, or black frame; confirm no mode-change constraint application |
| W-18 | Camera quality choices, including unsupported high profiles | Working feed remains stable; a rejected user quality change preserves the current profile |
| W-19 | Save look/rename/reorder/delete up to six Scenes in the Scenes tab | Live position captured; ordering/numbering accurate; at six the slot says Full (ADR 0037) |
| W-20 | Scene apply in compact and Full screen | Compact transition animates; Full screen remains transient; no Scene name appears on the camera (ADR 0036) |
| W-21 | Export/import canonical, bare array, legacy `presets`, invalid JSON, duplicate name/ID, over-capacity | Merge/error behavior matches data contracts; unrelated local Scenes remain |
| W-22 | All global shortcuts, including conflicts | Successful shortcuts work globally; collisions are silent; tray fallback works |
| W-23 | Toggle Always on top and overlap taskbar/other topmost apps | Current `screen-saver` behavior is recorded; controls remain recoverable after focus loss |
| W-24 | Hide via shortcut/tray, then relaunch | Hides during session; relaunch forces visible/topmost |
| W-25 | Retired 2026-11-09 (Start at login removed, ADR 0037). Instead: update a PC where Start at login was on, sign out and in | CamFrame no longer starts at sign-in; the Scenes tab has no Start at login switch |
| W-26 | Tray open/double-click/Scene/show/quit | “Open controls” reveals Inline settings; the Overlay remains the only window |
| W-27 | Quit from toolbar and tray | Camera tracks stop and Preferences are synchronously flushed |
| W-28 | Fresh profile keeps the guide closed until tray Help opens it, Skip/completion, restart, and tray Help | Four coach marks appear above the unchanged six-button Toolbar with four visible progress segments and the target in its hover treatment; opening/closing the guide does not move the Toolbar, Camera, handles, or normal settings on screen; Camera and Scenes open to the matching section only after the coach mark paints; Shape cycles three times and framing demonstrates pan/zoom/reset with a ghost mouse; hover/interaction stops automation and adopts the current state; navigation without takeover restores starting state; reduced motion suppresses demos; framing exits via Crosshair or Escape without dismissing the guide; completion persists; existing profile does not auto-open; Help reopens |
| W-29 | Toggle Windows contrast themes and Animation effects while CamFrame is running; repeat Full screen and visible compact Scene apply (from the tray and a shortcut, with focus in another app) with NVDA | Controls/status remain readable with explicit boundaries, selection, and focus; selected swatch has a check; turning motion off suppresses renderer motion and finishes native bounds immediately at exact final geometry; NVDA state/name announcements remain usable, including the Scene name read from the hidden announcer |
| W-30 | Prompter link (KG-13): turn it on from the toolbar's scroll button (its only control since ADR 0037), open https://prompter.techies.tools in Chrome and Edge, tick its CamFrame box, scroll past `[Face full]`, `[Face small, bottom right]` and `[Face: <Scene>]` lines; repeat from a `file://` copy; turn the link off | Chrome/Edge ask once for local network access, then cues switch the view; no Windows Defender Firewall prompt for the `127.0.0.1` listener; corner spots are right with mixed scaling, a display left of or above the primary one and a side taskbar; off closes the port (the prompter shows not found); the toolbar button shows the state, and a second CamFrame-like listener on 47833 shows the orange dot. API 2 (ADR 0035, KG-14), once a build with it is installed: save "Live small corner" and "Live right large" from the prompter, cue large and then small, and confirm the size, the bottom-right corner and the look are what the camera had before; cue both on a second display and with a side taskbar; cue and save a Scene with the camera captured: no Scene name appears in the capture; drag the camera by hand, cue `[Face full]`, then `[Face small]`, and confirm it returns to the dragged place |
| W-31 | Scenes tab, starters (ADR 0037, KG-16): fresh profile, open the Scenes tab; click Big right, then Small bottom | Two Scenes, Small bottom and Big right; each tile shows the camera where it really lands on this display; clicking puts it on camera and the settings stay open |
| W-32 | Autosave by hand: with Big right on camera, drag the camera, resize a corner, change the shape and the glow | Each change is saved into Big right: its number flashes a green check, Undo shows on it with a line running out for 10 seconds; switching away and back shows the changed Big right |
| W-33 | Undo: change Big right, press Undo (or Ctrl+Z) within 10 seconds; wait 10 seconds after another change | Big right and the camera go back to how they were when Big right went on camera; after 10 seconds Undo is gone |
| W-34 | Delete with Undo: delete a Scene (trash or Delete key), press Undo within 6 seconds; delete again and wait | No confirm dialog; "<name> deleted" with Undo sits in its place; Undo brings it back in the same place; after 6 seconds it is gone and the numbers close up |
| W-35 | List and grid, keyboard: switch views, restart CamFrame; arrows, Enter, F2, Delete, Ctrl+Z, Alt+arrow, Escape; drag a tile onto another | The view is kept after restart; every key does what ADR 0037 says; dragging reorders and the numbered shortcuts follow |
| W-36 | Save look and empty state: delete all Scenes, then save the live look; fill to six | One slot "Save the live look as scene 1" showing the live look; the next slots say "Save look" with the next number; at six it says "Full"; a taken name turns the check into Replace |
| W-37 | Lost window comes back (ADR 0038, KG-17): with CamFrame on a second display, quit, unplug that display (or undock), start CamFrame; with it running, plug the display in, drag the camera there, unplug it again; change the resolution and the scale of the main display | Each time the camera shows at the bottom right of the main display (or stays where it was when it is still at least half visible), at its size; a Scene saved on the unplugged display opens on screen; plugged back in, that Scene opens where it was saved |
| W-38 | One CamFrame at a time (ADR 0050): hide the camera, then start CamFrame again from the Start menu | The camera shows; one tray icon; size, place and Scenes are unchanged |
| W-39 | Pull the camera's cable (or switch off the capture card) while its picture shows, wait, plug it in again; repeat with a second camera connected and with Default camera | The picture goes and "Your camera was disconnected. CamFrame will show it again when it is back." shows at once, and stays until the camera is back; the same camera comes back within a few seconds; the other camera never shows |
| W-40 | Start CamFrame while another app holds the camera, then close that app | The "already in use" message shows, then the picture within a few seconds |

## Manual macOS matrix

Run on both Apple Silicon and Intel artifacts where supported.

| ID | Check | Expected result |
| --- | --- | --- |
| M-01 | Fresh install/launch and camera permission | Camera usage copy is shown; camera starts after consent |
| M-02 | Permission denied | Error and onboarding name System Settings/CamFrame; relaunch/retry works after permission changes |
| M-03 | Overlay/Dock/tray lifecycle | Dock icon stays hidden; tray anchors process; no orphan normal window |
| M-04 | Always on top and spaces/full-screen apps | `floating` level behavior and limitations are recorded |
| M-05 | Drag/resize/multi-display/Retina | Geometry, saved logical coordinates, and hit behavior remain stable |
| M-06 | Full screen/camera continuity | Same checks as W-14–W-18 |
| M-07 | `Cmd` shortcut variants | All documented shortcuts and collision fallback work |
| M-08 | Retired 2026-11-09 (Start at login removed, ADR 0037). Instead: update a Mac where it was on, log out and in | CamFrame no longer opens at login |
| M-09 | DMG/ZIP Gatekeeper behavior | Unsigned warning is expected and documented; app launches after user approval |
| M-10 | Fresh profile keeps the guide closed until tray Help opens it, keyboard focus, Skip/completion, and tray Help | Same contextual behavior as W-28 with VoiceOver announcements |
| M-11 | Toggle Increase contrast and Reduce motion while CamFrame is running; repeat Full screen and visible compact Scene apply (from the tray and a shortcut, with focus in another app) with VoiceOver | Boundaries/selection/focus/status remain distinct; renderer motion stops; native bounds complete immediately at exact final geometry; VoiceOver state/name announcements remain usable, including the Scene name read from the hidden announcer |
| M-12 | Prompter link (KG-13) as W-30 in Chrome, then in Safari | Chrome asks once and cues work; no macOS firewall prompt; record whether Safari reaches `http://127.0.0.1` from the https page (if refused, Chrome or Edge is the supported pairing); corner spots right with the Dock on the side |
| M-13 | One CamFrame at a time (ADR 0050): hide the camera, then open CamFrame again from Finder and from Spotlight | The camera shows; one tray icon; size, place and Scenes are unchanged |

## Renderer visual-state set

Capture at minimum:

- Each compact shape, idle and hovered.
- Camera/Style/Scenes Inline settings.
- Glow and Progressive blur controls at defaults and extrema.
- Framing mode at 100% and 250%.
- Full screen toolbar visible and hidden.
- Camera starting, permission blocked, busy, no devices, and generic error states.
- Scenes tab in list and grid: starters, no Scenes, six Scenes, autosave check with Undo, a deleted Scene with Undo, rename and the save form (`kit shots`).
- Onboarding coach marks 1–4 at default Circle and minimum Wide dimensions, including target alignment and keyboard focus states.
- Reduced-motion and high-contrast modes, including selected controls, keyboard focus, status, the Scene on camera, onboarding progress, and selected effect swatch.

Browser-only QA is useful for markup/CSS, but it does not represent native transparency, media permissions, Electron IPC, or z-order.

## Artifact inspection

For every release candidate, record:

- exact dependency versions and clean `npm ci`;
- tests before packaging;
- artifact filenames, architecture, byte size, and SHA-256;
- ASAR contents limited to `src/**/*` and `package.json`;
- only `en-US.pak` under locales;
- Phosphor font and license files included; removed Controller-only Inter assets absent;
- macOS `NSCameraUsageDescription` present;
- Windows NSIS and portable launch results;
- macOS DMG and ZIP launch results;
- whether signing/notarization is intentionally absent.

## Result vocabulary

- **Pass**: observed outcome met the recorded expectation.
- **Fail**: repeatable mismatch; link issue/experiment and preserve evidence.
- **Inconclusive**: test ran but environment/evidence could not distinguish outcomes.
- **Blocked**: test could not start because a named prerequisite was unavailable.
- **Not run**: no attempt was made. Never convert this to Pass based on source inspection.
