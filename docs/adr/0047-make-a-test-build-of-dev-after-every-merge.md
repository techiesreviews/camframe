# ADR 0047: Make a test build of dev after every merge

## Status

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
- A change to the Electron build commands has to be made in both workflows.
- A test build proves the app can be packaged. It does not replace the release checks.
