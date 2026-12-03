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
| Rust app (macOS), PR #77, on `ab17d52` (docs only) | Pass (arm64 and x64) | [47004499193](https://github.com/techiesreviews/camframe/actions/runs/47004499193); arm64: 953, 920, 918, 898, 964, 1010 |
| Release Rust app, PR #77, on `ab17d52` | Fail (macOS arm64 only) | [47004498832](https://github.com/techiesreviews/camframe/actions/runs/47004498832); arm64: 947, 923, 892, 903, 948, 934; round 1: "Full screen reuses a scaled Compact scene instead of repainting the toolbar and camera" (see below) |
| Rust app (macOS), PR #77, on `6156798` (docs only) | Pass (arm64 and x64) | [47006186201](https://github.com/techiesreviews/camframe/actions/runs/47006186201); arm64: 992, 901, 917, 906, 925, 951 |
| Release Rust app, PR #77, on `6156798` | Fail (macOS arm64 and Windows) | [47006186329](https://github.com/techiesreviews/camframe/actions/runs/47006186329); arm64: 920, 897, 900, 884, 922, 900; round 2: the same toolbar failure. Windows: the 0.9.0 (Electron) side of the look comparison timed out waiting for the Style tab of its settings to become visible; no Rust or Windows code changed |
| Rust app (macOS), PR #77, on `cc30735` (docs only) | Fail (macOS arm64 only) | [47007779735](https://github.com/techiesreviews/camframe/actions/runs/47007779735); arm64: 916, 917, 1226, 887, 912, 866; one round: the same toolbar failure |
| Release Rust app, PR #77, on `cc30735` | Pass (hold, Windows, macOS; publish skipped) | [47007779809](https://github.com/techiesreviews/camframe/actions/runs/47007779809) |
| Rust app (macOS), PR #77, on `6000e78` (docs only) | Pass (arm64 and x64) | [47009574409](https://github.com/techiesreviews/camframe/actions/runs/47009574409) |
| Rust app (Windows), PR #77, on `6000e78` | Pass | [47009574655](https://github.com/techiesreviews/camframe/actions/runs/47009574655) |
| Release Rust app, PR #77, on `6000e78`, attempts 1 and 2 | Fail (macOS arm64 only, both attempts) | [47009574463](https://github.com/techiesreviews/camframe/actions/runs/47009574463); one round in each attempt: the same toolbar failure; hold, Windows, macOS x64 and the release records passed. An attempt to fix it made things worse and was undone (`2026-12-03-rust-mac-toolbar-repaint.md`) |

- In every arm64 round the camera filled the corners at the first capture (about 1 s after the click is when the check first looks); no round reached the 2.5 s wait and none gave up (`fullScreenRepaintMs` in `benchmark.json`, no `gaveUpMs`). Every Escape repainted the Compact camera within the check's 400 ms.
- Before this change the arm64 job failed in all seven runs since `01addc9` (see the release run). The check itself, `rust/scripts/verify-macos.swift`, did not change.
- The `3da2f53` downloads are recorded in the release run. The current downloads, from the push runs of `c251e3b` above:

| File | Bytes | SHA-256 (branch build, `c251e3b`) |
| --- | --- | --- |
| `CamFrame-Rust-Setup-0.1.0-Windows-x64.exe` | 2,454,466 | `4bf863b68874ed5d42d971e284a16a323025891ac48a1bab72eabff7a33b518f` |
| `CamFrame-Rust-Portable-0.1.0-Windows-x64.exe` | 7,953,920 | `0b876cc71510e367ce795a6c77ece3ee7d3dc365d7f4648d7bb1d23b7563efba` |
| `CamFrame-Rust-0.1.0-macOS-arm64-beta.dmg` | 3,934,862 | `eb1ea73dc89e701f537db27d8edc2ff0213a4436a049d217bd91072046743217` |
| `CamFrame-Rust-0.1.0-macOS-arm64-beta.zip` | 3,496,270 | `f554a95e72f1ce60827ea6471e9929664a083432d1b61e60dd9ba1fd31d99b4d` |
| `CamFrame-Rust-0.1.0-macOS-x64-beta.dmg` | 4,335,069 | `ab485746a2edfc8b6b3448368ee1d97e643414c6f861b4e48ccd3900971135b1` |
| `CamFrame-Rust-0.1.0-macOS-x64-beta.zip` | 3,831,076 | `c06ac4076070765eb129d7fdf9118b056dcbba40ea114f29e4791d410368e39a` |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| 7. Full screen and back on a person's Mac show the live camera straight away | Not run | CI only, above; still waits for Lex (see the No-go run). Later: Lex accepted it on 2026-12-03, see `2026-12-03-rust-v0.1.0-go.md` |

## Regressions and surprises

- The toolbar in Full screen sometimes comes late on arm64. In five of the twelve arm64 runs of this code up to `6000e78` (one round in six each; both attempts of the `6000e78` Release run count), the check moved the pointer to the top of the screen and, 400 ms later, the toolbar was not drawn yet while the camera was live (`fullscreen-toolbar.png` in the `ab17d52` run, `fullscreen-toolbar-round-2.png` in the `6156798` run: blue camera where the dark toolbar belongs; the `cc30735` Rust app (macOS) run and both attempts of the `6000e78` Release run failed on the same check). It is not new: the Release Rust app run on `12bef26`, before this change, failed on the same check ([46981163487](https://github.com/techiesreviews/camframe/actions/runs/46981163487)). Showing the toolbar is not a resize, so it gets none of the forced displays above and waits for the display link; the cause is not traced. Every Escape in these runs repainted the Compact camera, and every round filled the corners at the first capture. A Mac try covers it with check 7.
- The cause of the stalls is inferred (displays replacing the display link on every animation step, most likely leaving no drawable free for one of them), not traced.
- The Windows downloads have new SHA-256 values although no Windows code changed; the Rust release build is not byte-for-byte reproducible between runs.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** a fix and its CI evidence for check 7; the release stays No-go until Lex accepts checks 1 to 7 by name (`2026-12-02-rust-v0.1.0-no-go.md`). Later: Lex accepted checks 1 to 7 on 2026-12-03, and the release is Go (`2026-12-03-rust-v0.1.0-go.md`)
- **Known exceptions accepted by:** none added
- **Follow-ups:** Lex tries the new Mac build, switching to Full screen and back with Escape (check 7)
