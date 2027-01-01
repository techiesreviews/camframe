# ADR 0056: Reuse verified test builds on dev

## Status

Accepted on 2027-01-01 (TOOLS-683). This replaces the requirement to build on every
push in [ADR 0047](0047-make-a-test-build-of-dev-after-every-merge.md) and
[ADR 0053](0053-retire-electron.md). Electron stays retired.

## Context

A pull request could start several copies of the Windows and Mac checks. Merging it
started them again, even when every file was identical. Installing Bash for the Intel
Mac comparison alone took about ten minutes per job.

## Decision

Pull requests that affect Rust or its build run the release checks and one build
for Windows, Apple Silicon and Intel each. Manual runs and release tags build fresh.
Only a release tag can publish.

The dev workflow links the successful pull request's downloads when the merge came
from this repository, the tested commit includes the pull request head, its Git tree
matches dev and all three downloads are available. If GitHub cannot confirm any of
that, dev builds again. The lookup only reads metadata.

Intel jobs verify Bash's checksum and version before using it. Each runner image,
Bash version and shell build script has a separate cache. If a pull request filled
its own cache, dev can prepare a shared shell while it lists the downloads. It builds
from Homebrew's checked sources and never copies a pull request's executable.

## Consequences

- GitHub keeps downloads for 90 days from the original build. Merging does not restart
  that clock. The dev page still lists the links, including when a fresh build only
  partly succeeded.
- GitHub limits a pull request's caches to that request. A missing cache record can
  mean another cold shell build. The download list does not wait for a Mac.
- Only a fresh dev build updates the shared Rust caches. After dependency changes or
  a quiet week the next build may take longer. We accept that delay to avoid running
  all three builds again just to refresh caches.
