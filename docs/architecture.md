# Architecture

## System shape

CamFrame is a single-process Electron application with sandboxed renderer processes. The Electron main process owns all native/window state and persistence. The Overlay renderer owns camera capture and interaction state. A context-isolated preload is the only renderer-to-main bridge.

```text
global shortcuts / tray
          │
          ▼
  Electron main process ───── preferences.json
  src/main.js                  per-user local file
     │        ▲
 IPC │        │ state/fullscreen/onboarding/accessibility/notices
     ▼        │
  preload.cjs bridge
     │
     ▼
  Overlay renderer ───────── navigator.mediaDevices
  overlay.html/js/css          one MediaStream, one or two <video>s
```

## Module and caller map

`main.js` and `overlay.js` are composition roots: they connect Electron and the DOM to deep modules whose platform dependencies are passed in (ADR 0030). Tests use the same interfaces with fake windows, clocks, media devices, and ports.

| Module | Owns | Direct callers / consumers |
| --- | --- | --- |
| `src/main.js` | App lifecycle, BrowserWindow creation, tray/Help, global shortcuts, file dialogs, bridge handlers | Electron entry point from `package.json` |
| `src/bridge.js` | The bridge contract: every channel, its transport (`invoke`, `send`, `sendSync`, `event`), argument checks, Overlay-only sender checks, event sending, and the browser QA fake | Main (registration, events), Overlay (QA fake), tests |
| `src/preload.cjs` | Sandboxed `window.camFrame` adapter. It cannot import `bridge.js`, so `test/bridge.test.js` checks it against the contract | Loaded by the Overlay BrowserWindow |
| `src/overlay-geometry.js` | Overlay window geometry: Compact placement, Full screen, the onboarding reserve, drag/resize polling, bounds animation with reduced motion, z-order, mouse pass-through | Main, `src/scenes.js`, `src/layout-request.js` (`planCompactLayout`, `isOnScreen`, `keepOnWorkArea`), `src/prompter-control.js`; injected `window`, `screen`, `timers` |
| `src/layout-request.js` | Layout requests: what a size and place mean (`resolveLayoutRequest`), their plan (`planLayoutRequest`), the layout a Scene saves (`layoutToSave`) and the request a saved Scene makes (`sceneRequest`), the displays a Scene is fitted to (`sceneDisplays`), and where and how big a Scene really opens (`sceneOpening`: a layout Scene planned, an exact Scene kept on screen, ADR 0035, ADR 0038) | `src/scenes.js` (`applyScene`, `scenePreviews`, `describeScene`), `src/prompter-control.js`, Main |
| `src/scenes.js` | Scene library: save, apply, numbered apply, cycle, delete and restore, reorder, rename, autosave of hand changes into the active Scene (`followLiveLook`), Undo (`undoSceneChange`, the two Undo windows in `createSceneEdits`), tile previews (`scenePreviews`), import parsing/merge, export, the Scene limit, the active Scene (ADR 0037); and what a Scene is: its kind (`sceneKind`), its look, the camera included (`sceneLook`), the size and place it asks for now (`describeScene`) and the look it shows on camera (`sceneLookOnCamera`), which the Prompter link status and the Scenes tab only format | `src/scene-session.js`, Main, `src/prompter-control.js`, `src/prompter-link.js` (`sameName`, `describeScene`, `sceneLook`), `src/scenes-tab-state.js` (`sameName`, `sceneLookOnCamera`), the Overlay's QA fake |
| `src/scene-session.js` | The Scene session: the live Preferences, the Active Scene and the Undo windows, held together. Scene and hand changes go through the Scene library; hand changes, resizes and drags autosave into the Active Scene; an onboarding demo step does not; quiet `record` writes (showing the camera, finishing onboarding, a healed place) leave the Active Scene and Undo alone (ADR 0030, ADR 0037) | Main and the Overlay's QA fake; injected geometry port (`sceneContext`, `compactPlace`, `compactPlaceAfter`), `onChange`, `now` |
| `src/scenes-tab-state.js` | The Scenes tab state: its model from the Overlay state (`scenesPanelModel`, `sceneDescription`, `tileCamera`) and its interaction, without a DOM (`createScenesTabState`: events in, steps out with what to draw, where focus goes and what to announce); the bridge requests at the point they are made; where an arrow key moves focus (`sceneButtonTarget`) (ADR 0030, ADR 0037) | `src/scenes-panel.js`; injected bridge and `now` |
| `src/scenes-panel.js` | The Scenes tab's DOM: builds the tab from each step's draw, applies its focus, save button, announcements and timer, runs Import/Export, and turns clicks, keys, typing, input-method composition and drags into tab state events (ADR 0037) | Overlay |
| `src/prompter-link.js` | The opt-in Prompter link: the `127.0.0.1:47833` HTTP server's lifecycle and state, origin/host/body checks, cue parsing, what a cue means (`cueAction`), and the status, which formats the Scene library's answers (`linkStatusBody`, `sceneDetail`, `lookOf`) | Main, `src/prompter-control.js` (`cueAction`, `linkStatusBody`, `sceneDetail`); injected `createServer` |
| `src/prompter-control.js` | What a checked Prompter link request does: cues (`cueAction` then geometry), layout Scene saves, the small size, and the status `view` (ADR 0035) | Main; injected geometry, Scene state and commit |
| `src/prompter-link-view.js` | What the Overlay shows for the Prompter link (on, off/starting/on/error, status text, button title) from `prompterLink` and `prompterLinkStatus`; the toolbar button and its hidden description render it | Overlay, tests |
| `src/single-instance.js` | One CamFrame at a time (ADR 0050): the lock, the running copy that shows itself, and the second copy that ends without saving | Main; injected Electron `app` |
| `src/preferences-store.js` | The Preferences file on disk: one-step saves (temporary file, flush, rename), the last good copy, which text to load (ADR 0039), refusing saves over an unreadable primary (ADR 0044), and the retained load outcome (ADR 0045) | Main; injected `fs` and platform |
| `src/settings.js` | Preferences schema, sanitization, loading/migration (`preferencesFromDocument`), Scene snapshots, camera/window dimensions | Main, Scene library, geometry, Overlay, tests |
| `src/overlay.js` | DOM rendering and event wiring for the Overlay, Inline settings and the onboarding view; mounts the Scenes tab; in the browser QA preview, a bridge fake that runs the real Scene library | `overlay.html` |
| `src/overlay-interaction.js` | Whether the chrome shows and whether the window is interactive; compact and Full screen hide delays; the toolbar hotspot | Overlay |
| `src/camera-session.js` | The one MediaStream: acquisition with fallback, reuse, stale-result discard, ordered Camera quality changes, the blur halo video, device scans, error copy | Overlay; injected `mediaDevices` and video elements |
| `src/cameras.js` | Capture constraint builders (ADR 0028) | Camera session, tests |
| `src/camera-framing.js` | Camera framing pan/zoom math and its single CSS rendering | Overlay, onboarding, tests |
| `src/onboarding.js` | Onboarding version/migration predicates, step content, and the tour controller (steps, reveals, demos, hand-over, completion) | Settings, geometry, main, Overlay; the tour takes an Overlay port, a view, and `timers` |
| `src/overlay.html` / `.css` | Reachable UI semantics and visual implementation | Loaded by the Overlay BrowserWindow; can render in a browser with the QA fake |
| `test/*.test.js` | One suite per module, the Preferences fixture contract, static markup/CSS/wiring contracts (`overlay-markup.test.js`), and the release version agreement check (`release-version.test.js`) | `npm test` / `checks.yml` |
| `test/fixtures/preferences/` | Language-neutral sanitize, load, and Scene import cases every Preferences implementation must pass | Node tests; future ports |
| `scripts/electron-smoke.mjs` | Real Electron lifecycle, preload/IPC, synthetic-camera, Full screen/profile, accessibility-emulation, and screenshot smoke | `npm run test:electron` / Windows CI; uses main-process-only `CAMFRAME_E2E*` environment hooks |
| `scripts/package-check.mjs`, `scripts/package-check-lib.mjs` | Compares a finished Electron build with the source tree: the exact files and bytes in the ASAR, `package.json` name/version/type/main, English as the only language, the processor of the main program, and the version and processor in each download name; lists every download with its size and SHA-256 | `node scripts/package-check.mjs <x64\|arm64>` after a build; both Electron build workflows, before the upload (ADR 0048) |
| `.github/workflows/checks.yml` | `npm ci` without the Electron binary, then `npm test` on Node 24; read-only token, no secrets, no build, no publish (`test/workflows.test.js`) | Every pull request and every push to `dev` |
| `.github/workflows/dev-test-build.yml` | Unsigned test downloads of `dev`: CamFrame and CamFrame Rust, each for Windows and macOS, linked on the run page; read-only token, publishes nothing (`test/workflows.test.js`) | Every push to `dev`, a pull request that changes it or the package check, or by hand |
| `.github/workflows/build-desktop.yml` | Tagged Windows/macOS build and GitHub release; a tag build must be for exactly `v<version>` and there must be exactly one dated `docs/verification/runs/<date>-v<version>-go.md` with the lines `- **Decision:** Go` and `- **Version:** <version>` (`test/release-version.test.js`, ADR 0034) | Manual dispatch on a branch (builds, publishes nothing) or `v*` tag (ADR 0034) |

