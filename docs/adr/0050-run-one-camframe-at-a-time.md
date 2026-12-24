# ADR 0050: Run one CamFrame at a time

## Status

Accepted, 2026-12-24 (IDEA-37, decided by Lex). Applies to CamFrame (Electron). The Rust app can still
run twice; it needs the same rule before it replaces this one. It settles the open point about two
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

## Consequences

- Nobody can run two cameras from one CamFrame folder. That was never a feature.
- An older CamFrame has no lock, so an old and a new version can still run side by side. The
  one-step save of ADR 0039 stays for that case.
