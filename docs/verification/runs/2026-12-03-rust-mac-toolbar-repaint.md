# Verification run: Rust app 0.1.0, forced displays for the Mac Full screen toolbar, tried and undone — 2026-12-03

- **Commit:** `4e32015` adds `show_soon` (`rust/app/src/mac_overlay.rs`, called from `overlay.rs`, a no-op in `win32_overlay.rs`) on `build/tools-393-camframe-rebuild-the-whole-app-in`; the next commit returns those three files to `6000e78`, because the Mac CI got worse
- **Version:** 0.1.0 (unchanged; not released)
- **Observer:** agent (Claude Opus 5.5)
- **Environment:** Linux 7.0 for the local checks; GitHub's macOS ARM and Intel runners and windows-latest for the CI jobs
- **Cameras:** none (synthetic test pictures in CI)
- **Related change/PR:** PR #77, Orbit TOOLS-393; `2026-12-03-rust-mac-repaint-after-move.md` (the first fix and the runs counted here), `2026-12-02-rust-v0.1.0-no-go.md` (check 7)

## What changed

Mac only in effect. After `c251e3b` the Escape repaint passed in every arm64 run, but the Full screen toolbar check failed in five of the twelve arm64 runs up to `6000e78` (one round in six each; every run is linked in the build table of `2026-12-03-rust-mac-repaint-after-move.md`): 400 ms after the pointer reached the top of the screen the toolbar was not drawn. Showing or hiding that toolbar changes only the picture, not the window size, so it got none of the forced displays a move gets and waited for GPUI's display link, the same link that stalled after moves.

`4e32015` made `overlay.rs` call `platform::show_soon` when the Full screen toolbar appears or hides. On the Mac (`mac_overlay.rs`) it displayed the window 40, 150 and 500 ms later, like after a move, and stopped if a resize started meanwhile. On Windows it did nothing (`win32_overlay.rs`). A review then found that a pointer going in and out of the toolbar could keep several sets of displays running; a counter so only the latest call keeps its displays was written but never pushed, because the CI result below came first. The experiment file records the attempt as variant I, rejected.

The next commit removes `show_soon` and returns the three files to `6000e78`, so the app is again the code the twelve arm64 runs counted above tested.

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `kit doctor` on `4e32015` | Pass | 12/12 checks | |
| `kit unit` on `4e32015` | Pass | 522 tests: 520 pass, 2 skipped | |
| `cargo fmt --check` (rust/) on `4e32015` | Pass | | |
| `cargo check -p camframe-rust` on Linux on `4e32015` | Pass | | compiles the Windows stub, not the Mac code |
| Rust app (macOS), push run on `4e32015`, arm64 | Fail | two rounds of six | [47011981243](https://github.com/techiesreviews/camframe/actions/runs/47011981243): the toolbar not drawn 400 ms after the pointer reached it, twice in one run (earlier runs had at most one) |
| Rust app (macOS), PR run on `4e32015`, arm64 | Fail | | [47011990628](https://github.com/techiesreviews/camframe/actions/runs/47011990628): "Escape did not restore compact bounds", the window not back at its Compact size 400 ms after Escape; no earlier run had this failure |
| Release run on `4e32015` | Pass | all jobs | [47011990786](https://github.com/techiesreviews/camframe/actions/runs/47011990786) |
| The undo commit | see the PR | | its CI runs are in PR #77 |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| 7. Full screen and back on a person's Mac show the live camera straight away | Not run | still waits for Lex (see the No-go run). Later: Lex accepted it on 2026-12-03, see `2026-12-03-rust-v0.1.0-go.md` |

## Regressions and surprises

- More forced displays made the Mac worse, not better, so a late frame is not the cause. The likelier reading, not traced: a forced display can block the app for up to the one-second drawable timeout, and while it is blocked the pointer is not polled and no resize step runs (experiment file, variant I).
- The Escape repaint check this work aimed at ("Escape did not repaint the Compact camera") passed in all three arm64 runs on `4e32015`, as in every arm64 run since `c251e3b`.
- The late toolbar stays a known intermittent CI failure on arm64, seen before `c251e3b` too. No person has seen it.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** a rejected attempt at a CI check, undone; the release stays No-go until Lex accepts checks 1 to 7 by name (`2026-12-02-rust-v0.1.0-no-go.md`). Later: Lex accepted checks 1 to 7 on 2026-12-03, and the release is Go (`2026-12-03-rust-v0.1.0-go.md`)
- **Known exceptions accepted by:** none added
- **Follow-ups:** the lead decides whether to accept the late toolbar as a known CI failure, try fewer forced displays after a move, or trace it on a Mac; Lex tries the Mac build (check 7)
