# Product specification: CamFrame unreleased after v0.4.3

> This guide describes the retired Electron app. See [CamFrame in Rust](../rust/README.md) for the current app and [ADR 0053](adr/0053-retire-electron.md) for what stays.

## Product promise

CamFrame is a small Electron desktop application for Windows and macOS that keeps a live camera surface available as a movable presentation layer above other applications. The product favors direct manipulation and unobtrusive controls over a conventional, permanently visible application window.

This specification describes the current working tree based on git commit `fe8e6c6`, plus the unreleased onboarding, accessibility, settings-surface, and stable Camera quality decisions accepted through ADR 0026. “Must” statements are reconstruction requirements. Evidence is source inspection unless a verification reference is given.

## Reachable surfaces

### Overlay

The Overlay is the primary and only reachable application surface. It is a frameless, transparent, fixed-size native window that:

- starts visible and always on top on every launch, regardless of the previous session's visibility/topmost values;
- runs once: starting CamFrame again shows the running camera, also when it was hidden, and starts no second one (ADR 0050);
- is hidden from the taskbar and, on macOS, from the Dock;
- contains one visible camera video, an optional second video using the same stream for Progressive blur, a six-button hover toolbar, four resize handles, Inline settings, versioned onboarding, status text, and temporary Scene notices;
- normally ignores mouse events while forwarding pointer movement, then becomes interactive while its controls or direct-manipulation modes are active;
- keeps background throttling disabled so the camera renderer continues while unfocused.

The toolbar order and actions are:

1. Quit CamFrame.
2. Enter or exit Full screen.
3. Cycle shape: Circle → Square → Portrait → Wide → Circle.
4. Enter or exit camera-framing mode.
5. Turn the Prompter link on or off.
6. Open or close Inline settings.

The normal toolbar is 234 px or the camera width minus 8 px, whichever is smaller. It is 44 px high, centered over the camera, and positioned 22 px from the top of the outer window. In framing mode it expands up to 240 px to show the zoom value.

### Inline settings

Inline settings open over the Overlay and use three mutually exclusive sections:

- **Camera**: camera device; one Camera quality used in Compact and Full screen; Mirror camera; Always on top.
- **Style**: frame effect and contextual effect controls; frame width.
- **Scenes**: only Scenes (a list or a grid of small screens, a Save look slot, rename, delete with Undo, Undo after a change, reorder) and Import/Export (ADR 0037). Start at login, the shortcut reference and the Prompter link section are gone; the toolbar's Prompter link button is the link's only control.

Camera is the default section. Opening settings keeps the Overlay interactive. Applying, saving, renaming, deleting, undoing or reordering a Scene keeps Inline settings open; Escape cancels a rename or save in progress, else closes them.

### Onboarding and Help

The four-step tour opens only from Help. Camera startup leaves it closed. It covers camera access and selection, moving/resizing the Overlay, manual camera framing, and Scenes.

- Every step first paints against the unchanged six-button Toolbar with settings closed and framing off. The coach mark points to Settings, Shape, Crosshair, or Settings again.
- The current target keeps the Toolbar's real hover colors for the duration of its step, in addition to the orange target outline. The header says only “Getting started”; four orange/neutral line segments provide visible progress while progressbar semantics expose the numeric step to assistive technology.
- Coach marks are modeless and the highlighted control remains operable. After the coach mark has been eligible to paint, Camera and Scenes steps automatically open Inline settings with the matching section selected. After 320 ms, Shape and framing use an `aria-hidden`, non-interactive ghost mouse to demonstrate the live control.
- Shape performs three automatic clicks through real shapes. Hovering, focusing, or clicking Shape stops the animation and hands over at the current shape. Framing demonstrates pan, scroll zoom, and reset; entering the Camera/Crosshair or attempting real interaction stops it and hands over with framing active at the current crop/zoom.
- Advancing or dismissing without takeover restores the values from before the automatic demo. Hover/focus/interaction adopts the demonstrated state, so it survives later navigation. Reduced-motion users receive no automatic Shape/framing motion.
- Advancing or returning resets settings/framing opened for the demonstration before displaying the next coach mark. Explicit changes to camera, Scene, crop, zoom, shape, size, or Overlay position are retained.
- Opening and step changes move focus to the current coach-mark heading. `Tab` may leave the coach mark to reach the demonstrated UI. During the framing demonstration, clicking Crosshair again or pressing `Escape` exits framing while keeping the guide open; otherwise `Escape` dismisses the tour. Closing restores the invoking element when one exists.
- Skip and final completion both persist onboarding version 1 globally. The completion field is not captured by Scenes.
- Existing Preferences documents that predate schema 12 migrate as completed, so existing users are not interrupted.
- Tray “Help & onboarding” shows the Overlay, focuses it, and reopens the guide without clearing completion state.
- The coach mark occupies a temporary 220 px transparent reserve added above the compact Overlay. The renderer shifts all ordinary content down by the same amount inside the enlarged native window, preserving the Toolbar, Camera, resize handles, and Inline settings at their established screen coordinates. The coach mark ends 12 px above the unchanged six-button Toolbar. If the user opens Camera or Scenes, Inline settings starts 12 px below the Toolbar and scrolls in the remaining space. Opening and closing the tour must not produce an intermediate frame in which the ordinary UI jumps.
- The Scenes step explains that each Scene retains its selected camera source, screen position, shape, framing, and style. The opened Scenes panel provides the complete controls.

