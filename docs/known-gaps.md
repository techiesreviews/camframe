# Known gaps and reconstruction warnings

These are evidence-backed mismatches or risks in the v0.4.3 baseline and current unreleased working tree. They are not automatically authorized fixes. Resolve behavior changes through an issue/ADR and update the reconstruction baseline.

## KG-01 — Native compositor-region helpers were not applied

**Status:** Resolved on 2026-10-11 by ADR 0029 (helpers removed).
**Evidence:** Source inspection and automated tests.

`settings.js` computed shape/effect/toolbar/control regions through `regionsFor()` and `overlayRegionsFor()`, but main never imported them or called `BrowserWindow.setShape()`. They and their tests were deleted. CSS clips the visible camera, and mouse acceptance still toggles for the entire rectangular outer window. When non-interactive, the whole window is click-through; when interactive, transparent pixels inside that outer rectangle may accept/block input.

**Rebuild rule:** reproduce the current whole-window interactivity for exact parity, or make native regions a deliberate new feature with an ADR and cross-platform manual tests.

## KG-02 — The separate Controller was unreachable

**Status:** Resolved in the unreleased working tree by ADR 0025.
**Evidence:** Source inspection and automated removal contracts.

The dormant renderer, BrowserWindow lifecycle, privileged relays/actions, and Controller-only Inter assets were removed. Open-controls entry points continue to show the Overlay and open Inline settings.

`borderColor` remains accepted only for Preferences and Scene compatibility; it does not imply a reachable color control. The unreachable Center action was removed.

## KG-03 — Fullscreen camera continuity needs hardware confirmation

**Status:** Source trigger removed by ADR 0026; manual acceptance remains open in GitHub issue 5. Updated 2026-11-09: Lex ran the ten-step Elgato check on Windows (TOOLS-22) and answered "Pass"; the build he ran is not recorded (`verification/runs/2026-11-09-v0.8.0-go.md`).
**Evidence:** Historical issue, current source inspection, and automated stable-profile contracts.

Dynamic `applyConstraints()` switching was reported to show stale, black, or wrong camera frames on Windows with multiple devices including Elgato hardware. A local canvas-held-frame workaround passed an automated race test but still failed manual testing and was never committed.

The unreleased implementation now has one Camera quality and never applies track constraints because Full screen state changed. This removes the observed renegotiation trigger, but Windows multiple-device/Elgato verification is still required before closing issue 5.

The 2026-11-09 review (TOOLS-22) found two remaining paths that switched the live camera mode needlessly or late, both fixed: every queued Camera quality change re-applied the latest quality, so a burst of changes (Inline settings or Scene applies) switched the camera mode once per change, even when it ended on the quality already running; and a Camera quality chosen while the camera was starting was dropped, so the camera stayed at the old quality. Applying a Scene saved with a different Camera quality still switches the live camera mode once, which is the hardware-risky step this gap tracks. See `verification/runs/2026-11-09-camera-quality-switch-once.md`.

See `experiments/2026-08-12-fullscreen-capture-renegotiation.md`.

## KG-04 — Platform-specific permission copy lacks manual macOS evidence

**Status:** Source mismatch resolved; packaged macOS evidence tracked by GitHub issue 21 (`ready-for-human`).
**Evidence:** Automated copy contract and source inspection; no macOS permission-denial observation.

`NotAllowedError` uses platform-specific recovery copy from `cameraErrorMessage()` in `camera-session.js`: Windows names Windows Settings and desktop-app camera permission; macOS names System Settings and CamFrame camera permission. Manual permission-denial checks have not been recorded on macOS, so wording accuracy and the complete recovery path remain unverified there.

## KG-05 — Electron automation is Windows-scoped and not comprehensive

**Status:** Core integration seam added; expansion remains tracked by GitHub issue 22 (`ready-for-agent`).
**Evidence:** `npm run test:electron`, CI workflow inspection, and retained smoke screenshots.

The 155 module and static tests (136 behavioral through module interfaces with fakes, 19 static markup/CSS/wiring checks) remain, plus a Windows-scoped Playwright Electron smoke that creates the real BrowserWindow, crosses the preload/IPC boundary, uses Chromium's synthetic camera, completes onboarding, opens Camera settings, changes Camera quality, enters/exits Full screen without changing the track profile, emulates reduced motion/forced colors, checks native bounds, and captures three screenshots.

The integration smoke does not prove real camera/driver behavior, native pointer pass-through, global shortcuts, OS accessibility settings/assistive technology, native dialogs, Start at login, installers, or macOS behavior. Use the manual matrix and do not interpret “155 unit + 1 Electron passing” as full application verification. The smoke also runs on a Linux X11/XWayland desktop session (2026-10-11 run), but that is not part of CI.

