# ADR 0055: Say when Preferences are not saved

## Status

Accepted on 2026-12-29. For the Rust app this supersedes the save after a failed spare in
[ADR 0039](0039-save-preferences-in-one-step-and-keep-a-last-good-copy.md) and the lack of a notice in
[ADR 0044](0044-keep-unreadable-preferences-in-place.md). Electron 0.9.0 keeps both.

## Context

On Windows another program can block the rename of `preferences.json`. The app then writes the file in
place. If that write stops halfway, the last good copy is the only whole file left. Someone whose
changes are not saved should also know that before they close CamFrame.

## Decision

- Writing a valid file in place needs a fresh last good copy first. Without one, the save fails and
  the current file stays whole. A normal rename still goes ahead when the copy could not be refreshed.
- A failed save shows one lasting warning in every Settings tab, and a screen reader says it once.
- After a failed write CamFrame tries again every ten seconds. When the settings could not be read,
  copied or found at the start, that run saves nothing and the warning asks for a restart.

## Consequences

A change can stay unsaved for longer on a computer where both files are blocked, and the person sees
that. A person who never opens Settings does not see the warning.