## Camera behavior

- Only video is requested; audio is always disabled.
- Device choice uses an exact `deviceId` when one is saved. If the device does not exist when CamFrame opens it for the first time, CamFrame clears the selection and retries the default camera.
- Unlabeled video inputs are displayed as `Camera N`.
- The renderer reuses the active stream when the requested ID already resolves to the active physical device.
- The video uses `object-fit: cover`; camera framing changes transform scale/origin rather than the native Overlay bounds.
- The track content hint is `motion` when supported.
- A first request that is overconstrained is retried without the 30 fps minimum.
- A camera that drops out while CamFrame runs (cable or capture card) leaves no frozen picture: "Your camera was disconnected. CamFrame will show it again when it is back." shows at once and CamFrame tries the same camera again every second until it is back. For "Default camera" that is the device that opened. It never changes to another camera by itself. Once the lost camera is gone from the camera list, no camera shows as chosen; any other one can be picked while CamFrame waits.
- That message stays until the picture is back or another message is true: permission is refused, another app holds the camera, or another camera is chosen.
- A camera that is busy, brings no live picture or fails for another reason at the start is tried again in the same way. A default camera that fails before it opens has no known device, so the system default is asked for again. Choosing another camera or quitting ends the wait. A refused permission is not retried.
- Permission blocked, device busy, and generic failures have distinct status messages. Permission recovery copy names Windows Settings/desktop-app permission on Windows and System Settings/CamFrame permission on macOS.
- Device changes trigger a fresh enumeration.

Camera quality is one setting shared by Compact mode and Full screen. It defaults to 720p (1280×720), offers 480p, 720p, 1080p, and 2160p, and requests at least 30 fps while preferring 50 fps or faster modes without ever setting a frame-rate ideal or maximum (ADR 0028); the overconstrained retry may omit the minimum. Changing modes never calls `MediaStreamTrack.applyConstraints()`. A user Camera quality change is serialized on the existing stream. Changes made in one go or while a switch is in progress collapse into one switch to the latest choice, and none when that choice is the mode the camera runs at; a choice made while the camera starts is applied before the camera is shown. An unsupported profile leaves the current working track in place and is not tried on that camera again until it restarts.

## Compact-mode geometry and manipulation

`size` is the long/base dimension and is clamped to 180–640 px.

| Shape | Camera width | Camera height | CSS corner treatment |
| --- | --- | --- | --- |
| Circle | `size` | `size` | 50% |
| Square (`rounded`) | `size` | `size` | 16% |
| Portrait | `0.75 × size` | `size` | 12% |
| Wide (`landscape`) | `size` | `0.5625 × size` | 12% |

The transparent native window reserves 18 px on the left/right, 84 px above, and 18 px below the camera surface. At the default 288 px Circle this makes the outer window 324×390 px.

- Dragging the camera surface moves the native Overlay by polling the global cursor every 16 ms.
- Four 14 px corner handles resize while preserving aspect ratio and anchor the opposite corner.
- Shape, size, position, and frame-effect changes may reapply native bounds. Resolution, framing, mirror, and topmost changes must not resize the window.
- The Overlay can never be lost off screen (ADR 0038). At startup, whenever it is shown, and when a display is added or removed, changes resolution or scale, or the laptop docks, an Overlay with less than half of the window or of its camera on a connected display moves to the bottom right of the main display, Corner margin (32 px by default) from its edges, at the same size. A Full screen Overlay on a display that is gone covers the nearest display. Places stay absolute screen points, so a camera parked half over an edge on purpose stays there.

## Camera framing

Camera framing is active only after selecting the target/crosshair tool.

