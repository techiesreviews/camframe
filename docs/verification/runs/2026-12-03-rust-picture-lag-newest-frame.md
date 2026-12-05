# Verification run: Rust app 0.1.0, decode only the newest camera frame — 2026-12-03

- **Commit:** `a2f4c5c` (last code change) on `build/tools-523-camframe-sound-lags-behind-the-picture`, with `dev` merged in at `952e714`; the commits after it change only documentation
- **Version:** 0.1.0 (unchanged; not released)
- **Observer:** agent (Claude Opus 5.5)
- **Environment:** Linux 7.0, AMD Ryzen 9 8945HS, for the local checks and timings
- **Cameras:** none (synthetic frames in the unit tests and the timing test)
- **Related change/PR:** PR https://github.com/techiesreviews/camframe/pull/78; Orbit TOOLS-523; `docs/experiments/2026-12-03-picture-lags-behind-the-sound.md`; `2026-12-02-rust-v0.1.0-no-go.md` (Lex: "sometimes it feels like the sound lags behind")

## What changed

`rust/app/src/camera.rs`: the capture thread now only opens, switches and reads the camera, and hands each frame to a one-frame `FrameHandoff`. A new frame replaces one that was not decoded yet. A decode thread (`camframe-decode`, scoped inside `run_webcam_loop`) decodes, frames and shows the newest frame. Each frame carries a camera session number; stopping, switching or opening a camera starts a new session, drops the waiting frame and clears the bad-frame count. The decode thread decodes without the handoff's lock and shows the result only under the lock and only if the session is unchanged, so neither a frame nor a failure message from the old camera can appear after a switch. A quality switch on the same camera always ends by showing the camera as live, so a failure message shown just before it cannot stay over the working camera. Frames that cannot be decoded are counted on the handoff; at 30 in a row the same message as before shows at once, the decode thread skips frames until a new session, and the capture thread gives up on its next read (worked or failed), stops the camera and reopens it. A guard closes the handoff even if the capture thread panics. Before, one thread did all of this per frame, so frames waited in the camera driver whenever the work took longer than one frame time.

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `kit doctor` | Pass | 12/12 checks | after merging `dev` in |
| New tests before the change | Fail (as expected) | compile errors, then three failing tests | first `FrameHandoff` and `decode_newest_frames` did not exist; later the three new tests failed before the session fix, and the quality-switch test failed before its fix |
| `kit rust` (cargo fmt, cargo test, clippy `-D warnings`) | Pass | camframe-rust 46 passed, 1 ignored | after the quality-switch fix; the ignored test is the timing probe |
| `git diff --check origin/dev...HEAD` | Pass | no output | whitespace check |
| Queue model (`python3 docs/experiments/2026-12-03-picture-lag-model.py`) | Ran | six rows | the same numbers as the experiment's results table |
| `kit unit --affected` | Pass | none affected | the JavaScript tests do not cover the Rust app |
| `cargo test --release -p camframe-rust frame_work_timing -- --ignored --nocapture` | Ran | p50 over 30 runs | numbers in the experiment file |

New unit tests in `camera.rs`:

- `the_frame_handoff_keeps_only_the_newest_frame`
- `decoding_skips_frames_that_a_newer_frame_replaced`
- `bad_frames_in_a_row_make_the_camera_give_up_and_a_good_frame_resets_the_count` (it also checks that the message shows at the 30th bad frame, and that a good frame after it is not shown and the reading thread still gives up; this part failed before its fix)
- `a_waiting_decoder_wakes_for_a_new_frame_and_for_close` (guards against a hang on quit; it waits until the decoder is really blocked before each wake-up)
- `a_frame_from_the_previous_camera_is_dropped_on_a_switch`
- `a_reading_thread_that_panics_still_ends_the_decoder`
- `the_reading_thread_gives_up_on_read_errors_or_on_too_many_bad_frames` (tests `judge_read`, the reading thread's decision taken out of the loop)
- `a_frame_being_decoded_during_a_switch_is_not_shown` (failed before the session fix)
- `a_bad_frame_from_the_previous_camera_does_not_hide_the_new_camera` (failed before the session fix)
- `the_reading_thread_gives_up_on_too_many_bad_frames_also_when_a_read_fails` (failed before its fix)
- `a_quality_switch_after_the_failure_message_shows_the_camera_again` (failed before its fix)

## Build and artifact checks

| Target/check | Result | Artifact/hash/notes |
| --- | --- | --- |
| Windows NSIS and portable (`rust-windows.yml`) | Not run here | runs in CI on the PR |
| macOS arm64 and x64 DMG/ZIP (`rust-macos.yml`) | Not run here | runs in CI on the PR |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| Clap test on Lex's setup before the fix, 2160p in Full screen | Done by Lex, 2026-12-05 | the picture 0.15–0.19 s after the sound |
| Repeat clap test with a build of `dev`, usual settings and 2160p in Full screen | Not run | no camera here; steps in the experiment file |
| Camera switch and quality change still work on Windows and the Mac | Not run | CI has no camera; the demo pattern does not use this path |

## Regressions and surprises

- Not seen in the checks above. Risk to watch on hardware: one extra thread per camera session.
- The lag the code can cause makes the picture late, so the sound seems early. Lex's clap test before the fix showed exactly that direction.
- Known and unchanged from before: a camera whose driver stops answering blocks the reading thread inside the driver's read call, as the single thread did before. The decode thread already shows the failure message at once when the frames go bad; a stuck driver call cannot be interrupted from outside.
- Not covered by a test: the reading thread's open, switch, give-up and reopen steps as a whole (that needs a fake camera).

## Release decision

- **Decision:** No-go
- **Reason:** the fix lands in `dev` but is not checked with a real camera yet; no release until the repeat clap test passes and Lex gives the go.
- **Known exceptions accepted by:** none
- **Follow-ups:** repeat clap test on Lex's setup with a build of `dev`; then mark the experiment Adopted or Rejected.
