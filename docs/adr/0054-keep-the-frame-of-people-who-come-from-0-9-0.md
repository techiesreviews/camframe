# ADR 0054: Keep the frame of people who come from 0.9.0

## Status

Accepted on 2026-12-28. Supersedes the part of [ADR 0043](0043-reset-the-unreleased-rust-camera-frame-once.md) about the first copy.

## Context

ADR 0043 removed the camera border once, for settings copied from 0.9.0 and for settings from earlier
Rust test builds. The Rust app is now CamFrame (ADR 0053). Someone who chose a border in 0.9.0 should
not lose it by moving. Lex still wants new installs to start without a border.

## Decision

- The first copy of a valid 0.9.0 file keeps the border width and colour. The copy already holds
  `rustFrameDefaultsVersion: 1`, so no later start resets it.
- A Rust file without that marker comes from an earlier test build. Its border still resets once.
- New installs start at 0 px with white selected.
- When the copy cannot be written, CamFrame shows the 0.9.0 settings for that run and saves nothing.
  The next start tries the copy again.

## Consequences

People who already use the Rust app keep what they have. The 0.9.0 file is only read.
