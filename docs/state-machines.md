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

## Camera in CamFrame Rust

The capture loop in `rust/app/src/camera.rs` asks `Selection` in `rust/core/src/camera.rs` which camera it may show. A quality change keeps that choice.

| State | Event | Next step |
| --- | --- | --- |
| Starting | Empty scan | Keep the saved choice and wait for a camera. |
| Starting | First nonempty scan | Try the saved path, then a unique name. If neither matches, use the default for this run. Electron clears the saved choice. Rust keeps it for next time. |
| Opening | Camera opens | Remember its actual path and name, even for the default. Show its frames. |
| Opening | Camera busy | Retry every second. An unopened default follows the first camera in the list. An explicit choice waits for that device. |
| Live | Camera disappears, or its frames cannot be read or decoded | Discard the picture and glow, say that the camera was disconnected and wait for the same camera. |
| Waiting | Retry | Open the same path or a unique name match. Keep waiting if neither matches. |
| Opening or waiting | Permission refused | Show the permission message and stop timed attempts. |
| Live | A Scene names a missing camera | Use the first camera in the newest scan with the Scene quality. Wait if the list is empty. |
| Live | Menu or Scene names the running camera | Keep its stream and apply any new quality in place. |
| Any | Person or Scene picks a different camera | Drop the previous camera's channel, discard its picture and glow, show "Starting camera." and try the choice on the next pass. |

The tests `missing_scene_camera_uses_the_newest_default_and_scene_quality`,
`first_start_matches_a_saved_name_only_once_or_returns_to_default`,
`menu_and_scene_reuse_the_returned_camera_and_retry_a_quick_switch_back`,
`busy_then_freed_and_a_new_choice_while_waiting`,
`starting_another_camera_clears_the_picture_glow_and_drag`,
`a_running_camera_whose_frames_stop_decoding_says_first_that_it_was_disconnected` and
`a_stalled_read_does_not_hold_up_reconnection_busy_retries_or_a_new_choice`
cover these moves with invented devices. See [ADR 0051](adr/0051-wait-for-the-same-camera.md).

## Full screen in CamFrame Rust

- Entering remembers the destination of any Compact move. A manual Scene changes the look
  and return bounds while the camera keeps filling the display. Without a saved place it
  uses the original Compact origin, even after a placed Scene.
- When the displays change, Full screen fills the one it is on. While the computer reports no
  display, it stays where it is (`full_screen_moves_only_to_a_reported_screen`).
- Leaving checks the destination against the remaining displays. A Scene during exit can
  change that destination. A hidden camera stays hidden when a manual Scene changes.
- A cue or a shape change that leaves Full screen picks a new place. A Scene without a place
  then stays there, also while the camera is still moving.
- A link Scene, including a save with apply enabled, returns to Compact. Size and position
  cues do too. The Full screen action stays full. The GPUI tests named `full_scene_*` cover these moves.

## Rust frame on startup

A new install starts at 0 px with white selected. A first copy from 0.9.0 keeps the live
frame and writes its marker in the same step (ADR 0054). When the copy fails, that run uses the
0.9.0 settings and saves nothing, and the next start tries again. An unmarked Rust file resets once. A marked
file keeps the frame. The store and Preferences tests cover each starting point.

## Rust window level

Compact follows Always on top. Entry, Full screen and exit keep the window on top.
After both animations finish, Compact uses the latest switch value. Reduced motion
applies it immediately. Showing the camera reapplies the current level. Every start is
Compact and on top, with the last size and place. The two `full_level_*` tests
cover the window commands and a restart during Full screen.

## Saving Rust settings

`Prefs::open` starts with saving enabled unless app data is unavailable, the first copy fails
or the main file cannot be read. In those cases Settings keeps a warning until restart.
After a write error CamFrame tries again every ten seconds, and at each change. The next
successful `Prefs::save` clears the warning.
All three tabs share the message. `Announcer::watch` says it once while it stands.

Checks include `save_notice_lasts_until_success`, `a_failed_save_warns_in_every_tab_and_is_tried_again`, `startup_keeps_the_load_outcome_after_automatic_migration_and_saves`
and `a_failed_first_copy_shows_the_old_settings_and_is_tried_again`.

## Importing Rust Scenes

`import_scenes` reads valid Scenes and `merge_scenes` replaces matches or fills free slots.
At capacity, a new Scene is skipped and a match can still replace a Scene. Only the first six
entries of a file are read, as in 0.9.0; valid entries after them count as skipped. The shared
`importedCount` keeps its 0.9.0 meaning. The button shows the number added or replaced, or
"Not imported". If any did not fit, the line below says how many and names the limit for six seconds.

Checks include `scene_import_contract`, `import_counts_additions_replacements_and_skips`
and `import_result_names_the_limit_and_what_to_do`.

## Replacing Rust settings on disk

`PreferencesStore::write` leaves identical content alone. For a valid current file it
tries to refresh the spare. `replace` flushes each temporary file before renaming it.
If Windows blocks the main rename, a direct write requires a successful spare refresh
or a missing or damaged main file. Otherwise the original stays in place and Settings
shows the save warning. A normal rename can succeed without a spare refresh.

Checks include `blocked_rename_requires_a_fresh_spare` and `a_broken_file_loads_the_last_good_copy`.