- Drag pans the crop origin from 0–100% on each axis.
- Horizontal movement reverses when Mirror camera is enabled so manipulation follows the visible image.
- Scroll changes zoom in stable 5% steps from 100–250%.
- Double-click restores 100% zoom and a centered `{x: 50, y: 50}` crop.
- The visible camera and Progressive blur source receive the same transform and origin.
- Camera framing never moves or resizes the Overlay.

## Frame and effects

- Frame is a solid inner border, 0–12 px, default 0 px, default color white.
- None is the default frame effect.
- Glow uses a six-digit hex color, strength 10–100%, and spread 4–18 px. Defaults: orange `#fb923c`, 90%, 13 px.
- Progressive blur uses the live camera as its source, blur 4–18 px, opacity 10–100%, and saturation 1.18. Defaults: 12 px and 72%.
- Effect controls are contextual. Glow alone shows the in-app hex editor and six swatches. Progressive blur shows no artificial color.
- Effects render outside the camera surface and are disabled in Full screen.
- Edge bloom is intentionally absent.
- Border color remains accepted in Preferences and Scenes for compatibility, but Inline settings exposes frame width only.

## Full screen

- Full screen uses the entire display matching the compact Overlay's saved bounds, not the display work area.
- The app does not use Electron's native fullscreen mode; it animates native bounds over 280 ms with cubic ease-in-out unless reduced motion is active, when it applies final bounds immediately.
- Renderer camera geometry transitions over the same 280 ms to an unrounded, display-filling surface, or changes immediately under reduced motion.
- Full screen is always visible, topmost, focused, and interactive. `Esc`, the toolbar button, or `Ctrl/Cmd+Shift+F` exits.
- Entering or leaving Full screen preserves the current camera track profile; only window and renderer geometry change.
- Compact bounds, requested visibility, and topmost preference are restored after the exit animation.
- The toolbar appears on entry and hides after 200 ms of inactivity. Its invisible recovery hotspot is the toolbar rectangle plus 12 px. Settings, framing, and resizing keep it visible.
- Compact chrome is hidden immediately while the native window shrinks on exit.

## Scenes and presentation controls

The UI calls saved layouts **Scenes** while persistence uses `presets`.

- At most six Scenes exist, in user-controlled order.
- A Scene saved on a display that is gone, or at a higher resolution, opens on screen: when less than half of it would be visible, its place is kept wholly on the display nearest where it was saved. The Scene keeps its saved place, so it opens there again once that display is back.
- A new installation, and an older Preferences file (schema below 15) without Scenes, start with two layout Scenes: **Small bottom** (288 px, bottom right) and **Big right** (540 px, right), planned on the display the Overlay is on. A file with Scenes keeps exactly those. Full screen is not a Scene.
- Saving captures camera identity/label, shape, size, Camera quality, frame/effect styling, mirror, camera zoom/crop, and compact Overlay position.
- Saving does not capture visibility, Always on top, the Scenes view, current Full screen state, active Scene, or other Scenes.
- **Save look** saves the live look as a new Scene with the next number and puts it on camera. With no Scenes it is the only slot ("Save the live look as scene 1"); at six Scenes it says "Full". A case-insensitive name match replaces that Scene (the check button then says "Replace").
- **Autosave** (ADR 0037): the active Scene follows the live look. A hand change (Inline settings, Shape, dragging, a corner resize) is saved into it at once and it stays active; its number flashes a green check. The camera and its quality are not followed. A layout Scene becomes an exact Scene on its first hand change. A Prompter link cue that moves the camera clears the active Scene instead, and onboarding demo steps are never saved into it.
- **Undo** shows on the active Scene for 10 seconds after its last change (a line runs out); Undo or Ctrl+Z (on the Scenes tab) puts the Scene's look and the live look back as they were when the Scene went on camera, keeping a rename. Switching Scenes or saving over it on purpose ends it.
- **Delete** (trash, Delete key) needs no confirmation: the Scene's place shows "<name> deleted" with Undo for 6 seconds (Ctrl+Z too), which puts it back in its place, on camera with its look if it was.
- **Rename** (pencil, F2) keeps the look; a name another Scene has is refused on the field.
- **Tiles** draw the camera at its real place, size and shape with its glow or border, on a small 16:9 screen; hovering shows shape, size, place and frame. The list shows the same as text.
- Keyboard: arrows move between Scenes (all four in the grid), Enter applies, F2 renames, Delete deletes, Ctrl+Z undoes, Alt+arrow moves a Scene one place, Escape cancels or closes. Scenes can also be dragged into a new order.
- Applying a Scene immediately applies its settings, draws nothing on the camera (the Overlay is what gets captured on stream; saving a Scene is silent too; screen readers still hear the name through a hidden live region, ADR 0036), and animates compact bounds when visible unless reduced motion is active.
- Reordering controls the numeric direct-shortcut order.
- Export writes a versioned JSON document. Import accepts that document, a legacy `presets` property, or a bare array, then merges by ID or case-insensitive name without deleting unrelated local Scenes or exceeding six. The Import and Export buttons show the result on themselves ("Imported 2", "Not imported"); nothing is drawn on the camera. In the Rust app a line below the buttons says how many Scenes did not fit.
- Full screen is transient and is not entered/exited by applying a Scene.

