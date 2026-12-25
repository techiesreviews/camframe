# State machines

A part of the app that moves through a fixed set of states is written down here: what the states are, what must always hold, and which moves exist. A change that adds, removes or guards a move changes its table in the same commit and names the test that covers it.

## Camera (Electron app)

Starts the chosen camera, switches it, changes its quality, and gets it back when it fails or drops out.

- **Code:** `createCameraSession()` in `src/camera-session.js`. Function names below are in that file.
- **Tests:** `test/camera-session.test.js` with a fake camera; `scripts/electron-smoke.mjs` ends the synthetic camera's track in the real app.

**Kept in**

| Name | What it holds |
| --- | --- |
| `current` | The camera, quality and effect chosen last |
| `startRequest` | The number of the newest start; an older start changes nothing |
| `startingStream`, `activeStream` | The stream being prepared, and the one on screen |
| `awaitedCameraId`, `retryTimer` | The camera that is waited for, and the next try |
| `cameraLost` | The camera that is waited for was running and dropped out, until its picture is back |
| `shownStatus` | The message on screen now; the same one is not reported again |
| `qualityChain` | Which queued quality changes still count |

**States**

| State | Meaning |
| --- | --- |
| nothing | No camera was started yet, or CamFrame is quitting |
| starting | A start is under way and "Starting camera." shows |
| shown | `activeStream` is set and its picture is on screen |
| waiting | No stream and no picture, the reason shows, and the same camera is tried again every second |
| refused | Permission was refused, the message shows, and no timer runs |

**Must always hold**

- At most one camera stream is kept.
- The newest choice wins. After each wait, a start checks that it is still the newest one.
- Without a live picture the person sees a message, never the last picture.
- CamFrame waits for the same camera and never changes to another one by itself. A "Default camera" is waited for by the id of its device from the moment its stream arrives. **Exception:** a default camera that is busy or fails before it opens has no known device yet, so its retry asks for the system default again. A stream without any video track gives no device either, so that retry follows the system default too. If the system default changes meanwhile, the new default opens.
- A camera that was running and dropped out says it was disconnected until its picture is back or another message is true (permission is refused, another app holds it, another camera is chosen). A camera that never ran says it could not start.
- At most one retry waits, and none after a camera switch, a refused permission or quitting.
- The `ended` event of an old track changes nothing.

**Moves**

Tests are named by the start of their title.

| From | Event | To | Guard | Code | Test |
| --- | --- | --- | --- | --- | --- |
| any | another camera is chosen | starting | the device already on screen is kept, with the new quality and effect; the camera that is waited for keeps its message | `start` | switching to a different camera stops the previous stream first; selecting the device the default camera already uses; naming the running default camera and turning blur on in one step |
| starting | the stream arrives | shown | newest start only; a quality chosen meanwhile is applied first | `open` | starting the camera requests the selected device and quality; a stale camera result is stopped |
| starting | the chosen camera does not exist | starting, with the default camera | only at the first start of a chosen camera, never for one that is waited for | `open`, `onSelectedCameraMissing` | a missing selected camera falls back to the default camera; a busy camera that is unplugged while CamFrame waits; a default camera that drops out is waited for by its own id |
| starting | the camera is busy or fails, brings no live video track, or its video does not play | waiting | newest start only | `open`, `cameraFailed` | a camera that is busy at the start is tried again; a busy default camera is tried again as the default; a camera that arrives without a live picture; a default camera whose video fails to play |
| starting or shown | the camera drops out (`ended`) | waiting | only the track in use; a camera that was running says it was disconnected | `watchForLoss`, `cameraFailed` | a camera that drops out leaves no frozen picture; a lost camera keeps its message until another one is true; a camera that drops out while it starts; an old camera that reports its end late |
| waiting | one second passed and the camera opens | shown | newest start only | `open` | a camera that drops out leaves no frozen picture; the Electron smoke |
| waiting | one second passed and the camera is still gone or busy | waiting | the same message is not reported again; a camera that is not connected is asked for once per try | `getStream`, `cameraFailed` | a camera that is busy at the start is tried again; a camera that drops out leaves no frozen picture; a camera that is back but does not play yet |
| starting or waiting | permission is refused | refused | newest start only | `cameraFailed` | a refused camera permission is never asked for again by a timer |
| shown | another quality is chosen | shown | only on the running track; a refused quality is not tried again | `queueQualityUpdate` | rapid Camera quality changes switch the running track once |
| any | CamFrame quits | nothing | none | `stop` | a camera switch or quitting ends the wait; quitting while a retry is opening the camera |