## State ownership

### Main-process persisted state

The Scene session (`scene-session.js`) holds the authoritative Preferences object; main reads it through `settings()`. Every renderer patch passes the bridge's argument check, which drops `presets`, `completedOnboardingVersion`, and `schemaVersion`, then `sanitizeSettings()`. The main process applies native effects, emits the full state to renderers, refreshes the tray, and schedules persistence.

The active Scene (`activeSceneId` in the Scene session, `activePresetId` on the wire) is runtime-only. It identifies the most recently saved/applied Scene for the UI and tray. A hand change from the Overlay (a renderer patch, a corner resize, the end of a move-drag) is saved into it and keeps it active (`followLiveLook`, ADR 0037); a Prompter link cue that moves the camera clears it (`patchSettings`). The Scene session (`scene-session.js`) also keeps the Scenes tab's two Undo windows (`createSceneEdits`, tracked on every `commit`), and main sends them, and the tile previews, with every state update as runtime-only fields.

`completedOnboardingVersion` is global persisted state excluded from Scenes. A dedicated completion channel updates it without clearing the active Scene or reapplying Overlay geometry.

### Main-process transient state

- The Prompter link server and its status (`prompterLinkStatus`: off, starting, on, or error with a message). Main sends the status with every state update as a runtime-only field, like the active Scene.
- Overlay/Tray object references and the Preferences write timer in `main.js`.
- Inside Overlay window geometry: the mouse interactivity flag, drag/resize timers and start snapshots, the Full screen flag, remembered compact bounds (without the reserve), the bounds animation, the reduced-motion flag, and the onboarding reserve flag.

