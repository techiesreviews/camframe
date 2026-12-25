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
- CamFrame waits for the same camera and never changes to another one by itself. A lost "Default camera" is waited for by the id of the device that was running.
- At most one retry waits, and none after a camera switch, a refused permission or quitting.
- The `ended` event of an old track changes nothing.

**Moves**

| From | Event | To | Guard | Code |
| --- | --- | --- | --- | --- |
| any | another camera is chosen | starting | the device already on screen is kept | `start` |
| starting | the stream arrives | shown | newest start only; a quality chosen meanwhile is applied first | `open` |
| starting | the chosen camera does not exist | starting, with the default camera | only at the first start of a chosen camera, never for one that is waited for | `open`, `onSelectedCameraMissing` |
| starting | the camera is busy or fails | waiting | newest start only | `cameraFailed` |
| starting or shown | the camera drops out (`ended`) | waiting | only the track in use | `watchForLoss`, `cameraFailed` |
| waiting | one second passed and the camera opens | shown | newest start only | `open` |
| waiting | one second passed and the camera is still gone or busy | waiting | the same message is not reported again | `cameraFailed` |
| starting or waiting | permission is refused | refused | newest start only | `cameraFailed` |
| shown | another quality is chosen | shown | only on the running track; a refused quality is not tried again | `queueQualityUpdate` |
| any | CamFrame quits | nothing | none | `stop` |