Presentation entry points:

| Entry point | Behavior |
| --- | --- |
| `Ctrl/Cmd+Shift+C` | Show Overlay and open Inline settings |
| `Ctrl/Cmd+Shift+H` | Show/hide Overlay |
| `Ctrl/Cmd+Shift+F` | Enter/exit Full screen |
| `Ctrl/Cmd+Shift+P` | Apply next Scene, wrapping to the first |
| `Ctrl/Cmd+Shift+1`…`6` | Apply the Scene in that ordered slot |
| Tray “Show camera” | Toggle Overlay visibility |
| Tray “Scenes” | Apply a Scene and indicate the active one |
| Tray “Open controls” / double-click | Show Overlay and open Inline settings |
| Tray “Help & onboarding” | Show/focus Overlay and reopen onboarding |
| Tray “Quit CamFrame” | Quit process |

## Prompter link

An optional link that lets the Techies teleprompter (https://prompter.techies.tools, a local copy, or a file:// copy), or any other local tool (ADR 0040), switch CamFrame's view when the prompter's reading line reaches a camera cue line such as `[Share screen. Face small, bottom right.]`. It changes only the view CamFrame already offers (Full screen, Compact size/position, a Scene); it can also save layout Scenes and the small size (ADR 0035), but it never records, streams, or changes the camera itself (ADR 0031).

- Off by default. Turning it on with the toolbar's Prompter link button (scroll icon), its only control since ADR 0037, starts a tiny HTTP server bound to `127.0.0.1` only, on port `47833`. Turning it off, or quitting, closes the port. With it off nothing listens.
- The button is pressed while the link is on and shows a dot: green ready, grey starting, orange a problem. Its title and screen reader description say Off, On (waiting for prompter cues on port 47833), Starting…, or why it could not start (for example "Port 47833 is in use by another app."); turning the link off and on retries.
- Face full, Face small and Corner margin no longer have controls (ADR 0037). Their stored values and defaults still decide what the cues below do: a file that chose a Scene for Face full keeps that choice.
- **Face full** (cue `{size:"full"}`): Full screen by default, or a chosen Scene.
- **Small size**: "small" always means the stored small size, never the size the camera has now, so a larger Scene or cue never changes what "small" restores. Resizing the Overlay by hand sets it; Scenes and cues do not (ADR 0035).
- **Face small** without a place (cue `{size:"small"}`): by default "Same place" (leave Full screen back to the previous Compact position at the small size; in Compact mode, shrink or grow to the small size around the camera's centre, and nothing changes when it already has that size, also if it was dragged partly off the display; when it moves the camera, the whole window stays on the display, and the active Scene stays when the camera ends up at the same size and place), or one of the seven places at the small size, or a chosen Scene.
- **Face small at a place** (`position`: `top-left`, `top-right`, `bottom-left`, `bottom-right`, `left`, `right`, `center`): Compact mode on the display the Overlay is on now, keeping its shape, at the small size, with the camera surface **Corner margin** px (default 32, 0–160) from the edges it touches. The whole Overlay window stays inside the display's work area so the hover toolbar stays reachable; at the top places that puts the camera a little lower than the margin. The move animates like a Scene (immediately under reduced motion) and leaves Full screen first when needed. It is an ordinary position change: it is saved and clears the active Scene.
- **Scene** (`{scene:"Demo"}`): applies the saved Scene with that name (case-insensitive) like the Scene shortcuts do, and leaves Full screen for it (a Scene saved without a position returns to where the Overlay was before Full screen, at the Scene's size and shape). An unknown name is refused with an error and changes nothing.
- **Exact size and place** (API 2, `docs/prompter-link-api.md`): a cue may give a camera size in pixels (180–640) instead of "small", an exact screen point instead of a place, its own margin, and `withinRight` (keep the camera inside that share of the display's right side, shrinking it to fit). It does not change the small size. A size that cannot fit even at 180 px is refused and changes nothing.
- **Layout Scenes**: the prompter can save a named Scene that holds only a size and a place (for example "Live right large": 432 px, right, inside the right 30%). Applying it, from a cue, the tray, a shortcut or Inline settings, keeps the camera, shape, style and crop exactly as they are live and works the place out again on the current display. Saving never deletes a Scene: a seventh Scene is refused, and saving over an existing name needs an explicit replace. Pages that send `Origin: null` (a `file://` copy, or a sandboxed frame on any web site) may cue the view but not save.
- **Status**: the prompter can read what CamFrame shows (camera bounds, whether it is still moving, the size, the small size, the active Scene, the look and the Scenes) to check a cue worked.
- A Face full/Face small choice that names a deleted Scene falls back to its default.
- Requests are accepted only from the prompter's site, `http://localhost:*`, `http://127.0.0.1:*`, file:// copies and sandboxed frames on any web site (`Origin: null`: cues and a limited status, no saves), and local programs that send no `Origin`. This is open on purpose, so anyone can build tools on the link (ADR 0040). The `Host` must be `127.0.0.1:47833` or `localhost:47833`.

## Contrast and reduced motion

- The Overlay follows live OS/Chromium `prefers-reduced-motion`, forced-colors, and increased-contrast signals; neither preference is persisted or captured by Scenes.
- Reduced motion disables renderer animations and transitions for the whole Overlay, suppresses onboarding demonstrations, and makes Full screen and visible compact Scene bounds changes complete immediately at their final geometry.
- Turning reduced motion on during a native bounds transition finishes that transition immediately rather than leaving intermediate geometry.
- High contrast uses system colors and explicit borders for controls, settings, onboarding, status, and notices. Selected controls have a structural border/fill treatment, focused controls keep a separate outline, and the selected effect-color swatch shows a check mark.
- The Overlay exposes `data-reduced-motion` and `data-high-contrast` to its scoped visual descendants so future Custom effects can respond without receiving native APIs.

Global shortcut registration failures are not surfaced. Tray actions remain the visible fallback.

## Persistence and startup

Preferences are stored per OS user as `preferences.json` under Electron's `app.getPath('userData')`. Writes are debounced by 120 ms and forced synchronously before quit. Each write replaces the file in one step (a temporary file renamed over it; written in place only when Windows refuses the rename because another program holds the file) and keeps the previous complete file as `preferences.last-good.json`. A broken file loads that last good copy quietly (ADR 0039). A missing file, or a broken one with no good copy, falls back to defaults. A pre-schema-3 migration resets frame width and size. A schema-12 onboarding migration marks existing Preferences documents complete when the new field is absent. The schema-15 migration adds the starter Scenes to a file without Scenes and drops `launchAtLogin`.

Before every save, both apps read the primary file. A filesystem read failure other than a missing file stops the save and leaves the primary and last-good copy untouched, including Rust's startup frame migration (ADR 0044). A primary read error during loading makes that entire session read-only, even if access returns before quit, so fallback settings cannot replace the saved Scenes. Restart after access returns to recover the original Scenes and resume saving. The existing quiet load fallback stays the same; save failures are logged without a new notice or native error dialog.

Start at login is removed (ADR 0037). A packaged build whose loaded Preferences had it on turns the login item off once. The application remains alive with no normal windows because `window-all-closed` intentionally does nothing; the tray is the process anchor.

## Security and packaging constraints

- Both BrowserWindow definitions use context isolation, sandboxing, and no Node integration.
- The preload exposes a narrow IPC bridge; renderers do not receive `ipcRenderer` directly.
- Media permission is granted only to the Overlay web contents and only for `media`.
- The only network listener is the opt-in Prompter link: `127.0.0.1` only, view changes, layout Scene saves and the small size only, strict origin, host, and body checks, no logging (ADR 0031; the preview origin, ADR 0033; API 2, ADR 0035). It stays open on purpose to local programs, local pages, the prompter site and, for cues only, `Origin: null` pages, so anyone can build tools on it (ADR 0040).
- Release contents are limited to `src/**/*` and `package.json` inside ASAR, with English Chromium locale only.
- Windows targets are NSIS and portable executables. macOS targets are unsigned DMG and ZIP for Intel and Apple Silicon and include the camera usage description.
- GPU acceleration remains enabled.

## Explicit non-goals in this baseline

- Audio capture or recording.
- Streaming/virtual-camera output.
- Automatic face tracking.
- Cloud synchronization of Preferences or Scenes.
- More than six Scenes.
- Native signing/notarization.
- Edge bloom or a generic effect-strength control.
