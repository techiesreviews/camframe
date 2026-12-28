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

The first run left the window level off at entry and loaded the switch as on after restart.
Both `full_level_*` tests now pass. They check the requested native level, including hide
and show, a switch change, a link exit, reduced motion and the guide. The restart test reads
the saved preferences while Full screen is still active. Rust remembers the Compact switch
where 0.9.0 always started on top.
