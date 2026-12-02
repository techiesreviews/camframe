# Product history and disposition ledger

This ledger answers four different questions that a changelog usually mixes together: what shipped, what remains, what was removed, and what was tried without succeeding. It is backfilled from first-parent tags/commits, merged PR descriptions, ADRs, and GitHub issue 5.

## Release timeline

| Version | Retained outcome | Historical validation recorded at the time |
| --- | --- | --- |
| 0.9.0 | Preferences saved in one step with a last good copy, so a cut-off file opens with the copy (ADR 0039, PR #60); Electron 44.11.3, Vite 8.3.8 and Electron Builder 26.18.1, `npm audit` 4 high to 0 high (PR #61); a seventh Scene is refused everywhere and never drops the oldest (B3, PR #67); after a toolbar Shape or size change the Active Scene keeps the place the window lands on (B1, PR #63); a Scene tile for a screen that is gone shows where the Scene really opens, at its shrunk size (B2, PR #64); the Scene session, Scene library and Scenes tab state became their own tested modules (PR #62, #65, #66), nothing visible; the Prompter link documented as an open public interface on this computer (ADR 0040, PR #68), behaviour unchanged; settings schema stays 15 (Orbit TOOLS-295) | 480 passing tests (1 skipped outside tag builds); the real-Electron smoke on Linux last ran for PR #63 (7/7) and in the Windows CI job of manual build run 44878824355 on `f60ce76`. Nothing tried by hand: Lex chose "Release now (Recommended)" instead of trying a test build first; no list of the checks not tried was shown to him, so none is accepted by name (Windows Portable and Setup, the update from 0.8.0, B1, B2, B3 and the one-step save on Windows, macOS, the package inspection, signing and notarization, the written matrix). See `verification/runs/2026-11-21-v0.9.0-release.md`, `verification/runs/2026-11-21-v0.9.0-go.md` and `verification/runs/2026-11-21-v0.9.0-post-tag.md` (tag build, files, SHA-256) |
| 0.8.0 | Scenes tab (ADR 0037, PR #49, smoke fix PR #50): list and grid, a hand change saved into the Scene on camera (autosave) with a 10 s Undo, delete with a 6 s Undo and no dialog, keyboard and drag reorder, starter Scenes "Small bottom" and "Big right", settings schema 15; removed: Start at login (the old login item is turned off once on update), the Scenes tab's shortcut list, its Prompter link section and the Scene notices; the Overlay can no longer stay off screen: a lost window position moves back to the main display (ADR 0038, PR #52); Camera quality switches the camera mode once and never during start (PR #48, TOOLS-22, TOOLS-131); the Prompter link no longer trusts the prompter's preview address (PR #47, ADR 0033 note); GitHub checks run `npm test` on every pull request (PR #51); after Lex's first try, two accessibility fixes in the Scenes tab: focus goes to the new Scene after Save look by keyboard, and typing a Scene name no longer redraws the tab (see `verification/runs/2026-11-09-scenes-tab-save-focus-and-name-typing.md`) | 338 passing tests (1 skipped outside tag builds) and five real-Electron smokes (Windows CI, and locally on Linux); manual build run 42617228120 on `dev` `e1794f6` (Windows and both macOS builds passed, nothing published). Lex on his Windows laptop with that build's Portable: the window shows by itself (Pass), the eight Scenes tab steps "1-8 ok" (reported as a whole: Inconclusive); separately, his Elgato check (W-17, build not recorded): "Pass"; after the two accessibility fixes, manual build run 42629380293 on `dev` `7c63315` (Windows passed, nothing published): Lex's recheck of Save look by keyboard, a long name and the eight steps, "ok" as a whole (Inconclusive), and his go "this means go". Not tried by hand, shown to Lex before his go: macOS, the Windows installer, the update from 0.7.0, the two Prompter cues beyond one run, Windows docking and undocking with several screens; also Not run: the package inspection, W-29, signing and notarization. See `verification/runs/2026-11-09-v0.8.0-release.md`, `verification/runs/2026-11-09-v0.8.0-go.md` and `verification/runs/2026-11-09-v0.8.0-post-tag.md` (tag build, files, SHA-256) |
| 0.7.0 | Prompter link API 2 (ADR 0035, PR #31): exact camera sizes (180–640 px) and places, layout Scenes the prompter saves over the link, a fixed small size (`"small"` always means the stored small size), the live view in the link status, settings schema 14; Scene names are no longer drawn on the camera when a Scene is applied or saved, and screen readers still hear them (ADR 0036, PR #43) | 266 passing tests (1 skipped outside tag builds); three real-Electron smokes on Linux and Windows CI; manual build run 42192674137 (Lex's six-step W-30 hand check on his streaming PC reported OK as a whole, "All works", per-step observations not given: Inconclusive). Not run: the Mac files, the Windows installer and the package inspection (shown to Lex, who answered "yes" to releasing now); W-29, the written W-20, M-11, M-12, the rest of W-30, signing and notarization (not accepted by name); his retest of the silent Scene names reported "All is ok"; which Windows file he ran is unknown. See `verification/runs/2026-11-06-v0.7.0-release.md`, `verification/runs/2026-11-06-v0.7.0-go.md` and `verification/runs/2026-11-06-v0.7.0-post-tag.md` (tag build, files, SHA-256) |
| 0.6.1 | The Prompter link also trusts the prompter's preview address, https://preview.prompter.techies.tools (ADR 0033, PR #24), so cues from the preview switch the view too; source files normalized to LF line endings (`.gitattributes`); agent tooling changed too, nothing in the app | 199 module/static tests (new: the release version agrees across package files and docs; the tag hold, ADR 0034); preview origin through the real server (status read, preflight, cue; look-alikes refused); Electron smoke: passed in the manual build (run 41914204047, Windows job); the tag's run is recorded after the tag. Lex tried the Windows Portable and answered "works" (opens, camera and saved Scenes, version 0.6.1, Prompter link moves the camera). The agent read the file names, sizes and hashes, the macOS Info.plist, the asar list, fonts and locales (read-only; DMGs not mounted, signing and notarization not checked). Lex first said "CF 0.6.1 can be released." and "go" to the earlier confirmation, then answered "A" to the message saying the lead had amended the Go condition so that his go covers all checks not run (shown: Windows Portable tried, hashes/sizes, Windows smoke green; not run: Windows installer, Mac files, optional checks); everything not run is accepted as not run on that answer. The W-30 preview step is not run by Lex's decision ("ignore the preview, and remove it in a future issue"); removal is fleet issue #28 (techiesreviews/fleet). See `verification/runs/2026-10-31-prompter-link-preview-origin.md`, `verification/runs/2026-11-04-v0.6.1-release.md` (superseded), `verification/runs/2026-11-04-v0.6.1-no-go.md`, `verification/runs/2026-11-04-v0.6.1-manual-build.md`, `verification/runs/2026-11-04-v0.6.1-artifact-inspection.md` and `verification/runs/2026-11-04-v0.6.1-go.md` |
| 0.6.0 | Prompter link (ADR 0031): opt-in local server on 127.0.0.1:47833 so the teleprompter at prompter.techies.tools switches Face full / Face small / a Scene at cue lines; toolbar button for the link (ADR 0032) with status dot; restyled Prompter link settings; every on/off setting a switch; high-contrast focus and pressed-icon fixes | 190 module/static tests, real Electron smoke (link on/off from button and switch, quick presses), kit shots; Lex confirmed the link works on his Windows PC (2026-10-30). See `verification/runs/2026-10-30-prompter-link*.md` |
| 0.5.1 (pre-release) | Deep-module structure (ADR 0030): Preferences fixtures, Scene library, Overlay window geometry, bridge contract with sender/argument checks, Camera session, Overlay interaction, onboarding tour controller, Camera framing. Fixed: closing onboarding in Full screen left the onboarding reserve set, so leaving Full screen put the Overlay 220 px too high and stopped saving its position. Unapplied Compositor mask removed (ADR 0029). Electron 44.7.0 | 155 module/static tests plus the real Electron smoke on Linux; real-Electron reproduction of the reserve defect before and after; onboarding trace identical to baseline. See `verification/runs/2026-10-11-deep-modules-electron-44-7.md` |
| Unreleased (0.5.0 candidate) | Contextual Overlay onboarding; live high-contrast/reduced-motion behavior; removal of the unreachable Controller; one stable Camera quality across Compact and Full screen; exactly pinned release toolchain | 50 unit/static tests plus one real Electron smoke and three screenshots; native accessibility, camera-hardware, macOS permission, and final cross-platform packaging remain open |
| 0.2.12 | Initial Windows Electron Overlay: camera selection, four shapes, mirror/frame, direct drag/resize/crop, hover controls, Full screen, persistence | 13 tests; Windows unpacked build |
| 0.2.13 | macOS arm64/x64 packaging, camera permission copy, hidden Dock icon, smaller English-only packages and exact font assets | 13 tests; Windows packages; ASAR/locale inspection; package size ~86.8?87.0 MB |
| 0.2.14 | Electron Builder publishing disabled so the workflow owns GitHub release publication | 13 tests |
| 0.2.15 | Same-track 720p/60 compact ? 4K/30 Full screen profile switching, serialized rapid changes, unsupported-profile fallback | 14 tests; syntax/package checks; later contradicted by manual issue 5 evidence |
| 0.2.16 | Windows topmost level changed to `pop-up-menu` to float over taskbar | 15 tests; syntax; local Windows package/manual verification |
| 0.2.17 | Independent compact/Full screen quality settings and explicit renderer geometry contracts | Tests added; exact PR record not present in the queried merged-PR list |
| 0.3.0 | Glow/Progressive blur, contextual settings, Scenes, import/export/order/shortcuts/tray/notices, task-grouped settings, Start at login | 34 tests; Windows x64 build; compact/controller settings inspection |
| 0.4.0 | Direct camera framing: target tool, pan, 5% wheel zoom, reset; Size controls removed | 37 tests; diff check; browser QA |
| 0.4.1 | Full screen toolbar 200 ms auto-hide and 12 px recovery hotspot | 38 tests; diff check |
| 0.4.2 | Normal toolbar tightened to the five icon buttons; framing toolbar remains wider | 38 tests; diff check |
| 0.4.3 | Windows topmost changed from `pop-up-menu` to `screen-saver`; z-order centralized/re-raised; compact chrome clears on Full screen exit and window blur | Current audit: 40 tests and syntax checks pass; packaging/UI smoke inconclusive |

Historical validation is evidence about those revisions, not proof that the current environment still behaves identically.

## Rust app releases

The Rust app (`rust/`) has its own version and is released by a `rust-v<version>` tag beside the Electron app (ADR 0046). The newest row comes first.

| Version | Retained outcome | Historical validation recorded at the time |
| --- | --- | --- |
| 0.1.0 | First release of CamFrame rebuilt in Rust with GPUI (TOOLS-393, PR #72 and this release's PR): the 0.9.0 bubble, toolbar, Camera and Style controls, Full screen, Scenes, Prompter link API 2 and the first-run guide; Windows per-user Setup and Portable, Mac arm64 and x64 DMG and ZIP labelled beta; own settings folder, 0.9.0's settings copied once; unsigned, not marked latest, Electron 0.9.0 stays the main download (ADR 0041, 0042, 0043, 0046) | Lex tried it and gave the go on 2026-12-02 and asked to look at the sound feeling behind the camera during live streams and recordings (TOOLS-523); the platform and build he tried were not recorded. Windows and Mac CI jobs build and check every download on real desktops. Not run: NVDA and VoiceOver, start time and memory on real hardware, a person on a Mac. No-go until Lex accepts each Not run check by name (ADR 0046). See `verification/runs/2026-12-02-rust-v0.1.0-release.md` and `verification/runs/2026-12-02-rust-v0.1.0-no-go.md` |

## Retained decisions

| Topic | What stayed | Record |
| --- | --- | --- |
| Effect color input | In-app swatches plus six-digit hex for Glow | ADR 0001 |
| Effects | None, Glow, Progressive blur; independent contextual controls | ADR 0002, ADR 0003 |
| Mirror | Persistent setting in settings surfaces, absent from quick toolbar | ADR 0004 |
| Reusable layouts | Six named local layouts, now presented as Scenes | ADR 0005, ADR 0008 |
| Settings navigation | Camera / Style / Scenes progressive disclosure | ADR 0006 |
| Presentation | Tray Scenes, global shortcuts, notices, packaged Start at login | ADR 0007 |
| Storage compatibility | UI says Scene; persisted field remains `presets` | ADR 0008 |
| Scene capture | Synchronous live compact bounds snapshot | ADR 0008 |
| Framing | Direct pan/scroll/reset; zoom independent from Overlay size | ADR 0009 |
| Full screen chrome | Toolbar hides after 200 ms and returns over padded hotspot | ADR 0011 |
| Camera pipeline | Native video elements and one stream, no ongoing canvas copies | README, architecture, issue 5 out-of-scope statement |
| Onboarding | New-install contextual coach marks use transient native space above a screen-stable Toolbar and Camera, persistent hover treatment, segmented progress, automatic post-paint Camera/Scenes panels, live Shape/framing demonstrations with reversible handoff, and local Escape handling; existing users migrate complete; Help can reopen | ADR 0012, ADR 0016?0023, GitHub issue 13 |
| Accessibility preferences | Live OS contrast/motion signals become explicit Overlay attributes; reduced motion finishes native bounds immediately; contrast uses system colors and non-color-only state indicators | ADR 0013, ADR 0024, GitHub issue 14 |
| Settings surface | Overlay Inline settings are the only settings UI; open-controls entry points reveal them | ADR 0025 |
| Camera quality | One chosen capture profile remains unchanged across Compact and Full screen geometry | ADR 0026, GitHub issue 5 |
| Release toolchain | Exact Electron, Electron Builder, Playwright Core, and Vite versions plus lockfile-driven clean installs | ADR 0027 |
| Module structure | Deep modules behind injected adapters; shared Preferences fixtures; one checked bridge contract | ADR 0030 |

## Removed or replaced behavior

| Removed/replaced | Reason | Replacement/status | Record |
| --- | --- | --- | --- |
| Native color chooser for effect colors | Native popup can appear behind topmost windows | In-app hex and swatches | ADR 0001 |
| Edge bloom | Overlapped Glow without enough value | Glow remains | ADR 0002 |
| Generic effect strength | Ambiguous across different effect concepts | Named effect-specific controls | ADR 0003 |
| Mirror quick action | Toolbar was too crowded; mirror is persistent, not moment-to-moment | Mirror in settings | ADR 0004 |
| Flat long settings stack | Resolutions/effects/Scenes overcrowded compact UI | Three task sections | ADR 0006 |
| ?Preset? as user-facing term | Presentation workflows needed ordering/direct shortcuts/management | Scene UI; storage key unchanged | ADR 0008 |
| Size and Zoom settings sliders | Duplicated direct manipulation and crowded settings | Corner resize plus target framing tool | ADR 0009 |
| Scene name shown on the camera for 1.6 s when a Scene is applied or saved | The Overlay is captured on stream, and Prompter cues would put names on air (Lex, 2026-11-06) | None drawn; a hidden live region tells screen readers the name; deleted/import/export notices stay | ADR 0036 |
| Always-visible Full screen toolbar | Distracted from presentation | Timed auto-hide/hotspot | ADR 0011 |
| Windows `pop-up-menu` topmost level | Current v0.4.3 commit prioritizes reliable controls/taskbar layering | `screen-saver` plus z-order re-raise | Commit `fe8e6c6` |
| Separate dormant Controller, its privileged relays, and Inter assets | It was unreachable and duplicated the live settings surface | Inline settings only; persisted `borderColor` remains accepted for compatibility | ADR 0025 |
| Unapplied native Compositor mask helpers | Never wired to `setShape()`; kept only by their own tests | CSS clipping and whole-window interactivity remain | ADR 0029, KG-01 |
| Separate Full screen quality and mode-change track renegotiation | Hardware reports showed stale, black, or wrong frames during renegotiation | One Camera quality used unchanged in both modes; old `fullscreenResolution` is ignored | ADR 0026, GitHub issue 5 |
| Start at login; the Scenes tab's shortcut list, Prompter link section (switch, status, Face full, Face small, Corner margin) and Save/Update/"Manage scenes" controls; Scene deleted/imported/exported notices | Lex, 2026-11-09: the tab was unclear about how a Scene is saved; the toolbar button is enough for the link (TOOLS-132) | Scenes tab with list/grid, autosave and Undo; the Prompter link settings keep their stored values and defaults; the login item is turned off once on update | ADR 0037 |
| Prompter link trust for https://preview.prompter.techies.tools | Lex, 2026-11-04: "ignore the preview, and remove it in a future issue" (TOOLS-49) | None; the live prompter site, localhost pages and `file://` copies still work; no stored setting involved | ADR 0033 (note of 2026-11-08) |

## Tried and not successful

| Attempt | Result | Final disposition | Evidence |
| --- | --- | --- | --- |
| Hold the last valid camera frame on canvas while Full screen constraints renegotiate; wait for fresh frames; coalesce rapid requests | Automated race regression passed, but manual Windows/Elgato testing still showed wrong/stale/black frames | Never committed; explicitly out of scope as a solution | GitHub issue 5; experiment record |

## Uncertain historical outcomes

- GitHub issue 5's original canvas-held-frame attempt did not succeed. The current source removes the mode-change renegotiation trigger under ADR 0026; repeat the hardware matrix before treating continuity as manually verified.
- Historical PR 6 says `pop-up-menu` was manually verified over the Windows taskbar. v0.4.3 later changes to `screen-saver` without an ADR. Both facts are preserved; current code is authoritative for reconstruction.

## Adding a history entry

For each release, add one release row with links to its PR/issue/ADR and its dated verification run. Put rejected variants in `experiments/`; do not hide them in a squashed commit message. When removing a feature, state what replaces it and whether persisted old values are migrated, ignored, or rejected.
