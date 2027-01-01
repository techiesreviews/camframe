# CamFrame

CamFrame puts your live camera in a movable shape above other windows. It runs on Windows and macOS (beta).

[Download CamFrame for Windows or Mac](https://github.com/techiesreviews/camframe/releases/tag/rust-v0.1.2).
Choose Setup or Portable for Windows, or the [Mac download for your processor](rust/README.md#macos-first-start).
The files still say "CamFrame Rust". They are unsigned, so your computer may warn you on first launch.
The 0.1.2 page is older than this change and still calls 0.9.0 the main download. GitHub's Latest label is still on 0.9.0 too.

## Moving from 0.9.0

CamFrame is now the [Rust app](rust/README.md). The Electron app is retired. Its downloads remain available, but it gets no more features or fixes.

1. Quit 0.9.0 from the tray or menu bar. Install the new app beside it. Only one app can use the Prompter link and the same shortcuts at a time.
2. Start CamFrame Rust. If it has no settings file yet, it copies the old app's valid `preferences.json` once, including Scenes, framing, position and Prompter settings. It leaves the original alone and skips the old backup. If you already tried Rust, it keeps your Rust settings. Later changes stay separate.
3. Check your camera, Scenes and shortcuts. The camera may need selecting again if its name changed or two devices share a name. The copy keeps your camera border. New installs start without one. Settings from an earlier Rust test build reset the border once. Saved Scene frames stay intact. The camera starts visible and on top.
4. Once everything works, uninstall 0.9.0. If it still opens with Windows, disable its old entry in Startup apps. CamFrame Rust leaves that entry alone.

## Features

- Choose a camera from the devices CamFrame detects.
- Circle, rounded square, portrait, and landscape shapes.
- Drag the overlay to move it.
- Resize from any corner while preserving the selected shape's aspect ratio.
- Click the crosshair to drag the picture inside its crop, scroll to zoom and double-click to reset.
- Animated fullscreen mode with `Esc` to restore the previous size and position.
- Adjustable frame width, camera quality, and mirroring.
- Keep the camera above other windows or turn Always on top off.
- Hover toolbar with Inline settings for Camera, Style, and Scenes. Scenes show as a list or a grid of small screens; the Scene on camera saves your changes by itself, with Undo for 10 seconds. New installs start with "Small bottom" and "Big right".
- Open controls from the tray or press `Ctrl+Shift+C` on Windows or `Cmd+Shift+C` on Mac.
- Open four tips on camera, shape, framing and Scenes from Help in the tray or menu bar.
- Remembers the selected camera, crop position, appearance, and screen position.
- Optional Prompter link: the Techies prompter can switch CamFrame to full screen, to the small view in a corner, or to a saved Scene when you reach a cue line in your script. Off until you turn it on.

## Prompter link (optional)

CamFrame can follow the camera cues in your prompter script, so you don't have to press shortcuts while you talk.

**Turn it on**

1. Hover over the camera and click **Prompter link** (the scroll icon). Green means ready. Orange means the link could not start.
2. In [Prompter](https://prompter.techies.tools), turn on **CamFrame link**. Check that it connects.
3. The first time, Chrome may ask whether the prompter may reach apps on this device. Allow it.

Click the scroll button again to stop. With the link off, CamFrame closes port 47833.

**Cue cheat-sheet** (write these as reminder lines in your script, in square brackets; capitals don't matter)

| In your script | CamFrame does |
| --- | --- |
| `[Face full]` | Full screen (or the Scene chosen for "Face full" in an older version) |
| `[Face small]` | The stored small size, where the camera was (or the place or Scene chosen for "Face small" in an older version). The small size is the size you last set by resizing CamFrame by hand; a larger layout never changes it |
| `[Face small, bottom right]` | Small camera in that corner of the screen it is on. Places: top left, top right, bottom left, bottom right, left, right, center |
| `[Face: Demo]` | Your saved Scene called "Demo" (its size and place; a Scene saved in CamFrame also brings back its look, a layout Scene saved by the prompter keeps the camera's current look) |

For the two livestream layouts (a larger camera on the right, and the small camera bottom-right) saved as layout Scenes that keep the camera's look, see [docs/prompter-link-api.md](docs/prompter-link-api.md).

You can put a cue after other words, like `[Share screen. Face small.]` or `[Stop share. Face full.]`. The cue fires once when that line reaches the prompter's reading line, and again if you scroll back above it and read it again.

**Defaults**: `[Face full]` goes Full screen, `[Face small]` uses the stored small size where the camera was, and places keep the camera 32 px from the screen edges. These have no controls any more; a choice made in an older version is kept. At the top places the camera sits a little lower, so its toolbar stays on screen.

**Good to know**

- The link moves and resizes CamFrame's own camera view, can save layout Scenes and the small size, and lets the prompter read your camera's name and your display layout. CamFrame does not record or stream. A saved Scene can switch to its saved camera.
- It works only on this computer: CamFrame listens on `127.0.0.1` port 47833 and also accepts requests from [local tools and permitted pages](docs/prompter-link-api.md). Your script never leaves the prompter; only the short cue does.
- Use Chrome or Edge for the prompter. Safari may refuse to reach apps on this computer.
- If another app uses port 47833, close it, then switch the link off and on.

## Run locally

On Windows or macOS with Rust installed, run `cargo run --manifest-path rust/Cargo.toml -p camframe-rust`.
Allow camera access when asked. On Windows, check **Settings > Privacy & security > Camera** and allow desktop apps.

See the [Rust guide](rust/README.md) for builds, keyboard controls and checks, and the [documentation map](docs/README.md) for design decisions and the Electron reference.

## Try the newest test build

For unsigned Windows and Mac downloads, sign in to GitHub and open [the latest finished test build](https://github.com/techiesreviews/camframe/actions/workflows/dev-test-build.yml?query=branch%3Adev). Pick a download from the list on the run page. A red cross can mean that only some builds succeeded.

When the files on `dev` match a successful pull request build, the list links straight to those downloads. Otherwise GitHub builds them again. GitHub keeps downloads for 90 days from the original build. Test filenames start with `Test-` and the build time in UTC. The version inside stays the same until a release.