### Overlay-renderer transient state

- Inside the camera session: the active MediaStream, requested camera ID, monotonic request numbers that discard stale camera/device results, and the serialized Camera quality chain.
- Inside Overlay interaction: chrome shown, interactive, the hide timer, and the activities (Full screen, settings open, onboarding open, dragging, framing, resizing, crop-dragging).
- Inside the onboarding tour: open, step, reveal token, camera-settled/auto-offered flags, and the running demo with its snapshot, timers, and intervals. The view in `overlay.js` holds the highlighted target, focus-return element, and Web Animations.
- In `overlay.js`: the rendered state, the crop-drag pointer, and notice timers. In `scenes-tab-state.js`: the rename or save in progress, the saved-check flash, the Import/Export result, input-method composition, the dragged Scene, and where focus goes next. In `scenes-panel.js`: only the timer for the next tick and the rename field's text and mark as last drawn.
- Live reduced-motion, forced-colors, and increased-contrast media queries reflected as Overlay data attributes.

## Startup sequence

Before these steps, `single-instance.js` asks for the single-instance lock (ADR 0050). A copy that does not get it ends at once with `app.exit()` and does none of them; the running copy then does what **Open controls** does. CamFrame Rust follows the same rule in `rust/core/src/single_start.rs`, before it opens Preferences.

