# Verification run: Rust app 0.1.0, decode only the newest camera frame — 2026-12-03

- **Commit:** `fb4300f` and the review fixes after it on `build/tools-523-camframe-sound-lags-behind-the-picture` (off `dev` at `6e61328`)
- **Version:** 0.1.0 (unchanged; not released)
- **Observer:** agent (Claude Opus 5.5)
- **Environment:** Linux 7.0, AMD Ryzen 9 8945HS, for the local checks and timings
- **Cameras:** none (synthetic frames in the unit tests and the timing test)
- **Related change/PR:** Orbit TOOLS-523; `docs/experiments/2026-12-03-picture-lags-behind-the-sound.md`; `2026-12-02-rust-v0.1.0-no-go.md` (Lex: "sometimes it feels like the sound lags behind")

## What changed

`rust/app/src/camera.rs`: the capture thread now only opens, switches and reads the camera, and hands each frame to a one-frame `FrameHandoff`. A new frame replaces one that was not decoded yet. A decode thread (`camframe-decode`, scoped inside `run_webcam_loop`) decodes, frames and shows the newest frame. Frames that cannot be decoded are counted on the handoff; 30 in a row make the capture thread give up with the same message as before. Before, one thread did all of this per frame, so frames waited in the camera driver whenever the work took longer than one frame time.

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `kit doctor` | Pass | 12/12 checks | after `npm ci` in the worktree |
| New tests before the change | Fail (as expected) | compile errors | `FrameHandoff`, `decode_newest_frames` did not exist yet |
| `kit rust` (cargo fmt, cargo test, clippy `-D warnings`) | Pass | camframe-rust 32 passed, 1 ignored; check-panel-text 1 passed | after the review fixes; the ignored test is the timing probe |
| `kit unit --affected` | Pass | none affected | the JavaScript tests do not cover the Rust app |
| `cargo test --release -p camframe-rust frame_work_timing -- --ignored --nocapture` | Ran | p50 over 30 runs | numbers in the experiment file |

New unit tests in `camera.rs`:

- `the_frame_handoff_keeps_only_the_newest_frame`
- `decoding_skips_frames_that_a_newer_frame_replaced`
- `bad_frames_in_a_row_make_the_camera_give_up_and_a_good_frame_resets_the_count`
- `a_waiting_decoder_wakes_for_a_new_frame_and_for_close` (added after review; it guards against a hang on quit)
- `the_reading_thread_gives_up_on_read_errors_or_on_too_many_bad_frames` (added after review; tests `judge_read`, the reading thread's decision taken out of the loop)

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| Clap test on Lex's setup, usual settings, before and after | Not run | no camera here; steps in the experiment file |
| Clap test at the highest quality in Full screen with glow, before and after | Not run | no camera here |
| Camera switch and quality change still work on Windows and the Mac | Not run | CI has no camera; the demo pattern does not use this path |

## Regressions and surprises

- Not seen in the checks above. Risk to watch on hardware: one extra thread per camera session, and on a camera switch the old camera's last frame may show for one more frame.
- The lag the code can cause makes the picture late, so the sound seems early. If the clap test shows the sound itself late, the cause is outside CamFrame (for example an OBS audio sync offset).
