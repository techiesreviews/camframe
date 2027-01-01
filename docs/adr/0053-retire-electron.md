# ADR 0053: Retire Electron

## Status

[ADR 0056](0056-reuse-verified-test-builds.md) changed when dev builds on 2027-01-01. It now reuses matching downloads.

Accepted on 2026-12-28. Lex said "let's deprecate the electron version".

## Decision

CamFrame is the Rust app in `rust/`. Electron 0.9.0 was the last Electron release.
Keep its source, tests, tags, releases and downloads. Give it no new features, fixes
or automatic builds. Keep the separate app names and settings folders.

Every push to `dev` still builds CamFrame for Windows and both kinds of Mac.
The run lists the available app downloads and says when one is missing. Only a manual run of `build-desktop.yml`
packages Electron. It still checks each package against the source and runs the
Windows smoke test. It publishes nothing. A `v*` tag no longer starts a build on
commits with this workflow. Older commits retain their own workflows.

## Consequences

- The first copy keeps the 0.9.0 camera border (ADR 0054).
- Keep `checks.yml`, the shared Preferences fixtures and the Node tests. Both Rust
  workflows run the source from `v0.9.0` for comparison screenshots. Windows also
  downloads the released 0.9.0 Portable file for measurements. Neither needs a new
  Electron package.
- Keep the Rust tag and release checks in ADR 0046. Retirement does not publish a
  release or change GitHub's Latest link. Making the next Rust release the main
  download still needs the human checks in ADRs 0042 and 0046 and release approval.