1. Electron becomes ready and hides the macOS Dock icon when available.
2. Main reads `preferences.json` through the Preferences store (the last good copy when the file is broken, ADR 0039) and passes its text to `preferencesFromDocument()`, which applies the legacy migrations, sanitizes, then forces startup visibility and topmost to `true`.
3. A packaged build whose loaded Preferences had the retired Start at login on turns the login item off once (ADR 0037).
4. Bridge handlers (one per contract entry, Overlay renderer only) and Overlay-only media permission handlers are registered.
5. Main creates the transparent Overlay and tray.
6. Global shortcuts are registered without checking or reporting registration success.
7. When Overlay is ready, main emits state/fullscreen state and shows it without focus.
8. Overlay reflects live accessibility media queries, reports reduced motion to main, requests state, starts the saved/default camera, and enumerates devices locally.
9. After camera startup reaches a working or error state, Overlay offers onboarding when the persisted completed version is older than the current onboarding version.

Existing Preferences documents without the schema-12 onboarding field are treated as completed. Missing/invalid Preferences use the default incomplete version and follow the new-install path.

Every Preferences save rechecks the primary. A non-missing filesystem read error aborts before
any replacement and keeps both files untouched (ADR 0044). Main's shared `writeSettings()` handles
errors for both the 120 ms debounce and synchronous quit save without a native error dialog.
Both stores also latch a read error during loading and refuse saves for that entire session,
even after access returns. Main reuses one store, so its quit save cannot bypass the block.
Restarting creates a new store and loads the original saved Scenes before permitting saves.
Both stores retain a separate load outcome: selected source, primary status, and backup status
when tried, including OS read-error codes/kinds (ADR 0045). Startup logs that outcome without
document contents or paths. Saves leave it intact; it never enters Preferences or renderer state.
Rust's store applies the same guard to later saves and `Prefs::open()`'s frame migration; its
existing save handler logs failures. Readable malformed files and genuine first saves keep the
previous repair and migration behavior.

## State update flow

```text
Overlay interaction
  → preload `state:update` send
  → bridge accepts only the Overlay renderer and drops non-patchable keys
  → Scene library merges the patch, sanitizes the entire Preferences object, clears the active Scene
  → native bounds/z-order/visibility update as needed
  → `state:changed` full snapshot to live renderers
  → tray rebuild
  → debounced Preferences write (120 ms)
```

There is no optimistic main-process state. The Overlay sometimes updates local framing styles immediately for smooth pan/zoom, then converges on the emitted sanitized state.

Onboarding completion is a narrow exception to the general renderer patch flow: main writes only the current onboarding version, emits state, and schedules persistence. Reopening Help is transient and does not change completion state.

The onboarding tour controller in `onboarding.js` owns the sequence below. It drives the Overlay through a narrow port (show chrome, open settings, framing on/off, state patches, framing preview) and draws through a view object in `overlay.js` (step content, coach-mark layout, demo cursor gestures).

Onboarding step rendering is contextual. Opening the guide performs a synchronous IPC handshake: main expands the transparent native Overlay 220 px upward and returns that reserve, then the renderer offsets all ordinary content down by 220 px in the same JavaScript task. Their screen coordinates therefore stay fixed while the coach mark uses the new space 12 px above the Toolbar. Every step first paints with the standard Toolbar and no demonstrated feature open. Camera and Scenes schedule a guarded 80 ms task that selects the matching section and opens Inline settings; stale callbacks no-op when the guide closes or its step/reveal token changes. When opened, Inline settings starts another 12 px below the 44 px Toolbar at its normal screen position.

