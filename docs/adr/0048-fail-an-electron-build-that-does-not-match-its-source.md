# ADR 0048: Fail an Electron build that does not match its source

## Status

Amended on 2026-12-28 by [ADR 0053](0053-retire-electron.md). Only the manual Electron workflow packages and checks Electron.

Accepted, 2026-12-20 (TOOLS-33). Adds to ADR 0041 and 0047 and changes neither.

## Context

The tests run on the source tree. Nothing checked that the packaged app holds that same tree, so a
stale, missing or extra file could reach a download without failing a build.

## Decision

- `scripts/package-check.mjs` runs after every Electron build, in `build-desktop.yml` and in
  `dev-test-build.yml`, and before the upload. A difference fails that build.
- It compares every file under `src/` byte for byte, the name, version, type and main file in
  `package.json`, the program's processor and the included languages. It also checks that both
  downloads for the platform exist under their expected names.
- It reads the unpacked app that electron-builder leaves in `dist`, which is the folder the
  downloads are made from. It does not open the installer, disk image or zip file.
- It uses `@electron/asar`, pinned exactly (ADR 0027).

## Consequences

- A change to the packaged files, languages or download names needs a change to the check.
- Damage that happens while an installer, disk image or zip file is made is not found here.
- The sizes and SHA-256 hashes of the downloads are in the run summary on GitHub.
