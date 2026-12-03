# Verification run: Rust app 0.1.0, decode only the newest camera frame — 2026-12-03

- **Commit:** `a1dc6c8f889194a41169445e93c35f37fa6b4743` (last code change) on `build/tools-523-camframe-sound-lags-behind-the-picture`, off `dev` at `6e61328`; the commit after it changes only documentation
- **Version:** 0.1.0 (unchanged; not released)
- **Observer:** agent (Claude Opus 5.5)
- **Environment:** Linux 7.0, AMD Ryzen 9 8945HS, for the local checks and timings
- **Cameras:** none (synthetic frames in the unit tests and the timing test)
- **Related change/PR:** draft PR https://github.com/techiesreviews/camframe/pull/78; Orbit TOOLS-523; `docs/experiments/2026-12-03-picture-lags-behind-the-sound.md`; `2026-12-02-rust-v0.1.0-no-go.md` (Lex: "sometimes it feels like the sound lags behind")

## What changed

`rust/app/src/camera.rs`: the capture thread now only opens, switches and reads the camera, and hands each frame to a one-frame `FrameHandoff`. A new frame replaces one that was not decoded yet. A decode thread (`camframe-decode`, scoped inside `run_webcam_loop`) decodes, frames and shows the newest frame. Frames that cannot be decoded are counted on the handoff; at 30 in a row the same message as before shows at once, and the capture thread stops the camera after its next read and reopens it. The count is cleared only when a camera opens, so until then the decode thread skips frames and a good frame cannot hide the message. A frame waiting in the handoff is dropped when its camera is stopped or switched, and a guard closes the handoff even if the capture thread panics. Before, one thread did all of this per frame, so frames waited in the camera driver whenever the work took longer than one frame time.

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `kit doctor` | Pass | 12/12 checks | after `npm ci` in the worktree |
| New tests before the change | Fail (as expected) | compile errors | `FrameHandoff`, `decode_newest_frames` did not exist yet |
| `kit rust` (cargo fmt, cargo test, clippy `-D warnings`) | Pass | camframe-rust 34 passed, 1 ignored; check-panel-text 1 passed | after the second-look fixes; the ignored test is the timing probe |
| `git diff --check origin/dev...HEAD` | Pass | no output | whitespace check |
| Queue model in the experiment file (`python3 model.py`) | Ran | six rows | prints the experiment's results table exactly |
| `kit unit --affected` | Pass | none affected | the JavaScript tests do not cover the Rust app |
| `cargo test --release -p camframe-rust frame_work_timing -- --ignored --nocapture` | Ran | p50 over 30 runs | numbers in the experiment file |

New unit tests in `camera.rs`:

- `the_frame_handoff_keeps_only_the_newest_frame`
- `decoding_skips_frames_that_a_newer_frame_replaced`
- `bad_frames_in_a_row_make_the_camera_give_up_and_a_good_frame_resets_the_count` (since the second look it also checks that the message shows at the 30th bad frame, and that a good frame after it is not shown and the reading thread still gives up; this part failed before its fix)
- `a_waiting_decoder_wakes_for_a_new_frame_and_for_close` (added after review; it guards against a hang on quit)
- `a_frame_from_the_previous_camera_is_dropped_on_a_switch` (added after the second look)
- `a_reading_thread_that_panics_still_ends_the_decoder` (added after the second look)
- `the_reading_thread_gives_up_on_read_errors_or_on_too_many_bad_frames` (added after review; tests `judge_read`, the reading thread's decision taken out of the loop)

## Build and artifact checks

| Target/check | Result | Artifact/hash/notes |
| --- | --- | --- |
| Windows NSIS and portable (`rust-windows.yml`) | Not run here | runs in CI on the PR |
| macOS arm64 and x64 DMG/ZIP (`rust-macos.yml`) | Not run here | runs in CI on the PR |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| Clap test on Lex's setup, usual settings, before and after | Not run | no camera here; steps in the experiment file |
| Clap test at the highest quality in Full screen with glow, before and after | Not run | no camera here |
| Camera switch and quality change still work on Windows and the Mac | Not run | CI has no camera; the demo pattern does not use this path |

## Regressions and surprises

- Not seen in the checks above. Risk to watch on hardware: one extra thread per camera session. A frame waiting when the camera is switched is dropped; only a frame already being decoded at that moment can still show, before the new camera's first frame.
- The lag the code can cause makes the picture late, so the sound seems early. If the clap test shows the sound itself late, the cause is outside CamFrame (for example an OBS audio sync offset).
- Not covered by a test: a frame that is mid-decode when the camera is switched, and the reading thread's open, switch, give-up and reopen steps as a whole (that needs a fake camera).

## Release decision

- **Decision:** No-go
- **Reason:** the fix is not checked with a real camera yet; it stays a draft PR until the clap test.
- **Known exceptions accepted by:** none
- **Follow-ups:** clap test on Lex's setup before and after; then mark the experiment Adopted or Rejected.
