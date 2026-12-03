# Verification run: Rust app 0.1.0, Mac Full screen toolbar shown without waiting for the display link — 2026-12-03

- **Commit:** the commit that adds `show_soon` to `rust/app/src/mac_overlay.rs` on `build/tools-393-camframe-rebuild-the-whole-app-in` (after `6000e78`)
- **Version:** 0.1.0 (unchanged; not released)
- **Observer:** agent (Claude Opus 5.5)
- **Environment:** Linux 7.0 for the local checks; GitHub's macOS ARM and Intel runners and windows-latest for the CI jobs
- **Cameras:** none (synthetic test pictures in CI)
- **Related change/PR:** PR #77, Orbit TOOLS-393; `2026-12-03-rust-mac-repaint-after-move.md` (the first fix and the runs counted here), `2026-12-02-rust-v0.1.0-no-go.md` (check 7)

## What changed

Mac only in effect. After `c251e3b` the Escape repaint passed in every arm64 run, but the Full screen toolbar check failed in five of the twelve arm64 runs up to `6000e78` (one round in six each; both attempts of the Release Rust app run [47009574463](https://github.com/techiesreviews/camframe/actions/runs/47009574463) on `6000e78`): 400 ms after the pointer reached the top of the screen the toolbar was not drawn. Showing or hiding that toolbar changes only the picture, not the window size, so it got none of the forced displays a move gets and waited for GPUI's display link, the same link that stalled after moves.

Now `overlay.rs` calls `platform::show_soon` when the Full screen toolbar appears or hides. On the Mac (`mac_overlay.rs`) it displays the window 40, 150 and 500 ms later, like after a move, and stops if a resize starts meanwhile. On Windows it does nothing (`win32_overlay.rs`).

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `kit unit` | Pass | 522 tests: 520 pass, 2 skipped | |
| `cargo fmt --check` (rust/) | Pass | | |
| `cargo check -p camframe-rust` on Linux | Pass | | compiles the Windows stub, not the Mac code |
| Mac build and the Full screen toolbar check | Pending | | the Mac CI jobs on this commit |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| 7. Full screen and back on a person's Mac show the live camera straight away | Not run | still waits for Lex (see the No-go run) |

## Regressions and surprises

- The cause of the late toolbar is inferred (the display link not handing out a frame after a change), not traced.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** a fix for a CI check; the release stays No-go until Lex accepts checks 1 to 7 by name (`2026-12-02-rust-v0.1.0-no-go.md`)
- **Known exceptions accepted by:** none added
- **Follow-ups:** record the Mac CI result of this commit; Lex tries the new Mac build (check 7)
