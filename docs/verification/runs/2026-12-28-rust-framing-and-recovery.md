# Rust camera framing and recovery, 2026-12-28

Codex checked `fix/rust-picture-under-the-mouse` from base `1d4dcdee1b9c94c12c65a5f73513586ca98ed645`
on Linux x86_64 with Node 24.22.2 and npm 11.19.1. The workspace version stayed at 0.1.2.

## Automated checks

| Check | Result |
| --- | --- |
| Agent Kit doctor | 12 of 12 passed |
| Agent Kit unit --affected | No tests selected |
| cargo test -p camframe-core --locked | 91 passed |
| cargo test -p camframe-rust --locked | 65 passed, one timing probe ignored |
| cargo fmt --all --check and workspace Clippy with warnings denied | Passed |
| npm test | 573 passed, two skipped |
| git diff --check | Passed |

The app tests and Clippy ran with two jobs, 4 GB of memory and no swap.

## What failed before

With a 1280 by 720 source in a 288 pixel square, a 10 pixel horizontal drag or arrow step
moved the picture 7.84, 95.4944 and 25.76 pixels at 100%, 110% and 200% zoom.
The same input now moves it 10 pixels at all three zooms. The crop test checks 144 combinations
through both edges and back. It measures the projected point after Preferences rounding.
At 250% in a 4320 pixel square, a tenth of a percent used to span 14.88 pixels horizontally.
The test for saved positions also checks Scene settings and the Prompter look after reload.

The old camera picker returned device zero while the chosen camera was missing.
The capture test holds a fake read open, removes the default camera, waits through a retry,
then returns it under a new path. It checks a busy response, a successful retry and a manual
switch during the next loss. See [the state table](../../state-machines.md).

The follow-up tests caught two failures. An empty scan triggered fallback, and naming the
live camera dropped its driver. The tests now check that the saved choice survives, the
menu and a snapshot Scene keep the running stream, and a quick switch back retries after
a busy response. A GPUI test checks the requests sent by both controls.

Review tests caught a restart when two missing choices used the same default and a silent
arrow key before the first picture. Both now pass. Tests also cover scan errors, permission
refusal, clearing a lost picture during a drag and moving a rounded image by ten points.

## Unverified

No real camera, screen, browser, packaged app or release build was used. Windows and macOS
still need hardware checks for driver errors, hot plugging and dragging on a scaled display.
This run records local tests only.

The last review added two behaviours, each with a test that failed first. Choosing another camera
clears the old picture and shows "Starting camera." until the new one opens. A running camera whose
frames can no longer be decoded says at once that it was disconnected.
