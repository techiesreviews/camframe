# ADR 0051: Wait for the same camera

## Status

Accepted for CamFrame (Electron) on 2026-12-25 and extended to CamFrame Rust on 2026-12-28.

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

## Rust extension, 2026-12-28

CamFrame Rust keeps the saved camera across launches, as version 0.1.2 did. Electron clears a
missing choice. Rust waits through empty scans. When the list has cameras but the saved one
is missing, Rust uses the first device as the default for this run only. Once it opens, Rust
waits for that actual camera if it drops out. The next launch tries the saved choice again.

Choosing the running camera in the menu or applying a Scene that names it keeps the stream
open. A quality change goes to that stream. If a rapid switch back finds the camera still
busy, CamFrame retries after one second.
A Scene that names a missing camera uses the first camera in the newest list. If that one is
already running, its stream stays open. A switch to another camera clears the old picture first.

A camera may return under a new path. When the old path is missing, CamFrame accepts a name
only if exactly one device matches it. Two devices with that name leave CamFrame waiting.
A single different camera with the same name is indistinguishable by this rule.

The native driver can block inside a frame read after unplugging. Each open gets a separate
thread and channel. The capture loop keeps checking the device list and the person's choice.
It drops the channel on loss or a switch, so late frames cannot reach the new session.
A blocked driver thread can remain until the read returns or the app exits.