Since TOOLS-33 every Electron build is compared with its source by `scripts/package-check.mjs` (files, languages, processor, names, SHA-256). Nothing installs or starts a finished download yet.

## KG-06 — Renderer visual coverage remains incomplete

**Status:** Current-source Windows packaging/inspection and three Electron screenshots pass; final v0.5.0 CI packaging and broader state coverage remain tracked with KG-05 by GitHub issue 22 (`ready-for-agent`).
**Evidence:** `verification/runs/2026-08-29-v0.5.0-release-candidate.md` and CI smoke artifacts.

The current source packaged successfully as Windows unpacked, NSIS, and portable outputs immediately before the v0.5.0 metadata bump; ASAR, locales, assets, hashes, signatures, unpacked launch, and portable launch were inspected. The Electron smoke captures onboarding Camera, Inline Camera settings, and Full screen high contrast. T3's renderer snapshot/resize/recording endpoints still fail, final v0.5.0 CI packaging is pending, and the complete visual-state set is not yet automated or retained across every platform.

## KG-07 — `latest` dependency declarations weakened future reproducibility

**Status:** Resolved in the unreleased working tree by ADR 0027.
**Evidence:** Package/lockfile inspection, isolated clean dependency resolution, and packaging verification; final CI install pending.

Electron, Electron Builder, Playwright Core, and Vite are exact direct dependencies. This prevents lockfile regeneration from silently crossing versions and selects Electron Builder 26.18.1 (newer than the 26.15.5 fix; 26.17.0 until 2026-11-16) instead of npm's broken 26.15.3, which `latest` resolved to until npm moved it (it is 26.18.0 on 2026-11-16). Continue recording exact resolved versions in every release verification run.

## KG-08 — Global shortcut failures are silent

**Status:** Accepted consequence in ADR 0007, not surfaced in UI.
**Evidence:** Source inspection and ADR.

Return values from `globalShortcut.register()` are ignored. Conflicts produce no warning; users must fall back to the tray. Numbered Scene shortcuts and presentation shortcuts need manual collision checks.

## KG-09 — Import format/version metadata is written but not enforced

**Status:** Compatibility behavior, validation risk.
**Evidence:** Source inspection.

Exports identify `camframe-scenes` version 1, but imports accept any object with `scenes`/`presets` or any array. Future format evolution needs an ADR/migration plan before strict validation changes existing imports.

## KG-10 — Mirrored off-center framing uncovers part of the Camera surface

**Status:** Unresolved defect found during the GPUI port experiment; not yet observed manually.
**Evidence:** Source inspection of `applyCameraFraming()` in `src/overlay.js` plus the CSS transform math; reproduced by `camera::tests::mirrored_off_center_framing_uncovers_the_surface_like_css` in `gpui/`.

The video uses `transform: scaleX(-1) scale(z)` with `transform-origin` at `cameraPosition`. On the horizontal axis, a surface of width `W` with origin `Ox` maps the element to `[Ox − z(W − Ox), Ox + z·Ox]`. This covers `[0, W]` only when `W/(1+z) ≤ Ox ≤ zW/(1+z)`. At 100% zoom that interval is exactly 50%, so with Mirror camera on, any horizontal pan at 100% zoom exposes the `#18181b` surface background along one edge. Unmirrored framing always covers the surface for `z ≥ 1`. A fix should constrain or reinterpret the horizontal origin while mirrored; it needs an ADR because it changes persisted Scene framing semantics.

On the Electron side the transform is now produced only by `cameraFramingStyles()` in `src/camera-framing.js` (formerly `applyCameraFraming()`), so a fix lands in one place.

## KG-11 — Main can make the Overlay click-through without telling the renderer

**Status:** Unverified risk.
**Evidence:** Source inspection.

The renderer sends `overlay:interactive` only when its derived interactivity changes. Main can also set interactivity itself: hiding the Overlay makes it click-through, and Full screen, Open controls, Help, and drag/resize starts make it interactive. If main makes a hidden Overlay click-through while the renderer still believes it is interactive, and the Overlay is shown again from the tray checkbox or `Ctrl/Cmd+Shift+H` without the pointer leaving and re-entering, the renderer will not resend `true`. Hiding normally blurs the window, which already hides the chrome, so this is unlikely. A fix would make main report its forced changes back, or have the renderer resend on show.

## KG-12 — Escape leaves framing but the framing demo keeps running

**Status:** Open defect, preserved by the 2026-10-11 refactor.
**Evidence:** Automated real-Electron trace (`docs/verification/runs/2026-10-11-deep-modules-electron-44-7.md`) on the baseline and refactored source.

