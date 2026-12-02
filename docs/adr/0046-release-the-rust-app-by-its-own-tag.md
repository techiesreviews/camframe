# ADR 0046: Release the Rust app by its own tag

## Status

Accepted — 2026-12-02 (TOOLS-393). Extends ADR 0041 and ADR 0042: the Rust app now has a release
path. The Electron release (`build-desktop.yml`, `v*` tags) is unchanged.

## Context

Lex tried the Rust app 0.1.0 and gave the go on 2026-12-02: "Works with the rust version 0.1.0,
we can release that version. However doing live stream and recording I would like to look how we
can improve the lag. sometimes it feels like the sound lags behind." (the sound lag is TOOLS-523).

Until now the Rust app was only a CI artifact (ADR 0042), and ADR 0041 left the release approach
for later. Both apps live in one repository with two different versions: Electron is 0.9.0 in
`package.json`, Rust is 0.1.0 in `rust/Cargo.toml`. Electron's release workflow fires on every
`v*` tag, and its tag hold in `npm test` refuses any tag that is not `v<package version>`. A
plain `v0.1.0` tag would therefore start an Electron release and fail it.

## Decision

- A Rust release is a tag `rust-v<version>`, where `<version>` is `[workspace.package] version`
  in `rust/Cargo.toml`. It becomes a GitHub release of its own, titled "CamFrame Rust
  <version>", and is not marked latest: Electron 0.9.0 stays the repository's main download
  until Lex decides the switch.
- `.github/workflows/release-rust.yml` runs on that tag and by hand:
  1. a hold job runs only `test/rust-release.test.js` (never `npm test`). On a `rust-v` tag it
     requires the tag to equal the Cargo version, every written copy of the version (installer
     names, the NSIS display version, the Mac file names and the release notes title) to agree,
     and exactly one dated `rust-v<version>-go.md` run with `Decision: Go` for that version;
  2. the Windows and macOS jobs are the existing `rust-windows.yml` and `rust-macos.yml`,
     called as reusable workflows, so a release is built and checked exactly like every test
     build;
  3. only on a tag, a release job publishes six files (Windows Setup and Portable, Mac arm64
     and x64 DMG and ZIP) with `SHA256SUMS.txt` and `rust/packaging/release-notes.md` as text.
  A manual run builds and checks the same files on any branch and publishes nothing. GitHub
  offers the manual run only once the workflow file is on the default branch (`main`), so a pull
  request that changes the workflow, its test or the release notes runs it too, also without
  publishing.
- The Mac downloads carry the version and stay labelled beta
  (`CamFrame-Rust-<version>-macOS-<arch>-beta.dmg`) until a person has tried them on a Mac.
- The downloads stay unsigned. Nothing updates itself.
- Release records follow the Electron ones: a release run and a Go run under
  `docs/verification/runs/`, and a row in the "Rust app releases" table of
  `docs/product-history.md`.

## Consequences

- An Electron tag and a Rust tag can never start each other's release; the test checks both
  workflows' tag filters.
- Changing the Rust version means changing `rust/Cargo.toml`, the copies the test lists and the
  release notes together; a missed copy fails the hold before anything is built.
- A flaky check in the Mac or Windows job (for example the Mac full-screen corner check) stops
  the release; GitHub's "Re-run failed jobs" retries it without a new tag.
- ADR 0042's release gates that a person must check (real cameras, NVDA and VoiceOver, real
  start time and memory) are not closed by this ADR; each Go run lists which ones were not run.
- Replacing Electron 0.9.0 with the Rust app, signing, and updates remain later decisions.