Shape and framing schedule guarded live demonstrations after 320 ms unless reduced motion is requested. The renderer owns an `aria-hidden`, pointer-transparent ghost mouse plus all demo timers, intervals, and Web Animations. Shape invokes three normal state patches. Framing updates local crop/zoom continuously and commits at phase boundaries or handoff. Hover/focus/interaction clears automation and its starting snapshot, adopting the current state. Back/Next/dismissal restores the snapshot only when the user did not take over, then clears all demo resources. Escape exits active framing before a subsequent Escape may dismiss the guide.

## Accessibility preference coordination

Overlay owns the browser media-query listeners. It combines `forced-colors: active` and `prefers-contrast: more` into `data-high-contrast`, reflects `prefers-reduced-motion: reduce` as `data-reduced-motion`, and sends the two booleans through the preload bridge. CSS responds directly to those attributes, so changes do not wait for a main-process round trip.

Main accepts accessibility messages only from the Overlay renderer and passes reduced motion to Overlay window geometry. Bounds animations last 280 ms normally or complete immediately under reduced motion. A zero-duration request sets exact final bounds and runs the normal completion path synchronously; a live switch to reduced motion finishes any current target/callback. This single path covers Full screen and visible compact Scene applications. Nothing is persisted or added to Scene snapshots.

Overlay window geometry converts between window bounds and compact bounds (without the onboarding reserve) before centering, resizing, saving a Scene, saving a moved position, or entering Full screen. The reserve opens only in settled Compact mode, because the renderer offsets its layout by the returned height, and closes in every mode. Closing onboarding in Compact mode synchronously shrinks the native window, then the renderer removes its offset; the reserve is never persisted. Closing it in Full screen clears the reserve so leaving Full screen restores the compact position. Camera geometry and persisted Camera/Scene values are not patched by tour transitions.

## Camera flow

The camera session in `camera-session.js` owns this flow behind `update({cameraId, resolution, effect})`. Only what changed is acted on: a new camera restarts capture, a new Camera quality is applied to the running track, and a new Frame effect attaches or detaches the halo video.

