# ADR 0049: Let the keyboard operate the Rust Overlay

## Status

Accepted, 2026-12-20 (TOOLS-27). Applies to the Rust app only (ADR 0041). It fills in how the Rust
app meets the proposed contract in ADR 0013 and does not change 0.9.0.

## Context

The Rust Overlay could only be used with a pointer. Several layers can be open at once, one window
holds one live region, and a held arrow key gives a new value many times a second.

## Decision

- Escape closes one layer at a time, innermost first: guide, Scene save, Scene rename, open list,
  settings, framing, Full screen.
- Focus returns to the control that opened a layer. When a focused control leaves the screen, the
  Overlay takes the focus, so Escape keeps working.
- All messages share one live region, and the newest replaces the last. A value changed with a key
  is said after 600 ms without another change.
- A notice that appears during the guide is said together with the open tip, because it would
  otherwise replace the tip.
- Showing the Overlay is said. Hiding it is not, because the live region is in the hidden window.
- The same sentence said twice in a row gets a no-break space at its end, because a screen reader
  speaks the live region only when it changes.

## Consequences

- A new layer needs a place in the Escape order in `rust/core/src/keyboard.rs`.
- Two notices in the same moment give only the last one.
- Nobody has tried this with NVDA or VoiceOver yet (KG-20).
