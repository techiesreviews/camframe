# CamFrame Rust checks on 28 December 2026

Linux tests use GPUI test windows and simulated devices. These checks do not cover
native window stacking on Windows or macOS, physical cameras or a release build.

## Scenes

The nine `full_scene_*` cases first failed when a manual Scene left Full screen.
They cover entry, exit, a hidden camera, a removed display, placed and unplaced Scenes,
small with and without a corner, pixel size, a point, a stored Scene and save with apply.
Compared with the geometry, Scene and Prompter handlers in the v0.9.0 source.

## First start

The store test reopens the copy before any app save. It first found a missing marker.
The Preferences test first read 0 px white instead of 6 px orange. Both checks now pass.
An identical older Rust file still resets once. The original 0.9.0 file stays unchanged.

## Window level

The first run left the window level off at entry.
Both `full_level_*` tests now pass. They check the requested native level, including hide
and show, a switch change, a link exit, reduced motion and the guide. The restart test reads
the saved preferences while Full screen is still active. As in 0.9.0, every start is on top.

## Scene cameras

The simulated camera test opened b, then supplied a new list with new first and b second.
A Scene named a missing camera without changing the menu choice. The test first timed out
waiting for another open. It now opens new at the Scene's 480p quality.

## Results

Repeated the failing and passing cases in this branch's own Cargo target folder.
The review asked for more cases. After a Prompter Scene cue a screen reader heard only "Full screen
off", now also the Scene's name. A Scene without a place ignored the place of a cue that had just left
Full screen. A failed first copy showed default settings. Six tests failed before these fixes.
The desktop checks at GitHub now also read the window level at start and in Full screen.
Agent Kit doctor passed 12 checks. The affected Node run passed 14 and skipped one.
Rust formatting and Clippy passed. Rust passed 170 tests and ignored the manual timing
probe. The full Node suite passed 574 and skipped two checks that need release tags.
No browser, Electron or hardware run was part of these checks.

## After the second review

The counts above are from before this round. After it, Rust passed 171 tests and ignored the manual
timing probe, and Rust formatting and Clippy passed. Two tests failed on GitHub's Mac, which asks for less
motion: `full_level_follows_mode_until_exit_finishes` and `full_scene_manual`. They need the exit
animation. With less motion asked for on Linux, the same two failed. The app itself was right. A new
test checks that a Scene cue in Compact says only the Scene's name.

The first run on pull request 107 failed for the same reason in a third test, on Windows and on the
Intel Mac. All tests that open the camera window now start with motion on, whatever the computer asks
for. On Windows two older Prompter tests also timed out. Each test window left its test picture drawing
until all tests ended, so the added tests slowed the machine down. The app's unit tests together took
18 to 22 seconds, against 3.5 before. The picture now stops with its test, and in GitHub's Windows run
52347479103 those same tests took 3.3 seconds and passed.
The Intel Mac job of run 52347479194 passed too, with the self-test and both desktop checks. Both
Macs, Apple Silicon included, passed on the final version in run 52361711163.

The Mac check has a `--self-test`. It shows that a toolbar that stays, or a picture that never comes,
still fails after the longer wait, and that a toolbar that hides late passes. It uses made-up
colours. A real toolbar kept on the screen on purpose was not tried.

Not proven on a real desktop: Full screen while Always on top is off. Every start turns that switch
on, and the desktop checks do not turn it off. The `full_level_*` tests cover it in a test window.

When the computer reported no screens for a moment, a Scene, leaving Full screen or the check for
changed screens could move the camera to a made-up screen. It now stays in place. The test failed
before the change.