1. The session computes constraints from camera ID and the single Camera quality resolution setting.
2. `getUserMedia()` requests one video stream and no audio.
3. `OverconstrainedError` retries with no 30 fps minimum, except when its constraint is `deviceId`: that camera is not connected.
4. A stale async result is stopped instead of installed.
5. The primary `<video>` receives the stream and begins playback. The track receives `contentHint = 'motion'` where supported.
6. Progressive blur conditionally attaches the same stream to the second video; other effects detach and pause it.
7. Enumeration after capture obtains permission-revealed labels and reports normalized device options for the Overlay to render. A selected camera that is missing at its first start falls back to the default camera.
8. After every wait the session checks that this start is still the current one, so an older start never changes the status or the videos.
9. A track that reports `ended` (never fired for the session's own `stop()`), a stream without a live video track, or a start that fails, releases the stream, shows the camera message and opens the same device again one second after each failure, with no fallback to another camera. A camera switch, `stop()` or `NotAllowedError` ends the retries; a retry that fails the same way reports no new status. A camera that was running keeps the "disconnected" message where the general failure message would show.

The states and moves are in [`state-machines.md`](state-machines.md).

Mode changes do not touch the track profile. A Camera quality change appends one `applyConstraints()` operation to a Promise chain so rapid user changes settle in order. Each operation applies the latest Camera quality when it runs and is skipped when the track already runs at it or already refused it: changes made in one go, or while a switch is in progress, collapse into one switch to the latest choice, and none when that choice is the mode the track runs at (a choice that undoes a switch already under way still needs one switch back). Choosing the running device by id together with a new Camera quality (a Scene naming this device) keeps the stream and applies the quality. A Camera quality chosen while the camera is starting is applied to the new track directly, not through the chain (which may still wait on the old camera's driver), before the stream reaches the camera or halo video; a newer camera start stops that stream at once, whatever the pending switch then returns. A late quality that fails for a reason other than `OverconstrainedError` is tried once more through the chain after the camera shows. Each camera start also begins a fresh chain, so a switch stalled on the old camera's driver never holds back later Camera quality changes; operations still queued on the old chain do nothing when they finally run. Failures are swallowed and preserve the working profile, which the session remembers as the track's quality; a quality the camera refused (`OverconstrainedError`) is not tried on it again until the next camera start.

## Native Overlay interaction

The BrowserWindow starts with ignored mouse events and forwarded movement. Overlay interaction derives one value, interactive while the chrome shows or settings, onboarding, framing, resizing, dragging, or crop-dragging is active, and sends `overlay:interactive` only when it changes. That makes the whole outer window accept or ignore input. Compact hide delay is 220 ms; Full screen toolbar delay is 200 ms.

Dragging and resizing are main-process operations because the renderer cannot directly control native screen coordinates:

- drag captures the cursor-to-window offset and calls `setPosition()` every 16 ms;
- resize snapshots cursor, bounds, and settings, computes an aspect-preserving patch every 16 ms, sanitizes it, applies bounds without recentering, and emits state;
- a Shape or size change keeps the camera's centre: the Scene session asks the geometry where the Compact window lands (`compactPlaceAfter`) and stores that place with the change, so the Active Scene saves it in the same step (a Scene shown away from its saved place moves its own place instead, see "Keeping the Overlay on screen"; a Scene without a place keeps none); main then applies it exactly (`apply({ keepCenter: false })`);
- the asynchronous native `moved` event persists the compact position (outside Full screen and bounds animations, including while the onboarding reserve is open), but Scene save synchronously snapshots current compact bounds to avoid event lag.

CSS clips the visible camera shapes; there is no native input or render mask (ADR 0029).

## Keeping the Overlay on screen

ADR 0038. `overlay-geometry.js` owns the rule (`visibleShare`, `isOnScreen`, `onScreenBase`, `keepOnWorkArea`). Main takes the opening bounds from `openingCompactBounds()`, which checks the restored position before the window is created; it calls `ensureOnScreen()` before the first show, and subscribes `display-added`, `display-removed` and `display-metrics-changed` to it after the window exists. Inside the geometry every Compact placement passes through `onScreen()`; a healed place (at startup, or reported with `onCompactPositionChanged`) goes to main's one `compactPlaceReached` handler, which stores it in Preferences without touching a Scene. A Shape or size change while the Active Scene is shown away from its saved place (its display is gone, the window was brought back, or an onboarding demo moved it) saves the Shape or size and the Scene's own place moved to keep the Scene's own centre (measured with its saved Shape and size), not the live place, so the Scene still opens on its display once that display is back (`activeScenePlaceAfter` in `scene-session.js`, `scenePosition` in `followLiveLook`). `sceneOpening()` in `layout-request.js` keeps an exact Scene's place on the display nearest it when the saved place is not on screen; applying the Scene and its tile both use it, so the tile shows where the Scene really opens (the Scene context and the tile context both come from `sceneDisplays()`, which carries `workAreas()`, in main and `prompter-control.js`). Main starts a Scene's move before it broadcasts the new state, and broadcasts again after each Prompter request (the control moves the window after its commit), after a display change and after a place the window reached by itself (`compactPlaceReached`, such as the heal after a move whose display was unplugged), so the tiles are fitted to the display the window is heading to. The geometry reports such a place only after the window has its new bounds or its move has started (a heal in `apply()` or `showScene()`, the end of the onboarding reserve), so that broadcast reads the final window. A check during a move animation runs when the move ends. A screen fake without `getAllDisplays` (older tests) skips the check.

## Full screen coordination

Main and Overlay coordinate, but neither uses Electron native fullscreen:

- Overlay window geometry remembers compact bounds without the onboarding reserve, derives the matching display bounds, forces visible/topmost/focus, emits the mode, and interpolates `x/y/width/height` every 16 ms for 280 ms, or applies final bounds immediately under reduced motion.
- Overlay receives the mode, switches CSS data attributes, updates button copy, closes settings, controls toolbar visibility, and disables geometry transitions under reduced motion. It does not renegotiate the camera track.
- Exit reverses the bounds animation and only then restores requested visibility and topmost behavior.
- `before-input-event` in main and renderer key handling both recognize Escape, providing a native-side fallback.

## Scene flow

Scene writes and imports run in main so file dialogs and Preferences remain privileged. Renderers only send IDs/names or invoke import/export. The Scene library computes each result (next Preferences, active Scene, notice, and `announce`, the Scene name sent as the `scene:announce` event to a hidden screen-reader region, never drawn: ADR 0036); main only performs file I/O, applies Scene geometry, emits, and persists. Applying a visible compact Scene emits visual state before transitioning native bounds, allowing CSS surface geometry and BrowserWindow movement to change together; both complete immediately under reduced motion.

## Prompter link flow

`settings.prompterLink` starts the link at launch and every `updateState` patch that contains it turns the server on or off; the Overlay sends that patch from the toolbar button (its only control since ADR 0037) and renders the button from the next state through `prompterLinkView()`; `before-quit` closes it. A request passes the host, origin, method, content-type, size, and parse checks (`parseCue()`, `parseSceneSave()`, `parseSmallSize()`) inside `prompter-link.js`; the two saving routes also refuse `Origin: null`. `prompter-control.js` then acts on it with main's live pieces (`geometry()`, and the Scene session's `state()` and `commit()`; main moves no window for these commits, since the control places it): a cue asks `cueAction()` what to do and applies it with `setFullscreen(true)`, the Scene library's `applyScene()` with the current work area followed by `showCompact()` (leaves Full screen), or a size and window position from `planCompactLayout()` around `targetBounds()` (in Full screen, `fullscreenReturnBounds()`: a position a Scene stored while in Full screen, else the place before Full screen, which is the real window place, so a hand drag whose `moved` event is late is not lost), on `currentWorkArea()` for a place name, the point's display for a point, and otherwise the display of those reference bounds (`workAreaFor`), committed like an ordinary settings patch and moved with `showCompact()`. "small" resolves to `prompterSmallSize`; a bare "small" that lands at the same size and place commits nothing, so the Active Scene stays. A Scene save plans the layout the same way, stores it with `saveLayoutScene()` (no eviction) and moves only with `apply`. The status `view` reads `targetBounds()` and `isSettled()`, so the prompter sees where the window is heading and when it has arrived. Tray, shortcut and Inline settings Scene applies pass the work area too, so a layout Scene fits the current display from any entry point. Main's corner-resize handler also sets `prompterSmallSize`. A new bounds animation runs the finishing step of the one it replaces, so a burst of cues during the Full screen exit never leaves a stale saved Compact base; a Scene without a position applied during that exit still goes to the saved base. Turning the link off before its port opened leaves that server to close in its listen callback, and turning it on again before then reuses it, so two servers never race for the port. Every change still goes through `emitState()`, the tray refresh, and `saveSettings()`.

## Packaging and release flow

`npm ci` restores the exactly pinned lockfile. `npm test` runs before each CI platform build; Windows also runs the Playwright Electron smoke and uploads its screenshots. Electron Builder creates Windows x64 NSIS/portable outputs and macOS arm64/x64 DMG/ZIP outputs. A tag beginning with `v` makes the release job merge artifacts and create a GitHub release, but only if the tag is exactly `v<version>` and there is exactly one dated `docs/verification/runs/<date>-v<version>-go.md` with the lines `- **Decision:** Go` and `- **Version:** <version>`; otherwise `npm test` fails and nothing publishes. Code signing discovery is disabled; the macOS identity is explicitly null.

## Architectural constraints worth preserving

- Main owns all native and filesystem capabilities.
- Renderer input is untrusted: every channel checks its sender and arguments, and settings patches are sanitized as a full snapshot.
- Camera frames stay in native video elements; no canvas/frame-copy loop is part of the retained design.
- Compact and Full screen use one stable Camera quality profile; Full screen and Scene transitions reuse the camera stream, Full screen without applying track constraints, a Scene only when its Camera quality differs from the running one.
- Temporary presentation state is distinct from reusable Scene state.
- Direct manipulation owns Overlay size/position and camera framing; settings do not duplicate Size/Zoom sliders.
- `presets` remains the storage key even though the product term is Scene.
- Every Preferences implementation passes `test/fixtures/preferences/`.
