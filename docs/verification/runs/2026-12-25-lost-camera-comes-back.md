# Verification run: a lost or busy camera comes back, 2026-12-25

- **Commit:** built on `dev` at `3bd001b`; the final hash is the PR's merge commit on `dev`
- **Version:** 0.9.0 (unchanged; no release)
- **Observer:** Claude Opus 5.6 (builder agent)
- **Environment:** Linux 7.0 (Wayland, display :0), Node 24.22.2, development checkout
- **Cameras:** none physical; a fake camera in the unit tests, Chromium's synthetic camera in the Electron smoke test
- **Related change/PR:** the PR that carries this file (ADR 0051)

## What changed

1. A camera that drops out no longer leaves its last picture on screen. A message says at once that the camera was disconnected, and the same camera is opened again when it returns.
2. A camera that is busy at the start is tried again every second until the other app lets go.
3. An older start that ends late no longer clears the message of a newer one.
4. Once a lost camera is gone from the camera list, no camera shows as chosen, so the only other one can be picked.

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm ci` | Pass | | |
| `scripts/agents/kit doctor` | Pass | 12/12 checks | |
| `scripts/agents/kit unit --affected` | Pass | 52/52, 1 file | |
| `scripts/agents/kit unit` | Pass | 574 tests, 572 passed, 2 skipped | |
| `npm run test:electron` | Pass | 11 of 11 | Run in groups by test name |
| `scripts/agents/kit shots` | Pass | 25 screenshots | |
| Syntax checks | Pass | the changed scripts | |
| `git diff --check` | Pass | | |

Of the 20 new tests in `test/camera-session.test.js`, the first 12 were written before the change and 11 of them failed then. The other one, an old camera that reports its end late, guards the new listener. Two came with the first review. Three more (a default camera whose video does not play, a stream without a live picture, and blur turned on while the running camera is named) failed before their fixes. The last three cover the message for a lost camera; the third, a lost camera that needs the slower frame rate, passed from the start and guards the single request. The new Electron smoke ends Chromium's video capture process, which ends the synthetic camera's track: it timed out on the old code and passes now. Its check that another camera can be picked failed before the camera list was changed.

## Build and artifact checks

| Target/check | Result | Artifact/hash/notes |
| --- | --- | --- |
| Windows and macOS packages | Not applicable | No release; lands on `dev` only |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| W-05 | Not run | Needs Windows and a real camera |
| W-39 | Not run | Needs a real camera that can be unplugged |
| W-40 | Not run | Needs a real camera and another app that holds it |

## Regressions and surprises

- The layout Scenes smoke failed once on a window size while a second group of smokes ran beside it. It passed twice when its group ran by itself.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** Lands on `dev`; the checks with a real camera are still to do.
- **Known exceptions accepted by:** none
- **Follow-ups:** W-39 and W-40 before a release.