During the Onboarding framing step, `Escape` turns framing mode off and keeps the tour open (ADR 0021), but unlike clicking Crosshair it does not hand the demo over. The demo keeps panning and zooming the camera with framing mode off until the user changes steps or closes the tour, which restores the framing from before the demo. The fix is one call (`takeOver('framing')` in the tour's `escape()`), but it changes what Escape keeps, so it needs product confirmation.

## KG-13 — The Prompter link lacks manual Windows and macOS evidence

**Status:** Open verification gap, 2026-10-30; updated 2026-10-31 (the preview origin, ADR 0033), 2026-11-06 (Lex's six-step hand check on his streaming PC, reported OK as a whole, "All works"; per-step observations not given, so Inconclusive: `docs/verification/runs/2026-11-06-v0.7.0-go.md`; every open item below stays open) and 2026-11-08 (the preview address removed, ADR 0033 note).
**Evidence:** Automated: unit tests (server, origins, host, cue checks, placement on several displays) and real-Electron cue runs on Linux (`docs/verification/runs/2026-10-30-prompter-link.md`, `2026-10-30-prompter-link-review.md`, `2026-10-30-prompter-link-toolbar.md`; the preview origin, now removed, in `2026-10-31-prompter-link-preview-origin.md` (unit tests only) and `2026-11-08-prompter-preview-origin-removed.md`). Lex reported on 2026-10-30 that the link works on Lex's Windows PC (browser, prompts and display layout not recorded); not yet observed on macOS.

Still to confirm by hand: Chrome's one-time Local Network Access prompt when https://prompter.techies.tools first reaches `127.0.0.1:47833`; whether the Windows Defender Firewall or macOS firewall prompts for a `127.0.0.1`-only listener (not expected); Safari reaching `http://127.0.0.1` from an https page (may be refused, so Chrome or Edge is the supported pairing); corner placement with mixed display scaling, a display left of or above the primary one, and a taskbar or Dock on the side. Lex decided on 2026-11-04 not to run the preview step of 0.6.1 ("ignore the preview, and remove it in a future issue"); the preview address was removed from the Prompter link on 2026-11-08 (ADR 0033 note), so the preview step no longer exists. These are the manual rows W-30 and M-12 in `docs/verification/README.md`.

## KG-14 — Prompter link API 2: deployment and edge cases

**Status:** Open, 2026-11-04 (ADR 0035); updated 2026-11-06 (ships in 0.7.0; the hand check is Inconclusive).
**Evidence:** Automated: unit tests (cue, Scene and small-size checks; `planCompactLayout` on several displays; the whole large → small → relaunch flow through the real HTTP server with fake Electron pieces in `test/prompter-control.test.js`) and one real-Electron run on Linux (`docs/verification/runs/2026-11-04-prompter-layout-scenes.md`). Ships in 0.7.0 (the build Lex tried said 0.6.1 and no 0.7.0 file had been opened before the tag); Lex reported the six-step W-30 API 2 hand check on the PC he streams from as OK as a whole on 2026-11-06 ("All works"; result Inconclusive; step 4, whether a Scene name stays off the stream picture, is unknown; per-step observations, the optional second screen and side taskbar unknown; his separate retest of the silent Scene names on that PC reported "All is ok"; W-29 (a screen reader reads the Scene name), signing and notarization M-11 and M-12 are Not run and not accepted by name; the Mac file launches, the Windows installer launch and the package inspection are Not run and accepted by Lex's "yes"; `docs/verification/runs/2026-11-06-v0.7.0-go.md`).

- Resizing the Overlay by hand sets the small size, also while a large layout is showing (holding a corner still does not). Then a later `"small"` and "Live small corner" restore that hand-picked size. The prompter can check `smallSize` in the status and reset it with `POST /camframe/small-size`.
- Importing past six still skips new names (KG-09 area). Saving a seventh Scene is refused everywhere since 2026-11-21 (TOOLS-295 B3): from Inline settings the save tile already shows Full, and a save that reaches the Scene library anyway (sent before a Prompter link save filled the last slot) stores nothing and is only announced to screen readers. In that rare case the name typed into the save form is gone and focus does not move to any Scene (accepted, TOOLS-295 B3 review).
- Saving over a layout Scene from Inline settings, or changing the look by hand while it is on camera (autosave, ADR 0037), turns it into a snapshot Scene (it then applies its saved look again, and the status reports `kind: "snapshot"`).
- A very large `margin` at a bottom place on a short display is not met in full (the window is kept on screen), and the cue answer still says `clamped: false`.
- Resizing the Overlay by hand while a Scene is active leaves that Scene marked active (the tray tick and the status `activeScene`). Since ADR 0037 (2026-11-09) that is right: the resize is saved into the active Scene, so the camera matches it again.
- Going back to an older CamFrame build (before schema 14) and letting it save drops the new fields: layout Scenes become ordinary snapshot Scenes and the small size resets to the camera size when API 2 opens them again. Save the layout Scenes again from the prompter after such a downgrade.
- Layout planning uses Electron's work area in screen coordinates. Mixed display scaling and displays left of or above the primary one are not yet checked by hand (W-30, M-12).

## KG-15 — The rebuild guide is behind the source

**Status:** Open, 2026-11-06 (found in the 0.7.0 release review).
**Evidence:** `docs/rebuild-guide.md` still says Preferences schema 12 and "schema-12 migration", has no reconstruction step for the Prompter link or `src/prompter-control.js`, and still lists "notices" for Scenes without ADR 0036. The Prompter link predates 0.7.0; `src/prompter-control.js` and schema 14 are new in 0.7.0, so 0.7.0 widened the gap. ADR 0037 (2026-11-09) widened it again: schema 15, the Scenes tab module `src/scenes-panel.js`, autosave and the Undo windows (`followLiveLook`, `createSceneEdits` in `src/scenes.js`) and the removed Start at login have no step there yet. TOOLS-295 B2 (2026-11-21) added `src/layout-request.js` (where and how big a Scene really opens, shared by applying a Scene and its tile), which has no step there either, and the Scenes tab job (2026-11-21) moved the tab's state into `src/scenes-tab-state.js`, also without a step.

## KG-16 — Scenes tab autosave and Undo lack Windows hand checks

**Status:** Open, 2026-11-09 (ADR 0037, Orbit TOOLS-132); updated 2026-11-09 (ships in 0.8.0; Lex's eight plain hand-check steps on his Windows laptop, "1-8 ok", reported as a whole, so Inconclusive: `verification/runs/2026-11-09-v0.8.0-go.md`; again with the accessibility fixes of PR #56 in run 42629380293, with Save look by keyboard and a long name, "ok" as a whole; the written rows below stay open).
**Evidence:** Automated: unit tests (`followLiveLook`, `createSceneEdits`, `restoreScene`, `undoSceneChange`, `scenePreviews`, the Scenes tab model, the schema-15 load fixtures) and a real-Electron run on Linux with Chromium's synthetic camera (`docs/verification/runs/2026-11-09-scenes-tab.md`): open the tab, apply, autosave a shape change, Undo, rename, Save look, delete and Ctrl+Z, Alt+arrow, list/grid, Escape, the Prompter link status and a cue by name, and the saved file. Browser screenshots of both views from `kit shots`.

Not yet seen by hand on Windows (rows W-31 to W-36 in `docs/verification/README.md`):

- A real drag of the Overlay and a real corner resize saving into the active Scene (the smoke changes the look through the bridge and the toolbar; native pointer polling cannot be faked).
- Whether the tiles match the real screen on Lex's displays: the tile is a 16:9 screen, so on a display of another shape the camera's place is right as a share of the display but the screen around it is drawn 16:9.
- Dragging Scenes into a new order in the transparent, always-on-top Overlay window.
- That updating a PC where Start at login was on stops CamFrame starting at sign-in (the one-time unregister runs only in a packaged build).
- Screen reader names for the tiles, the saved state and the delete announcement (NVDA or Narrator), and that the Scene name field is not read again on each key (PR #56).
- Typing a Scene name with an input method (Chinese, Japanese, Korean): the smoke only fakes composition events (PR #56).
- A hand change can no longer be tried "outside" the active Scene: it is saved into it. Undo (10 s) or switching to another Scene first are the only ways back.

## KG-17 — The self-healing Overlay position lacks Windows hand checks

**Status:** Open, 2026-11-09 (ADR 0038, Orbit TOOLS-156); updated 2026-11-09 (ships in 0.8.0; on Lex's laptop the window now shows by itself, "this is greaat": `verification/runs/2026-11-09-v0.8.0-go.md`; docking and undocking stay open).
**Evidence:** Automated: unit tests (`visibleShare`, `isOnScreen`, `onScreenBase`, `keepOnWorkArea`; the geometry on one and two displays, a display removed, a lower resolution and the Full screen exit; an exact Scene saved off screen; an old Preferences file with an off-screen place) and a real-Electron run on Linux through X11 (`docs/verification/runs/2026-11-09-overlay-on-screen.md`). The cause was confirmed on Lex's Windows laptop before the fix (a saved place off every display); the fix itself was seen on that laptop with manual build run 42617228120 (the window shows by itself, `verification/runs/2026-11-09-v0.8.0-go.md`); docking and undocking not yet.

Not yet seen by hand on Windows (row W-37): unplugging or undocking a display while CamFrame runs and before it starts, resolution and scale changes, mixed scaling, and a main display that is not the leftmost. Whether Windows sends `display-metrics-changed` before or after it moves windows itself on undock is unknown; either way the check runs on every such event.

## KG-18 — A Shape or size change during a Scene's move animation leaves the window behind

**Status:** Open, 2026-11-20 (found while testing Orbit TOOLS-295 B1; older than that change).
**Evidence:** Real-Electron run on Linux through X11 (`docs/verification/runs/2026-11-20-compact-place-one-owner.md`): a Shape change sent within about 0.3 s of a Scene going on camera is stored in Preferences and the active Scene, but `apply()` skips the bounds while the move animation runs and nothing places the window again when it ends, so the window keeps the old Shape's bounds until the next placement. The place is not lost: the Scene session asks no place then (`compactPlaceAfter` returns nothing during a move), so the stored place stays the Scene's.

## KG-19 — 0.9.0 was released without Windows hand checks, and its Portable is smaller for an unknown reason

**Status:** Open, 2026-11-21 (Orbit TOOLS-295; Lex chose "Release now (Recommended)" instead of trying a build first: `verification/runs/2026-11-21-v0.9.0-go.md`).
**Evidence:** Automated only: `npm test` (481 tests on each tag-build job), the Windows Electron smoke in CI and the read-only version check of the published files (`verification/runs/2026-11-21-v0.9.0-post-tag.md`). No published file was opened.

Not yet seen by hand on Windows: the Setup and Portable launch; the update from 0.8.0 keeping saved settings and Scenes; settings kept after a restart with the one-step save (ADR 0039); Scene tiles for a Scene saved on a missing screen (B2); a seventh Scene refused, with its screen-reader message (B3); the Compact place after a Shape or size change (B1).

The published Portable (`CamFrame-Portable-0.9.0-Windows-x64.exe`) is 101385890 bytes, about 10 MB smaller than 0.8.0's (111524428), while the Setup is about the same size. PR #61 moved Electron from 44.7.0 to 44.11.3 and Electron Builder from 26.17.0 to 26.18.1; either may pack the Portable differently. Its contents were not inspected (ASAR, locales, fonts), so the cause is unknown.

## KG-20 — The Rust app's keyboard control has not been heard with a screen reader

**Status:** Open, 2026-12-20 (Orbit TOOLS-27, GitHub issue #16).
**Evidence:** Automated: key-press tests in `rust/app/src/keyboard_control.rs`, rules in `rust/core/src/keyboard.rs` and `announcer.rs`, and a real-key move and resize check in `rust/scripts/verify-windows.ps1` (`verification/runs/2026-12-20-tools-27-keyboard.md`).

Not yet checked by a person: what NVDA and VoiceOver say for each control and announcement, whether held keys stay quiet, and moving or resizing the Overlay by keyboard on a Mac.

## KG-21 — The Rust app's Full screen toolbar sometimes appears late on GitHub's Apple Silicon Macs

**Status:** Open, 2026-12-20 (Orbit TOOLS-524).
**Evidence:** Runs 50563718047 (12 tries of `rust/scripts/verify-macos.swift`, 2 with a late toolbar) and 50564951570 (30 tries, 5 redraw variants). In the late cases of the first run the app saw the pointer and drew the toolbar three times, then no new frame came for about 3 seconds. The pointer was in place.

The forced redraws after a resize (`SHOW_AGAIN_AFTER_MS` in `rust/app/src/mac_overlay.rs`) are not the cause: the toolbar was also late with them switched off. Pauses of about 2 seconds happened in every variant. The cause is unknown, and nobody has checked whether a real Mac does the same. The Mac check can therefore fail by chance.

`rust/scripts/verify-macos-retry.sh` runs the check again, at most three times in all, when the late toolbar is the only failure. Each late try leaves a warning on the workflow run. The pictures of earlier late tries are kept in `late-toolbar-<try>`, next to those of the last try. Three late tries, or any other failure, still fail the job. This hides nothing for good and fixes nothing: the gap stays open until the cause is known.

The same pauses can delay the hiding of the toolbar. On 2026-12-28 the landscape picture was taken once, 0.7 seconds after the pointer left, and the toolbar was still in it (runs 52267831211 and 52316005908). That step now waits up to 2.5 seconds for the toolbar to go. A toolbar that stays still fails the check.
