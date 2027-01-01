# ADR 0047: Make a test build of dev after every merge

## Status

[ADR 0056](0056-reuse-verified-test-builds.md) changed when dev builds on 2027-01-01. It now reuses matching downloads.

Amended on 2026-12-28 by [ADR 0053](0053-retire-electron.md). Only Rust builds automatically on dev.

Accepted — 2026-12-20 (TOOLS-142). Adds to ADR 0041, 0042 and 0046 and changes none of them.

## Context

Lex tries the newest CamFrame on his own computers before a release. Until now he needed a tag, a
manual run or a pull request's artifacts to get a download of what was on `dev`.

## Decision

- `.github/workflows/dev-test-build.yml` runs on every push to `dev` and builds both apps, each for
  Windows x64, macOS arm64 and macOS x64.
- The Rust app is built by the same reusable workflows a release uses. The Electron app has its own
  job with the same build commands as `build-desktop.yml`, because that workflow asks for
  `contents: write` to publish and a test build must not be able to.
- The workflow may only read. It makes no release or tag, signs nothing and updates nothing.
- When two merges land close together, only the newest is built.
- The fixed place to download from is the workflow's own page on GitHub. Each finished run lists
  its downloads, and names any build that failed.

## Consequences

- Downloading needs a GitHub sign-in, and GitHub removes a build after its retention time.
- A cancelled run has no complete set of downloads; the newer run replaces it.
- A change to the Electron build commands has to be made in both workflows; a test compares them.
- A build of the Intel Mac app without a cache takes about 31 minutes, so `rust-macos.yml` may now run
  for 60 minutes. Release builds use the same limit.
- The Mac and Windows checks now also run on every merge, so they wait longer for a slow runner:
  `capture-parity.mjs` clicks the settings and full screen buttons again, and `verify-macos.swift` waits
  for the pointer to arrive. `make-dmg.sh` tries a busy disk image again. `verify-macos-retry.sh` repeats the Mac check for one known failure (KG-21).
- A complete run, from the pull request: [50567432303](https://github.com/techiesreviews/camframe/actions/runs/50567432303),
  2026-12-20, 20 minutes, all six downloads linked. Its Mac check saw the late toolbar once and passed
  on the second try. See the [verification run](../verification/runs/2026-12-20-tools-142-dev-test-build.md).
- A test build proves the app can be packaged. It does not replace the release checks.
