# ADR 0051: Wait for the same camera

## Status

Accepted, 2026-12-25. Applies to CamFrame (Electron).

## Context

A camera can drop out while CamFrame shows it (a cable, a capture card), or be held by another app
when CamFrame starts. CamFrame is on screen during recordings and streams, so a wrong picture is
worse than no picture.

## Decision

- When the camera's track ends, the picture goes and a message says at once
  that the camera was disconnected and will show again when it is back.
- CamFrame tries the same camera again one second after each failure, until it opens, another camera
  is chosen or CamFrame quits. CamFrame Rust waits one second too.
- It never changes to another camera by itself. For "Default camera" it waits for the device that was
  opened, because the system's default may be another camera once that one is gone. A default camera
  that is busy before it ever opened has no known device, so its retry follows the system default.
- A chosen camera that does not exist when it is first opened still falls back to the default camera.
- A refused permission is not retried by a timer.

## Consequences

- To use another camera while one is gone, the person chooses it.
- The states and moves are in [`../state-machines.md`](../state-machines.md).
