# Experiment: the picture lags behind the sound in streams and recordings

- **Date started:** 2026-12-03
- **Owner:** agent (Claude Opus 5.5) for Orbit TOOLS-523
- **Status:** Running (the fix landed in `dev` with PR #78 and ships in Rust app 0.1.1; Lex judged a clap test with the fix by eye, with the computer and settings not written down, so it still waits for a measured repeat clap test on a real camera)
- **Related issue/PR/ADR:** Orbit TOOLS-523; PR https://github.com/techiesreviews/camframe/pull/78; `docs/verification/runs/2026-12-02-rust-v0.1.0-no-go.md` (Lex: "sometimes it feels like the sound lags behind"); ADR 0028 (the Electron 0.9.0 camera delay, 17 ms p50)
- **Baseline commit/version:** `6e61328` on `dev`, Rust app 0.1.0

## Question

Where, in the Rust app's camera path, can the picture fall behind the microphone during a live stream or a recording, and by how much?

## Hypothesis and success threshold

CamFrame only shows the camera. OBS (or the recorder) takes the microphone directly, so any delay inside CamFrame makes the picture late, and the sound seems early compared with the picture. The hypothesis: the capture thread does all the work for a frame (decode, framing, glow) before it asks the camera for the next frame. While that work takes less than one frame time (16.7 ms at 60 fps) nothing waits. When it takes longer, frames wait in the camera driver and the picture shows old frames.

Success: with the fix, CamFrame's own picture delay stays within one frame time plus the work for one frame, also when the work is slower than the camera, instead of growing to the number of driver buffers times the frame time.

## Baseline

The capture loop in `rust/app/src/camera.rs` (`run_webcam_loop` at `6e61328`) calls `camera.frame()`, decodes the frame to BGRA, resamples it to the camera surface, makes the glow when it is on, and only then calls `frame()` again. How the camera driver behaves while CamFrame is busy:

- **Windows (Media Foundation, nokhwa 0.10.11):** a synchronous `ReadSample` hands out frames in the order they arrived. Frames that arrive while CamFrame is busy wait in the driver's buffers (typically about 4) and are handed out one by one, oldest first.
- **macOS (AVFoundation, nokhwa 0.10.11):** frames go into an unbounded channel. `frame()` takes the oldest waiting frame and then throws the newer ones away, so the picture shown is the oldest of the waiting frames.

The UI side was already fine: the frame slot holds one frame and the wake channel holds one message, so the window never queues old frames.

Measured work per frame, release build, AMD Ryzen 9 8945HS (Linux), p50 over 30 runs after 3 warm-up runs:

| Step | 720p | 1080p | 2160p |
| --- | --- | --- | --- |
| Decode MJPEG (zune-jpeg) | 4.6 ms | 10.0 ms | 39.9 ms |
| Decode YUYV | 4.7 ms | 11.1 ms | 43–55 ms |
| Decode NV12 | 5.2 ms | 12.1 ms | 45–58 ms |

| Framing (from a 1080p frame) | Time |
| --- | --- |
| to a 576 × 576 bubble (288 pt at 2×) | 0.2 ms |
| to 1080 × 1080 | 0.7 ms |
| to 1920 × 1080 full screen | 1.3 ms |
| to 3840 × 2160 full screen | 5.5 ms (20 ms from a 2160p frame) |

| Glow (`blur_halo`) | Time |
| --- | --- |
| bubble size 288 | 0.5 ms |
| bubble size 576 | 1.9 ms |

The JPEG test frames were made with Pillow (quality 85, 4:2:2), like a webcam's MJPEG. YUYV and NV12 timings use a flat grey frame (the 2160p range spans flat grey and a real picture).

## Variants

- **Baseline:** one thread reads, decodes, frames and shows each frame before reading the next.
- **A, newest frame (PR https://github.com/techiesreviews/camframe/pull/78):** the capture thread keeps opening, switching and reading the camera. It hands each frame (a fast copy) to a one-frame `FrameHandoff`; a new frame replaces one that was not decoded yet. A second thread, `camframe-decode`, started with `std::thread::scope` inside `run_webcam_loop`, decodes, frames and shows the newest frame. Each frame carries a camera session number. Stopping, switching or opening a camera starts a new session, drops the waiting frame and clears the bad-frame count. The decode thread decodes without holding the handoff's lock, then shows the frame only while it holds the lock and only if the session has not changed, so a frame that was being decoded during a switch is thrown away instead of shown over the new camera. A quality switch on the same camera always ends by showing the camera as live, so a failure message from the old mode cannot stay over the new one. Frames that could not be decoded are counted on the handoff; after 30 in a row the message shows at once, with the same words as before, and the decode thread skips frames until a new session starts, so a good frame cannot hide the message. The capture thread then gives up on its next read, whether that read worked or failed, starts a new session, stops the camera and reopens it a second later. The handoff is closed even if the capture thread panics, so quitting cannot hang.

## Method

1. Timing: `cargo test --release -p camframe-rust frame_work_timing -- --ignored --nocapture` in `rust/` (set `CAMFRAME_JPEG_DIR` to a folder with `frame-720.jpg`, `frame-1080.jpg` and `frame-2160.jpg` for MJPEG). The test is in `rust/app/src/camera.rs` and is ignored in normal runs because it measures the machine it runs on.
2. Queue model: `python3 docs/experiments/2026-12-03-picture-lag-model.py` simulates 20 s of camera frames for each case, skips the first quarter, and reports how old the shown frame is when CamFrame shows it (median and maximum). It assumes 4 driver buffers on Windows; the real number depends on the driver. Variant A uses one model ("newest") for both systems: its reading thread asks for the next frame as soon as it has handed one over, so frames no longer pile up in the driver on either system, and the macOS "oldest waiting frame" rule has at most one frame to choose from.
3. Unit tests (automated, in `camera.rs`): the handoff keeps only the newest of three frames; when two frames wait, only the newer one is decoded and shown; a waiting decoder wakes for a new frame and for the end of reading; the bad-frame count reaches the limit after 30 bad frames, the failed-camera message shows at that moment, one good frame below the limit resets the count, and a good frame after the limit is not shown and still makes the reading thread give up; a frame waiting when the camera is switched is not shown; a frame that is being decoded when the camera is switched is not shown either; a quality switch right after the failed-camera message shows the camera as live again; a bad frame from the previous camera neither counts against the new camera nor replaces its "live" status; a panic while reading still ends the decoder; and the reading thread's decision (`judge_read`) gives up with the failed-camera message once that limit is reached, also when the read itself failed, gives up on 30 read errors in a row with their own message, and resets the read errors after a good read.
4. Clap test before the fix (Lex, 2026-12-05, 2160p in Full screen): the picture came 0.15–0.19 s after the sound.
5. Not possible here: this Linux machine has no camera, and the Windows and macOS CI runners have none either, so no real-camera measurement of the fix was made.

The queue model prints the rows of the first results table below, in the same order and columns. Where the maximum equals the median, the table shows one number.

## Results

How old the picture is when CamFrame shows it, CamFrame's part only (median, maximum in brackets). OBS, the screen refresh and the encoder add the same delay in every column.

| Case | Camera | Work per frame | Windows, baseline | Mac, baseline | Variant A |
| --- | --- | --- | --- | --- | --- |
| 720p MJPEG, bubble (the default) | 60 fps | 5.0 ms | 5 ms | 5 ms | 5 ms |
| 1080p MJPEG, bubble with glow | 60 fps | 12.4 ms | 12 ms | 12 ms | 12 ms |
| 1080p NV12/YUYV (HDMI capture card), full screen with glow | 60 fps | 15.3 ms | 15 ms | 15 ms | 15 ms |
| the same with the CPU 1.5× slower (OBS encoding at the same time) | 60 fps | 23 ms | 107 ms (115) | 38 ms (46) | 31 ms (40) |
| 2160p MJPEG, bubble | 30 fps | 40.6 ms | 186 ms (203) | 65 ms (81) | 57 ms (74) |
| 2160p NV12 (HDMI capture card), full screen | 30 fps | 80 ms | 380 ms (400) | 140 ms (160) | 93 ms (113) |

| Variant | Automated evidence | Manual evidence | Outcome |
| --- | --- | --- | --- |
| Baseline | timing test and queue model above | Lex: "sometimes it feels like the sound lags behind" (platform not recorded); Lex's clap test on 2026-12-05 at 2160p in Full screen: the picture 0.15–0.19 s after the sound | the picture is late, as the model predicts once the work per frame is longer than the frame time (Windows 100–400 ms, Mac 40–140 ms in the model) |
| A | the eleven new unit tests pass in `kit rust` (cargo test and Clippy); the timing probe is ignored there and was run by hand; `kit unit --affected` finds no JavaScript test affected | Lex judged a clap test with the fix by eye (2026-12-05, computer and settings not written down); not measured | waits for a measured repeat clap test on Lex's setup |

## Interpretation

- At the default setting (720p bubble) on a fast CPU, CamFrame adds about 5 ms and nothing queues. The problem starts only when the work for one frame takes longer than the camera's frame time: higher quality, full screen, glow, a capture card's raw formats, or OBS encoding on the same CPU. That fits "sometimes".
- Once it starts, Windows shows frames in order, 100–400 ms old, and stays that far behind for as long as the work stays slow. The Mac shows the oldest waiting frame, 40–140 ms old. Variant A cuts the Windows numbers to about 30–95 ms (31, 57 and 93 ms) and the Mac numbers by up to a third (38, 65 and 140 ms become 31, 57 and 93 ms); it cannot make a frame that takes 80 ms to decode show sooner than 80 ms.
- The direction matters. A late picture makes the sound seem early. If the sound were late compared with the lips, the cause would be outside CamFrame's picture path, for example an audio sync offset in OBS or a microphone delay. Lex's clap test on 2026-12-05 settled this: the picture was 0.15–0.19 s late, at 2160p in Full screen, the case where the model shows frames waiting in the driver.
- Not proven: the number of driver buffers on Lex's camera (4 is assumed), the speed of Lex's CPU, the camera format, and whether he streamed from Windows or the Mac.

## Clap test (for the real-camera check)

1. In OBS, start a local recording with CamFrame's window (or the screen with CamFrame on it) and the microphone, as for a stream.
2. Clap once, hands in front of the camera, three times with a few seconds between claps. Do this once at the usual settings and once at the highest quality in Full screen with glow on.
3. Open the recording in an editor that shows the sound wave (DaVinci Resolve works). Step to the first frame where the hands touch, and compare it with the start of the clap in the sound wave.
4. Picture after the sound: CamFrame's picture is late (this experiment). Sound after the picture: look at OBS's audio sync offset and the microphone path instead.

## Disposition

Running, on purpose: the record cannot be Adopted until a camera shows the fix works. Variant A landed in `dev` with PR #78 and ships in Rust app 0.1.1 (`docs/verification/runs/2026-12-05-rust-v0.1.1-go.md`). Lex judged his clap test with the fix by eye and accepted that, with the computer and settings not written down, as check 8 of the 0.1.1 Go; that is not a measured result, so it does not settle this record. The timing test stays in `camera.rs` as an ignored test; the queue model is `docs/experiments/2026-12-03-picture-lag-model.py`. Next step: a repeat clap test on Lex's setup with a build of `dev`, at the usual settings and at 2160p in Full screen; then mark this record Adopted (picture within about one frame of the sound) or Rejected.
