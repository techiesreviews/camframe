# ADR 0050: Run one CamFrame at a time

## Status

Accepted, 2026-12-24 (IDEA-37, decided by Lex). Applies to CamFrame (Electron)
and, since the same day, to CamFrame Rust. It settles the open point about two
copies in ADR 0039 and the single-instance suggestion in ADR 0038.

## Context

Two copies of CamFrame each kept their own Preferences in memory and saved over the other's. Someone
who starts CamFrame a second time usually wants the camera they cannot find, not a second one.

## Decision

- The first copy takes Electron's single-instance lock. The lock belongs to the `userData` folder, so
  the installed and the portable CamFrame share it, and a test copy with its own folder does not.
- Starting CamFrame again does what **Open controls** does: the running camera shows, also when it was
  hidden. The new copy ends by itself.
- On a Mac, Finder, Launchpad, Spotlight and the Dock start no second copy. macOS sends the running
  one `activate`, and CamFrame then shows the camera the same way. The `activate` of the first launch
  comes before the window is ready and is ignored.
- A start that comes before the first copy has its window is kept, and handled once it has.
- The second copy ends with `app.exit()`, and it registers no quit save. It has loaded no
  Preferences, so a normal quit once Electron is ready would save the defaults over the real ones.

### CamFrame Rust

The behaviour is the same; only the means differ (`rust/core/src/single_start.rs`).

- The first copy locks `running.lock` in its Preferences folder. The system frees the lock when the
  app ends, also after a crash, so no old file can keep CamFrame from starting.
- The first copy listens on a free port on this computer only (`127.0.0.1`) and writes the number to
  `running.port`. A second copy sends one fixed line there and waits for one fixed answer. The line
  can only show the camera, so other programs gain nothing by sending it.
- When the first copy does not answer, the second tries for three seconds, then ends anyway. When the
  first one ends in that time, the second becomes the first.
- When the folder cannot hold a lock, CamFrame starts without the rule. Starting matters more.
- On a Mac, the system tells the running copy that it was opened again.

## Consequences

- Nobody can run two cameras from one CamFrame folder. That was never a feature.
- CamFrame and CamFrame Rust keep their own folders, so one of each can still run side by side.
- An older CamFrame has no lock, so an old and a new version can still run side by side. The
  one-step save of ADR 0039 stays for that case.
