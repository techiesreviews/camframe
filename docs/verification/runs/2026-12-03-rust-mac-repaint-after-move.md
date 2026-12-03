# Verification run: Rust app 0.1.0, Mac picture shown once a move settles — 2026-12-03

- **Commit:** `c251e3bd268fa495294c7d8cfe51db8b98daf880` on `build/tools-393-camframe-rebuild-the-whole-app-in`
- **Version:** 0.1.0 (unchanged; not released)
- **Observer:** agent (Claude Opus 5.5)
- **Environment:** Linux 7.0 for the local checks; GitHub's macOS ARM and Intel runners and windows-latest for the CI jobs, Rust 1.98.1
- **Cameras:** none (synthetic test pictures in CI)
- **Related change/PR:** PR #77, Orbit TOOLS-393; `2026-12-02-rust-v0.1.0-release.md`, `2026-12-02-rust-v0.1.0-no-go.md` (check 7); variant H in `../../experiments/2026-11-21-rust-gpui-bubble-macos.md`

## What changed

Mac only (`rust/app/src/mac_overlay.rs`). After a window resize the app used to force a display of GPUI's Metal layer at once, then again 150 ms and 500 ms later. The animated switch to Full screen and back resizes the window on every display frame, so it forced about 17 displays per switch, each replacing GPUI's display link. Now the first forced display comes 40 ms after the resize, so the next step of a running animation supersedes it and the animation draws through the display link; only the last step is displayed, at 40, 150 and 500 ms. A move without animation (Reduce Motion, drag, resize handles) gets its first display 40 ms later than before. Windows and the CI checks are unchanged.

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `kit doctor` | Pass | 12/12 checks | |
| `kit unit` | Pass | 522 tests: 520 pass, 2 skipped | |
| `cargo fmt --check` (rust/) | Pass | | |
| `cargo check --target aarch64-apple-darwin` on Linux | Blocked | | the `objc_exception` build script needs Apple's C compiler; the Mac CI jobs build and check the code instead |
| compile-time asserts in `mac_overlay.rs` | Pass (in the Mac builds) | 3 asserts | the times rise, and the first is over two frames at 60 Hz and at most 50 ms |

## Build and artifact checks

| Target/check | Result | Artifact/hash/notes |
| --- | --- | --- |
| Rust app (macOS), push | Pass (arm64 and x64) | [47001540111](https://github.com/techiesreviews/camframe/actions/runs/47001540111); arm64 Full screen repaint per round, ms after the click: 947, 887, 897, 917, 903, 928 |
| Rust app (macOS), PR #77 | Pass (arm64 and x64) | [47001545465](https://github.com/techiesreviews/camframe/actions/runs/47001545465); arm64: 959, 885, 928, 903, 1024, 881 |
| Release Rust app, PR #77 | Pass (hold, Windows, macOS; publish skipped) | [47001545266](https://github.com/techiesreviews/camframe/actions/runs/47001545266); arm64: 981, 931, 993, 1028, 1010, 892 |
| Rust app (Windows), push and PR | Pass | [47001540161](https://github.com/techiesreviews/camframe/actions/runs/47001540161), [47001545353](https://github.com/techiesreviews/camframe/actions/runs/47001545353) |
| checks, PR | Pass | [47001545302](https://github.com/techiesreviews/camframe/actions/runs/47001545302) |

- In every arm64 round the camera filled the corners at the first capture (about 1 s after the click is when the check first looks); no round reached the 2.5 s wait and none gave up (`fullScreenRepaintMs` in `benchmark.json`, no `gaveUpMs`). Every Escape repainted the Compact camera within the check's 400 ms.
- Before this change the arm64 job failed in all seven runs since `01addc9` (see the release run). The check itself, `rust/scripts/verify-macos.swift`, did not change.
- New download sizes and SHA-256 are in the release run's table.

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| 7. Full screen and back on a person's Mac show the live camera straight away | Not run | CI only, above; still waits for Lex (see the No-go run) |

## Regressions and surprises

- None in CI. The cause of the stalls is inferred (displays replacing the display link on every animation step, most likely leaving no drawable free for one of them), not traced.
- The Windows downloads have new SHA-256 values although no Windows code changed; the Rust release build is not byte-for-byte reproducible between runs.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** a fix and its CI evidence for check 7; the release stays No-go until Lex accepts checks 1 to 7 by name (`2026-12-02-rust-v0.1.0-no-go.md`)
- **Known exceptions accepted by:** none added
- **Follow-ups:** Lex tries the new Mac build, switching to Full screen and back with Escape (check 7)
