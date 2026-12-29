//! Native webcam capture + BGRA conversion for GPUI (`nokhwa` native backend + pure-Rust `zune-jpeg`).
//!
//! A driver thread reads frames as fast as the camera sends them. The capture loop hands only
//! the newest frame to the decoder, so a slow decode no longer holds up the camera reads and the UI
//! never queues old frames (TOOLS-523). Also includes a deterministic `--demo-pattern` source for camera-less CI
//! verification.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use camframe_core::camera::{Device, DeviceChoice, Selection};
use camframe_core::framing::visible_source_rect;
use camframe_core::settings::{CameraPosition, Resolution};

use nokhwa::utils::{ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType};
use nokhwa::{Buffer, Camera};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Target capture resolution matching CamFrame 0.9.0 default (`720p`).
const MIN_FRAME_RATE: u32 = 30;
const SMOOTH_FRAME_RATE: u32 = 50;
const MAX_CONSECUTIVE_FAILURES: u32 = 30;

// The camera messages use CamFrame 0.9.0's exact words (src/camera-session.js `cameraErrorMessage`).
#[cfg(target_os = "macos")]
const CAMERA_BLOCKED_MESSAGE: &str = "Camera access is blocked. In System Settings, allow CamFrame to use the camera.";
#[cfg(target_os = "windows")]
const CAMERA_BLOCKED_MESSAGE: &str =
    "Camera access is blocked. In Windows Settings, allow camera access for desktop apps.";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const CAMERA_BLOCKED_MESSAGE: &str =
    "Camera access is blocked. Allow CamFrame to use the camera in system privacy settings.";
const CAMERA_LOST_MESSAGE: &str = "Your camera was disconnected. CamFrame will show it again when it is back.";
const RETRY_DELAY: Duration = Duration::from_secs(1);
const CAMERA_IN_USE_MESSAGE: &str = "This camera is already in use by another app.";
const CAMERA_FAILED_MESSAGE: &str = "CamFrame could not start this camera.";
/// 0.9.0 has no separate message for "no camera connected": it shows its general one.
const NO_CAMERA_MESSAGE: &str = CAMERA_FAILED_MESSAGE;

const DECODABLE_FORMATS: [FrameFormat; 6] = [
    FrameFormat::MJPEG,
    FrameFormat::YUYV,
    FrameFormat::NV12,
    FrameFormat::RAWRGB,
    FrameFormat::RAWBGR,
    FrameFormat::GRAY,
];

/// A decoded frame in GPUI's native BGRA8 layout.
#[derive(Clone)]
pub struct BgraFrame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// Desired output framing for the camera surface: its size in device pixels, the mirror, and the
/// framing origin (percent) and zoom (percent) from Preferences.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputView {
    pub width: u32,
    pub height: u32,
    pub mirror: bool,
    pub position: CameraPosition,
    pub zoom: u32,
}

impl Default for OutputView {
    fn default() -> Self {
        OutputView { width: 288, height: 288, mirror: true, position: CameraPosition { x: 50.0, y: 50.0 }, zoom: 100 }
    }
}

#[derive(Clone, Debug)]
pub enum CameraStatus {
    Starting,
    Live,
    DemoPattern,
    Unavailable(String),
}

#[derive(Clone)]
pub struct DisplayFrame {
    pub source: (u32, u32),
    pub image: BgraFrame,
}

#[derive(Default)]
pub struct CameraSlot {
    pub frame: Mutex<Option<DisplayFrame>>,
    pub status: Mutex<Option<CameraStatus>>,
    pub view: Mutex<Option<OutputView>>,
    pub request: Mutex<CaptureRequest>,
    pub devices: Mutex<Vec<Device>>,
    pub selected: Mutex<Option<Device>>,
    pub effect: Mutex<Option<(camframe_core::settings::Shape, u32, u32, u32)>>,
    pub halo: Mutex<Option<BgraFrame>>,
    inventory: Mutex<Option<Result<Vec<nokhwa::utils::CameraInfo>, String>>>,
    pub rejection: Mutex<Option<(CaptureRequest, Resolution, String)>>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct CaptureRequest {
    /// A menu choice can use the saved path again after a camera returned under another path.
    pub choice: u64,
    pub device: String,
    pub label: String,
    pub resolution: Resolution,
}

impl CaptureRequest {
    fn selection(&self) -> Selection {
        Selection::new(Device { id: self.device.clone(), label: self.label.clone() })
    }
}

fn camera_label(name: &str, index: usize) -> String {
    if name.trim().is_empty() { format!("Camera {}", index + 1) } else { name.trim().into() }
}

fn device_id(info: &nokhwa::utils::CameraInfo) -> String {
    let unique = info.misc();
    if unique.is_empty() { info.index().as_string() } else { unique }
}

fn identity(info: &nokhwa::utils::CameraInfo) -> Device {
    Device { id: device_id(info), label: info.human_name().trim().into() }
}

fn failure_message(message: &str, opened: bool) -> &str {
    if opened && message == CAMERA_FAILED_MESSAGE { CAMERA_LOST_MESSAGE } else { message }
}

pub fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct CameraWorker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    scan: Option<JoinHandle<()>>,
}

impl CameraWorker {
    pub fn start(
        demo_pattern: bool,
        initial_view: OutputView,
        slot: Arc<CameraSlot>,
        wake: async_channel::Sender<()>,
    ) -> Self {
        *lock_unpoisoned(&slot.view) = Some(initial_view);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let scan = if demo_pattern {
            None
        } else {
            let stop = Arc::clone(&stop);
            let slot = Arc::clone(&slot);
            let wake = wake.clone();
            Some(std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let result = nokhwa::query(ApiBackend::Auto).map_err(|error| classify_error(&error.to_string()));
                    if let Ok(devices) = &result {
                        *lock_unpoisoned(&slot.devices) = devices
                            .iter()
                            .enumerate()
                            .map(|(i, info)| Device { id: device_id(info), label: camera_label(&info.human_name(), i) })
                            .collect();
                    }
                    *lock_unpoisoned(&slot.inventory) = Some(result);
                    let _ = wake.try_send(());
                    for _ in 0..10 {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }))
        };
        let handle = std::thread::Builder::new()
            .name("camframe-capture".into())
            .spawn(move || {
                // Without a camera the bubble keeps the message on screen, as in 0.9.0; the
                // test picture shows only when asked for with --demo-pattern.
                if demo_pattern {
                    run_demo_loop(&stop_flag, &slot, &wake);
                } else {
                    run_webcam_loop(&stop_flag, &slot, &wake);
                }
            })
            .ok();
        Self { stop, handle, scan }
    }

    /// Setting it ends the worker's threads.
    #[cfg(test)]
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }
}

impl Drop for CameraWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        if let Some(scan) = self.scan.take() {
            let _ = scan.join();
        }
    }
}

fn publish_status(slot: &CameraSlot, wake: &async_channel::Sender<()>, status: CameraStatus) {
    *lock_unpoisoned(&slot.status) = Some(status);
    let _ = wake.try_send(());
}

/// The glow for a frame, when the glow is on.
fn halo_for(slot: &CameraSlot, frame: &BgraFrame) -> Option<BgraFrame> {
    let effect = *lock_unpoisoned(&slot.effect);
    effect.map(|(shape, size, amount, opacity)| blur_halo(frame, shape, size, amount, opacity))
}

fn store_frame(slot: &CameraSlot, wake: &async_channel::Sender<()>, frame: DisplayFrame, halo: Option<BgraFrame>) {
    if let Some(halo) = halo {
        *lock_unpoisoned(&slot.halo) = Some(halo);
    }
    *lock_unpoisoned(&slot.frame) = Some(frame);
    let _ = wake.try_send(());
}

fn run_demo_loop(stop: &AtomicBool, slot: &CameraSlot, wake: &async_channel::Sender<()>) {
    publish_status(slot, wake, CameraStatus::DemoPattern);
    let mut tick: u32 = 0;
    while !stop.load(Ordering::Relaxed) {
        let view = lock_unpoisoned(&slot.view).unwrap_or_default();
        let pattern = generate_demo_pattern(640, 360, tick);
        let frame = frame_for_display(&pattern, view).expect("a complete demo frame");
        let halo = halo_for(slot, &frame.image);
        store_frame(slot, wake, frame, halo);
        tick = tick.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(33));
    }
}

/// Counts camera frames in a row that could not be read or decoded.
#[derive(Default)]
struct FailureCount(u32);

impl FailureCount {
    /// Adds one failure and says whether the camera should now give up.
    fn add(&mut self) -> bool {
        self.0 += 1;
        self.0 >= MAX_CONSECUTIVE_FAILURES
    }

    fn reset(&mut self) {
        self.0 = 0;
    }
}

fn camera_unavailable(slot: &CameraSlot, wake: &async_channel::Sender<()>, message: impl Into<String>) {
    publish_without_picture(slot, wake, CameraStatus::Unavailable(message.into()));
}

/// Shows a status that goes with no picture, and drops the picture and glow not shown yet.
fn publish_without_picture(slot: &CameraSlot, wake: &async_channel::Sender<()>, status: CameraStatus) {
    *lock_unpoisoned(&slot.frame) = None;
    *lock_unpoisoned(&slot.halo) = None;
    publish_status(slot, wake, status);
}

/// Passes camera frames from the reading thread to the decoding thread. It holds one frame: a new
/// frame replaces one that was not decoded yet, so a slow decode skips frames instead of falling
/// behind. If frames waited in the camera driver instead, the picture would show up to a few
/// hundred milliseconds late and lag behind the sound in streams and recordings (TOOLS-523).
#[derive(Default)]
struct FrameHandoff {
    state: Mutex<HandoffState>,
    ready: Condvar,
}

#[derive(Default)]
struct HandoffState {
    /// The newest frame not decoded yet, with the camera session it came from.
    waiting: Option<(u64, Buffer)>,
    /// Whether reading has ended.
    closed: bool,
    /// Goes up each time a camera is stopped, switched or opened, so the decoding thread can tell
    /// a frame from an earlier camera.
    session: u64,
    /// Frames in a row from this session that could not be decoded.
    bad_frames: u32,
    /// How many threads are waiting inside `take()`, so a test can wake a thread that really waits.
    #[cfg(test)]
    blocked: u32,
}

impl HandoffState {
    fn too_many_bad_frames(&self) -> bool {
        self.bad_frames >= MAX_CONSECUTIVE_FAILURES
    }

    /// Whether a frame from `session` may still be shown or counted.
    fn accepts(&self, session: u64) -> bool {
        session == self.session && !self.too_many_bad_frames()
    }
}

impl FrameHandoff {
    /// Offers a new frame, replacing any frame not decoded yet.
    fn put(&self, frame: Buffer) {
        let mut state = lock_unpoisoned(&self.state);
        state.waiting = Some((state.session, frame));
        drop(state);
        self.ready.notify_one();
    }

    /// Waits for the newest frame and its camera session. Returns `None` once reading has ended
    /// and no frame is left.
    fn take(&self) -> Option<(u64, Buffer)> {
        let mut state = lock_unpoisoned(&self.state);
        loop {
            if let Some(frame) = state.waiting.take() {
                return Some(frame);
            }
            if state.closed {
                return None;
            }
            #[cfg(test)]
            {
                state.blocked += 1;
            }
            state = self.ready.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner());
            #[cfg(test)]
            {
                state.blocked -= 1;
            }
        }
    }

    /// Starts a new camera session, when a camera is stopped, switched or opened. The frame not
    /// decoded yet is dropped, a frame being decoded is no longer shown, and bad frames are counted
    /// from zero. The decoding thread shows frames only while it holds the
    /// same lock, so once this returns nothing from the earlier camera can reach the screen.
    fn start_new_session(&self) {
        let mut state = lock_unpoisoned(&self.state);
        state.session = state.session.wrapping_add(1);
        state.waiting = None;
        state.bad_frames = 0;
    }

    /// Ends reading; the decoding thread finishes after the frame it still has.
    fn close(&self) {
        lock_unpoisoned(&self.state).closed = true;
        self.ready.notify_one();
    }

    fn too_many_bad_frames(&self) -> bool {
        lock_unpoisoned(&self.state).too_many_bad_frames()
    }
}

/// Closes the handoff when reading ends, also when the reading thread panics, so the decoding
/// thread never waits forever and quitting cannot hang.
struct CloseOnDrop<'a>(&'a FrameHandoff);

impl Drop for CloseOnDrop<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Decodes one camera frame from camera session `session`, frames it for the camera surface and
/// shows it. A frame that cannot be decoded counts towards giving up on the camera. At the limit
/// the capture loop, which knows whether this camera ever ran, stops it and shows the message
/// within about 50 ms. Until then frames are skipped and the limit stays reached. A frame whose
/// camera was stopped or switched while it was decoded is neither shown nor counted.
fn decode_and_show(
    session: u64,
    frame: Buffer,
    handoff: &FrameHandoff,
    slot: &CameraSlot,
    wake: &async_channel::Sender<()>,
) {
    if !lock_unpoisoned(&handoff.state).accepts(session) {
        return;
    }
    // The slow work runs without the lock, so the reading thread never waits for it.
    let res = frame.resolution();
    let shown = decode_for_display(frame.source_frame_format(), frame.buffer(), res.width(), res.height(), || {
        lock_unpoisoned(&slot.view).unwrap_or_default()
    })
    .map(|framed| {
        let halo = halo_for(slot, &framed.image);
        (framed, halo)
    });
    let mut state = lock_unpoisoned(&handoff.state);
    if !state.accepts(session) {
        return;
    }
    match shown {
        Some((framed, halo)) => {
            state.bad_frames = 0;
            store_frame(slot, wake, framed, halo);
        }
        None => state.bad_frames += 1,
    }
}

/// What the reading thread does with one camera read.
#[derive(Debug, PartialEq)]
enum ReadOutcome<T> {
    /// Hand the frame to the decoding thread.
    Show(T),
    /// The read failed; try again.
    Retry,
    /// Stop the camera and show this message.
    GiveUp(String),
}

/// Decides what to do with one camera read. Once too many frames in a row could not be decoded it
/// gives up, whatever the read gave. Otherwise a good read resets the read failures, and read
/// errors give up after `MAX_CONSECUTIVE_FAILURES`.
fn judge_read<T>(read: Result<T, String>, too_many_bad_frames: bool, failures: &mut FailureCount) -> ReadOutcome<T> {
    if too_many_bad_frames {
        return ReadOutcome::GiveUp(CAMERA_FAILED_MESSAGE.to_string());
    }
    match read {
        Ok(frame) => {
            failures.reset();
            ReadOutcome::Show(frame)
        }
        Err(message) if failures.add() => ReadOutcome::GiveUp(message),
        Err(_) => ReadOutcome::Retry,
    }
}

/// Ends a quality switch on the same camera, whether the new quality worked or the old one was
/// restored, and shows the camera as live. The new session comes first, so no frame from before
/// the switch can follow the status, and bad frames of the old mode no longer count.
fn finish_switch(handoff: &FrameHandoff, slot: &CameraSlot, wake: &async_channel::Sender<()>) {
    handoff.start_new_session();
    publish_status(slot, wake, CameraStatus::Live);
}

/// Decodes and shows the newest camera frame, over and over, until reading ends.
fn decode_newest_frames(handoff: &FrameHandoff, slot: &CameraSlot, wake: &async_channel::Sender<()>) {
    while let Some((session, frame)) = handoff.take() {
        decode_and_show(session, frame, handoff, slot, wake);
    }
}

/// Streams the chosen camera until `stop` is set. When the camera cannot start, or stops sending
/// usable frames, the status shows why. Reading and decoding run on separate threads so that the
/// camera's frames never wait in its driver while a slow frame is decoded.
fn run_webcam_loop(stop: &AtomicBool, slot: &CameraSlot, wake: &async_channel::Sender<()>) {
    let handoff = FrameHandoff::default();
    std::thread::scope(|scope| {
        let decoder = std::thread::Builder::new()
            .name("camframe-decode".into())
            .spawn_scoped(scope, || decode_newest_frames(&handoff, slot, wake));
        if decoder.is_err() {
            return camera_unavailable(slot, wake, CAMERA_FAILED_MESSAGE);
        }
        let _close = CloseOnDrop(&handoff);
        read_camera_frames(stop, slot, wake, &handoff);
    });
}

/// Ask for permission before starting the capture loop.
fn read_camera_frames(stop: &AtomicBool, slot: &CameraSlot, wake: &async_channel::Sender<()>, handoff: &FrameHandoff) {
    #[cfg(target_os = "macos")]
    if let Err(msg) = wait_for_camera_permission(stop) {
        return camera_unavailable(slot, wake, msg);
    }

    supervise_camera(stop, slot, wake, handoff, start_driver);
}

// The macOS backend can wait indefinitely inside frame() after unplug. A driver owns only
// its own channels. Dropping the receiver cuts off even late reads from that camera.
struct Driver {
    events: mpsc::Receiver<DriverEvent>,
    quality: mpsc::Sender<CaptureRequest>,
}

enum DriverEvent {
    Opened,
    Failed(String),
    Read(Result<Buffer, String>),
    Switched(Option<(CaptureRequest, Resolution, String)>),
}

fn switch_quality(current: &mut Camera, resolution: Resolution) -> Result<(), String> {
    let old = current.camera_format();
    let switched = current
        .compatible_camera_formats()
        .map_err(|error| error.to_string())
        .and_then(|formats| {
            pick_best_format(&formats, resolution).ok_or_else(|| "This quality is not available.".to_string())
        })
        .and_then(|best| {
            current
                .set_camera_requset(RequestedFormat::with_formats(RequestedFormatType::Exact(best), &DECODABLE_FORMATS))
                .map_err(|error| error.to_string())
        });
    if let Err(error) = switched {
        let _ = current
            .set_camera_requset(RequestedFormat::with_formats(RequestedFormatType::Exact(old), &DECODABLE_FORMATS));
        let _ = current.open_stream();
        return Err(format!("{} The previous quality is kept.", classify_error(&error)));
    }
    Ok(())
}

fn start_driver(index: CameraIndex, device: &Device, resolution: Resolution) -> Result<Driver, String> {
    let (events, rx) = mpsc::sync_channel(1);
    let (quality, requests) = mpsc::channel::<CaptureRequest>();
    let expected = device.id.clone();
    std::thread::Builder::new()
        .name("camframe-driver".into())
        .spawn(move || {
            let result = open_preferred_camera(index, resolution).and_then(|mut camera| {
                // A device can disappear while the driver resolves its path.
                if device_id(camera.info()) != expected {
                    return Err(CAMERA_FAILED_MESSAGE.into());
                }
                camera.open_stream().map_err(|error| classify_error(&error.to_string()))?;
                Ok(camera)
            });
            let mut camera = match result {
                Ok(camera) => camera,
                Err(error) => {
                    let _ = events.send(DriverEvent::Failed(error));
                    return;
                }
            };
            let mut working = resolution;
            let mut event = DriverEvent::Opened;
            while events.send(event).is_ok() {
                event = match requests.try_recv() {
                    Ok(request) => {
                        let rejection = match switch_quality(&mut camera, request.resolution) {
                            Ok(()) => {
                                working = request.resolution;
                                None
                            }
                            Err(error) => Some((request, working, error)),
                        };
                        DriverEvent::Switched(rejection)
                    }
                    Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => {
                        DriverEvent::Read(camera.frame().map_err(|e| classify_error(&e.to_string())))
                    }
                };
            }
            let _ = camera.stop_stream();
        })
        .map_err(|_| CAMERA_FAILED_MESSAGE.to_string())?;
    Ok(Driver { events: rx, quality })
}

fn supervise_camera(
    stop: &AtomicBool,
    slot: &CameraSlot,
    wake: &async_channel::Sender<()>,
    handoff: &FrameHandoff,
    mut start: impl FnMut(CameraIndex, &Device, Resolution) -> Result<Driver, String>,
) {
    let mut driver: Option<Driver> = None;
    let mut pending = lock_unpoisoned(&slot.request).clone();
    let mut selection = pending.selection();
    if pending.choice != 0 && !pending.device.is_empty() {
        selection.pin_choice();
    }
    let mut active = Device::default();
    let mut next_attempt = Instant::now();
    let mut quality_at = None;
    let mut blocked = false;
    let mut devices = Vec::new();
    let mut identities = Vec::new();
    let mut seen_inventory = false;
    let mut failures = FailureCount::default();
    while !stop.load(Ordering::Relaxed) {
        let wanted = lock_unpoisoned(&slot.request).clone();
        // Resolve a Scene and decide whether to reuse the stream against the same scan.
        let scan = lock_unpoisoned(&slot.inventory).take();
        if let Some(Ok(list)) = &scan {
            identities = list.iter().map(identity).collect();
        }
        if wanted.device != pending.device || wanted.choice != pending.choice {
            let mut next = wanted.selection();
            if wanted.choice != pending.choice && !wanted.device.is_empty() {
                // A just-picked camera may have vanished between the menu and this scan.
                next.pin_choice();
            }
            // A Scene can name the old path of a camera that returned under a new one.
            let reusable = driver.is_some()
                && match next.choose(&identities) {
                    DeviceChoice::Open(i) => identities[i].id == active.id,
                    DeviceChoice::UseDefault => {
                        next = Selection::default();
                        identities.first().is_some_and(|device| device.id == active.id)
                    }
                    DeviceChoice::Wait => false,
                };
            if reusable {
                next.attempted(&active, selection.opened);
            } else {
                driver = None;
                handoff.start_new_session();
                // The previous camera's picture must not stay up while the next one opens.
                publish_without_picture(slot, wake, CameraStatus::Starting);
                next_attempt = Instant::now();
                quality_at = None;
                *lock_unpoisoned(&slot.selected) = None;
            }
            selection = next;
            blocked = false;
        }
        if wanted.resolution != pending.resolution && driver.is_some() {
            quality_at = Some(Instant::now() + Duration::from_millis(200));
        }
        pending = wanted;
        if let Some(scan) = scan {
            match scan {
                Ok(list) => {
                    seen_inventory = true;
                    devices = list;
                    if driver.is_some() && !identities.iter().any(|info| info.id == active.id) {
                        driver = None;
                        handoff.start_new_session();
                        camera_unavailable(slot, wake, failure_message(CAMERA_FAILED_MESSAGE, selection.opened));
                        next_attempt = Instant::now() + RETRY_DELAY;
                    }
                }
                Err(message) => {
                    seen_inventory = false;
                    if driver.is_none() && !blocked {
                        blocked = message == CAMERA_BLOCKED_MESSAGE;
                        camera_unavailable(slot, wake, failure_message(&message, selection.opened));
                    }
                }
            }
        }
        if driver.is_none() && seen_inventory && !blocked && Instant::now() >= next_attempt {
            next_attempt = Instant::now() + RETRY_DELAY;
            let i = match selection.choose(&identities) {
                DeviceChoice::UseDefault => {
                    // This run follows the default. Keep the saved choice for the next launch.
                    selection = Selection::default();
                    0
                }
                DeviceChoice::Wait => {
                    camera_unavailable(slot, wake, failure_message(NO_CAMERA_MESSAGE, selection.opened));
                    continue;
                }
                DeviceChoice::Open(i) => i,
            };
            let info = &devices[i];
            active = identities[i].clone();
            let index =
                if info.misc().is_empty() { info.index().clone() } else { CameraIndex::String(active.id.clone()) };
            *lock_unpoisoned(&slot.selected) =
                Some(Device { id: active.id.clone(), label: camera_label(&active.label, i) });
            selection.attempted(&active, false);
            quality_at = None;
            failures.reset();
            match start(index, &active, pending.resolution) {
                Ok(next) => driver = Some(next),
                Err(error) => camera_unavailable(slot, wake, failure_message(&error, selection.opened)),
            }
        }
        let Some(current) = driver.as_ref() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if quality_at.is_some_and(|at| Instant::now() >= at) {
            let _ = current.quality.send(pending.clone());
            quality_at = None;
        }
        let failure = match current.events.recv_timeout(Duration::from_millis(50)) {
            Ok(DriverEvent::Opened) => {
                selection.attempted(&active, true);
                publish_status(slot, wake, CameraStatus::Live);
                continue;
            }
            Ok(DriverEvent::Switched(rejected)) => {
                if rejected.is_some() {
                    *lock_unpoisoned(&slot.rejection) = rejected;
                }
                finish_switch(handoff, slot, wake);
                continue;
            }
            Ok(DriverEvent::Failed(message)) => message,
            Ok(DriverEvent::Read(read)) => match judge_read(read, handoff.too_many_bad_frames(), &mut failures) {
                ReadOutcome::Show(buffer) => {
                    handoff.put(buffer);
                    continue;
                }
                ReadOutcome::Retry => {
                    std::thread::sleep(Duration::from_millis(16));
                    continue;
                }
                ReadOutcome::GiveUp(message) => message,
            },
            Err(mpsc::RecvTimeoutError::Timeout) if !handoff.too_many_bad_frames() => continue,
            Err(_) => CAMERA_FAILED_MESSAGE.into(),
        };
        driver = None;
        handoff.start_new_session();
        blocked = failure == CAMERA_BLOCKED_MESSAGE;
        camera_unavailable(slot, wake, failure_message(&failure, selection.opened));
        next_attempt = Instant::now() + RETRY_DELAY;
    }
}

#[cfg(target_os = "macos")]
fn wait_for_camera_permission(stop: &AtomicBool) -> Result<(), String> {
    if nokhwa::nokhwa_check() {
        return Ok(());
    }
    let (answer_tx, answer_rx) = std::sync::mpsc::channel::<bool>();
    nokhwa::nokhwa_initialize(move |granted| {
        let _ = answer_tx.send(granted);
    });
    // The prompt waits for the person, so keep waiting (in short steps) until they answer or quit.
    while !stop.load(Ordering::Relaxed) {
        match answer_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(true) => return Ok(()),
            Ok(false) => return Err(CAMERA_BLOCKED_MESSAGE.into()),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(CAMERA_BLOCKED_MESSAGE.into());
            }
        }
    }
    Err("Camera permission prompt closed".into())
}

fn open_preferred_camera(index: CameraIndex, resolution: Resolution) -> Result<Camera, String> {
    let initial_request =
        RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera = Camera::new(index, initial_request).map_err(|err| classify_error(&err.to_string()))?;

    if let Ok(formats) = camera.compatible_camera_formats()
        && let Some(best) = pick_best_format(&formats, resolution)
    {
        let exact = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::Exact(best));
        let _ = camera.set_camera_requset(exact);
    }

    Ok(camera)
}

fn pick_best_format(formats: &[CameraFormat], resolution: Resolution) -> Option<CameraFormat> {
    let (target_width, target_height) = resolution.size();
    let tier = |f: &CameraFormat| -> u8 {
        let fps = f.frame_rate();
        if fps >= SMOOTH_FRAME_RATE {
            0
        } else if fps >= MIN_FRAME_RATE {
            1
        } else {
            2
        }
    };
    let distance = |f: &CameraFormat| f.width().abs_diff(target_width) + f.height().abs_diff(target_height);
    let decode_cost = |f: &CameraFormat| u8::from(f.format() == FrameFormat::MJPEG);

    formats
        .iter()
        .filter(|f| DECODABLE_FORMATS.contains(&f.format()))
        .min_by_key(|f| {
            (
                u8::from(f.width() < target_width || f.height() < target_height),
                tier(f),
                distance(f),
                std::cmp::Reverse(f.frame_rate()),
                decode_cost(f),
            )
        })
        .copied()
}

fn classify_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if ["permission", "denied", "access is denied", "not authorized"].iter().any(|needle| lower.contains(needle)) {
        CAMERA_BLOCKED_MESSAGE.into()
    } else if ["busy", "in use", "ebusy"].iter().any(|needle| lower.contains(needle)) {
        CAMERA_IN_USE_MESSAGE.into()
    } else {
        CAMERA_FAILED_MESSAGE.into()
    }
}

// Validate the whole buffer even when the crop would only read its first few bytes.
// The full decoder also needs four bytes per pixel in a single allocation.
fn raw_pixels(format: FrameFormat, data: &[u8], width: u32, height: u32) -> Option<usize> {
    let pixels = (width as usize).checked_mul(height as usize)?;
    if pixels == 0 || pixels > isize::MAX as usize / 4 {
        return None;
    }
    let required = match format {
        FrameFormat::MJPEG => return None,
        FrameFormat::NV12 => {
            if !width.is_multiple_of(2) || !height.is_multiple_of(2) {
                return None;
            }
            pixels + pixels / 2
        }
        FrameFormat::YUYV => pixels * 2,
        FrameFormat::RAWRGB | FrameFormat::RAWBGR => pixels * 3,
        FrameFormat::GRAY => pixels,
    };
    (data.len() >= required).then_some(pixels)
}

/// Decodes a camera frame buffer straight into BGRA8.
pub fn decode_to_bgra(format: FrameFormat, data: &[u8], width: u32, height: u32) -> Option<BgraFrame> {
    if format == FrameFormat::MJPEG {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::BGRA);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(data), options);
        let bytes = decoder.decode().ok()?;
        let info = decoder.info()?;
        let (w, h) = (u32::from(info.width), u32::from(info.height));
        return (w > 0 && h > 0 && bytes.len() == w as usize * h as usize * 4).then_some(BgraFrame {
            width: w,
            height: h,
            bytes,
        });
    }

    let pixels = raw_pixels(format, data, width, height)?;
    let bytes = match format {
        FrameFormat::MJPEG => return None,
        FrameFormat::YUYV => {
            let mut out = Vec::with_capacity(pixels * 4);
            for &[y0, u, y1, v] in data[..pixels * 2].as_chunks::<4>().0 {
                out.extend_from_slice(&yuv_to_bgra(y0, u, v));
                out.extend_from_slice(&yuv_to_bgra(y1, u, v));
            }
            out
        }
        FrameFormat::NV12 => {
            let (w, h) = (width as usize, height as usize);
            let (luma, chroma) = data.split_at(pixels);
            let mut out = Vec::with_capacity(pixels * 4);
            for row in 0..h {
                for col in 0..w {
                    let uv = (row / 2) * w + (col / 2) * 2;
                    out.extend_from_slice(&yuv_to_bgra(luma[row * w + col], chroma[uv], chroma[uv + 1]));
                }
            }
            out
        }
        FrameFormat::RAWRGB => {
            let mut out = Vec::with_capacity(pixels * 4);
            for &[r, g, b] in data[..pixels * 3].as_chunks::<3>().0 {
                out.extend_from_slice(&[b, g, r, 255]);
            }
            out
        }
        FrameFormat::RAWBGR => {
            let mut out = Vec::with_capacity(pixels * 4);
            for &[b, g, r] in data[..pixels * 3].as_chunks::<3>().0 {
                out.extend_from_slice(&[b, g, r, 255]);
            }
            out
        }
        FrameFormat::GRAY => {
            let mut out = Vec::with_capacity(pixels * 4);
            for &luma in &data[..pixels] {
                out.extend_from_slice(&[luma, luma, luma, 255]);
            }
            out
        }
    };

    Some(BgraFrame { width, height, bytes })
}

#[inline]
fn yuv_to_bgra(y: u8, u: u8, v: u8) -> [u8; 4] {
    let c = i32::from(y) - 16;
    let d = i32::from(u) - 128;
    let e = i32::from(v) - 128;
    let r = ((298 * c + 409 * e + 128) >> 8).clamp(0, 255) as u8;
    let g = ((298 * c - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
    let b = ((298 * c + 516 * d + 128) >> 8).clamp(0, 255) as u8;
    [b, g, r, 255]
}

fn decode_for_display(
    format: FrameFormat,
    data: &[u8],
    width: u32,
    height: u32,
    mut latest_view: impl FnMut() -> OutputView,
) -> Option<DisplayFrame> {
    // A small bubble uses only a fraction of a raw frame. Keep the full decoder for larger
    // views and MJPEG, and read the view after that work so a resize takes effect immediately.
    if format != FrameFormat::MJPEG {
        let pixels = raw_pixels(format, data, width, height)?;
        let view = latest_view();
        if display_pixels(view)? <= pixels / 4 {
            let source = (width, height);
            let image = sample_raw(format, data, source, view);
            // Reframe at most once so continuous dragging cannot starve the display.
            let latest = latest_view();
            let image = if view == latest { image? } else { sample_raw(format, data, source, latest)? };
            return Some(DisplayFrame { source, image });
        }
    }
    let decoded = decode_to_bgra(format, data, width, height)?;
    frame_for_display(&decoded, latest_view())
}

// Only called with a complete buffer checked by raw_pixels.
fn sample_raw(format: FrameFormat, data: &[u8], source: (u32, u32), view: OutputView) -> Option<BgraFrame> {
    let (w, h) = (source.0 as usize, source.1 as usize);
    match format {
        FrameFormat::MJPEG => None,
        FrameFormat::NV12 => {
            let (luma, chroma) = data.split_at(w * h);
            sample_view(source, view, |y| {
                let row = &luma[y * w..(y + 1) * w];
                let uv = &chroma[(y / 2) * w..];
                Some(move |x: usize| yuv_to_bgra(row[x], uv[x & !1], uv[x | 1]))
            })
        }
        FrameFormat::YUYV => {
            // The decoder pairs consecutive pixels even across odd-width rows. If the last
            // pixel is unpaired, the old crop can still use every complete row.
            let pairs = data[..w * h * 2].as_chunks::<4>().0;
            sample_view(source, view, |y| {
                if (y + 1) * w > pairs.len() * 2 {
                    return None;
                }
                Some(move |x: usize| {
                    let i = y * w + x;
                    let pair = pairs[i / 2];
                    yuv_to_bgra(pair[(i % 2) * 2], pair[1], pair[3])
                })
            })
        }
        FrameFormat::RAWRGB | FrameFormat::RAWBGR => {
            let triples = data.as_chunks::<3>().0;
            sample_view(source, view, |y| {
                let row = &triples[y * w..(y + 1) * w];
                Some(move |x: usize| {
                    let [first, green, last] = row[x];
                    if format == FrameFormat::RAWRGB { [last, green, first, 255] } else { [first, green, last, 255] }
                })
            })
        }
        FrameFormat::GRAY => sample_view(source, view, |y| {
            let row = &data[y * w..(y + 1) * w];
            Some(move |x: usize| [row[x], row[x], row[x], 255])
        }),
    }
}

fn frame_for_display(source: &BgraFrame, view: OutputView) -> Option<DisplayFrame> {
    let size = (source.width, source.height);
    let stride = source.width as usize;
    let pixels = source.bytes.as_chunks::<4>().0;
    let image = sample_view(size, view, |y| {
        let row = pixels.get(y * stride..(y + 1) * stride)?;
        Some(move |x: usize| row[x])
    })?;
    Some(DisplayFrame { source: size, image })
}

pub fn cover_resample(source: &BgraFrame, view: OutputView) -> BgraFrame {
    frame_for_display(source, view).expect("a complete BGRA frame").image
}

fn display_pixels(view: OutputView) -> Option<usize> {
    let pixels = (view.width.max(1) as usize).checked_mul(view.height.max(1) as usize)?;
    (pixels <= isize::MAX as usize / 4).then_some(pixels)
}

/// Cuts out the part of the frame the framing shows (cover crop at the framing origin, then zoom
/// around it), resamples it to `view.width × view.height`, and mirrors the cut-out as a whole, so
/// a mirrored, off-centre framing still fills the bubble (known gap KG-10 of 0.9.0).
fn sample_view<Pixel: Fn(usize) -> [u8; 4]>(
    (src_w, src_h): (u32, u32),
    view: OutputView,
    source_row: impl Fn(usize) -> Option<Pixel>,
) -> Option<BgraFrame> {
    let pixels = display_pixels(view)?;
    let dst_w = view.width.max(1);
    let dst_h = view.height.max(1);

    let (left, top, width, height) =
        visible_source_rect((src_w, src_h), (f64::from(dst_w), f64::from(dst_h)), view.position, view.zoom);
    let (crop_x0, crop_y0) = (left as f32, top as f32);
    let (visible_src_w, visible_src_h) = (width as f32, height as f32);

    let mut x_map = Vec::with_capacity(dst_w as usize);
    for dx in 0..dst_w {
        let u = (dx as f32 + 0.5) / dst_w as f32;
        let u_mirrored = if view.mirror { 1.0 - u } else { u };
        let sx = (crop_x0 + u_mirrored * visible_src_w).clamp(0.0, (src_w - 1) as f32) as usize;
        x_map.push(sx);
    }

    let mut out = vec![0; pixels * 4];
    for (dy, row) in out.as_chunks_mut::<4>().0.chunks_exact_mut(dst_w as usize).enumerate() {
        let v = (dy as f32 + 0.5) / dst_h as f32;
        let sy = (crop_y0 + v * visible_src_h).clamp(0.0, (src_h - 1) as f32) as usize;
        let pixel = source_row(sy)?;
        for (dst, &sx) in row.iter_mut().zip(&x_map) {
            *dst = pixel(sx);
        }
    }

    Some(BgraFrame { width: dst_w, height: dst_h, bytes: out })
}

/// A small, premultiplied blur of the shaped live frame. The camera covers its centre, leaving
/// only the soft outer halo visible. Work is bounded to a quarter of the logical surface size.
fn blur_halo(
    source: &BgraFrame,
    shape: camframe_core::settings::Shape,
    size: u32,
    amount: u32,
    opacity: u32,
) -> BgraFrame {
    let (width, height) = camframe_core::settings::dimensions_for(shape, size);
    let scale = 0.25;
    let pad = 5u32;
    let (w, h) = ((width as f32 * scale).ceil() as u32, (height as f32 * scale).ceil() as u32);
    let view = OutputView { width: w, height: h, mirror: false, ..OutputView::default() };
    let small = cover_resample(source, view);
    let mut padded = image::RgbaImage::new(w + pad * 2, h + pad * 2);
    for y in 0..h {
        for x in 0..w {
            if camframe_core::geometry::is_inside_camera(shape, size, (f64::from(x) * 4.0, f64::from(y) * 4.0)) {
                let offset = ((y * w + x) * 4) as usize;
                let alpha = opacity as f32 / 100.0;
                padded.put_pixel(
                    x + pad,
                    y + pad,
                    image::Rgba([
                        (f32::from(small.bytes[offset]) * alpha) as u8,
                        (f32::from(small.bytes[offset + 1]) * alpha) as u8,
                        (f32::from(small.bytes[offset + 2]) * alpha) as u8,
                        (255.0 * alpha) as u8,
                    ]),
                );
            }
        }
    }
    let mut blurred = image::imageops::blur(&padded, amount as f32 * scale);
    // GPUI uploads straight BGRA and premultiplies when painting.
    for pixel in blurred.pixels_mut() {
        if pixel[3] > 0 {
            for c in 0..3 {
                pixel[c] = (u32::from(pixel[c]) * 255 / u32::from(pixel[3])).min(255) as u8;
            }
            // 0.9.0 applies saturate(1.18) after blur. Bytes remain BGRA until upload.
            let luma = 0.2126 * f32::from(pixel[2]) + 0.7152 * f32::from(pixel[1]) + 0.0722 * f32::from(pixel[0]);
            for channel in 0..3 {
                pixel[channel] = (luma + (f32::from(pixel[channel]) - luma) * 1.18).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    BgraFrame { width: blurred.width(), height: blurred.height(), bytes: blurred.into_raw() }
}

/// Deterministic animated BGRA test pattern (deep ocean-blue / cyan / warm amber; never magenta).
pub fn generate_demo_pattern(width: u32, height: u32, tick: u32) -> BgraFrame {
    let mut bytes = vec![0u8; width as usize * height as usize * 4];
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let pulse = ((tick % 60) as f32 / 60.0) * std::f32::consts::TAU;
    let ring_r = width.min(height) as f32 * (0.24 + 0.04 * pulse.sin());

    for y in 0..height {
        let fy = y as f32 / height.max(1) as f32;
        for x in 0..width {
            let fx = x as f32 / width.max(1) as f32;
            let dist = ((x as f32 - cx).hypot(y as f32 - cy) - ring_r).abs();

            let (r, g, b) = if dist < 4.0 {
                // Bright warm amber ring
                (251u8, 146u8, 60u8)
            } else {
                // Deep slate-to-teal gradient (always far from magenta #ff00ff)
                let r = (24.0 + fx * 36.0) as u8;
                let g = (72.0 + fy * 110.0) as u8;
                let b = (128.0 + (1.0 - fy) * 80.0) as u8;
                (r, g, b)
            };

            let off = (y as usize * width as usize + x as usize) * 4;
            bytes[off] = b;
            bytes[off + 1] = g;
            bytes[off + 2] = r;
            bytes[off + 3] = 255;
        }
    }

    BgraFrame { width, height, bytes }
}

#[cfg(test)]
mod raw_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_errors_retry_but_permission_refusal_waits_for_a_menu_choice() {
        for error in ["scan failed", CAMERA_BLOCKED_MESSAGE] {
            let slot = CameraSlot::default();
            let stop = AtomicBool::new(false);
            let handoff = FrameHandoff::default();
            let (wake, _) = async_channel::unbounded();
            let (opened, seen) = mpsc::channel();
            *lock_unpoisoned(&slot.inventory) = Some(Err(error.into()));
            std::thread::scope(|scope| {
                let worker = scope.spawn(|| {
                    supervise_camera(&stop, &slot, &wake, &handoff, |_, device, _| {
                        opened.send(device.id.clone()).unwrap();
                        Err(CAMERA_FAILED_MESSAGE.into())
                    })
                });
                let result = std::panic::catch_unwind(|| {
                    let until = Instant::now() + Duration::from_secs(2);
                    while lock_unpoisoned(&slot.status).is_none() {
                        assert!(Instant::now() < until);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    *lock_unpoisoned(&slot.inventory) =
                        Some(Ok(vec![nokhwa::utils::CameraInfo::new("Desk", "", "a", CameraIndex::Index(0))]));
                    if error == CAMERA_BLOCKED_MESSAGE {
                        assert!(seen.recv_timeout(RETRY_DELAY + Duration::from_millis(100)).is_err());
                        *lock_unpoisoned(&slot.request) =
                            CaptureRequest { choice: 1, device: "a".into(), ..Default::default() };
                    }
                    assert_eq!(seen.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
                });
                stop.store(true, Ordering::Relaxed);
                worker.join().unwrap();
                result.unwrap();
            });
        }
    }

    #[test]
    fn missing_scene_camera_uses_the_newest_default_and_scene_quality() {
        let slot = CameraSlot::default();
        let stop = AtomicBool::new(false);
        let (wake, _) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        let b = nokhwa::utils::CameraInfo::new("Other", "", "b", CameraIndex::Index(1));
        *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![b.clone()]));
        *lock_unpoisoned(&slot.request) =
            CaptureRequest { choice: 1, device: "b".into(), resolution: Resolution::R720, ..Default::default() };
        let (opened, seen) = mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                supervise_camera(&stop, &slot, &wake, &handoff, |_, device, resolution| {
                    let (events, rx) = mpsc::channel();
                    let (quality, _) = mpsc::channel();
                    // Queue both updates before the supervisor handles the first Opened event.
                    if device.id == "b" {
                        let new = nokhwa::utils::CameraInfo::new("Desk", "", "new", CameraIndex::Index(0));
                        *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![new, b.clone()]));
                        *lock_unpoisoned(&slot.request) = CaptureRequest {
                            choice: 1,
                            device: "missing".into(),
                            resolution: Resolution::R480,
                            ..Default::default()
                        };
                    }
                    events.send(DriverEvent::Opened).unwrap();
                    opened.send((device.id.clone(), resolution, events)).unwrap();
                    Ok(Driver { events: rx, quality })
                })
            });
            let first = seen.recv_timeout(Duration::from_secs(2));
            let next = seen.recv_timeout(Duration::from_secs(2));
            stop.store(true, Ordering::Relaxed);
            worker.join().unwrap();
            assert_eq!(first.unwrap().0, "b");
            let (id, quality, _) = next.expect("the Scene should open the new default");
            assert_eq!((id.as_str(), quality), ("new", Resolution::R480));
        });
    }

    #[test]
    fn menu_and_scene_reuse_the_returned_camera_and_retry_a_quick_switch_back() {
        let slot = CameraSlot::default();
        let stop = AtomicBool::new(false);
        let (wake, _) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        let saved = CaptureRequest { device: "absent".into(), label: "Missing".into(), ..Default::default() };
        *lock_unpoisoned(&slot.request) = saved.clone();
        let desk = nokhwa::utils::CameraInfo::new("Desk", "", "new", CameraIndex::Index(0));
        let other = nokhwa::utils::CameraInfo::new("Other", "", "b", CameraIndex::Index(1));
        *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![desk, other]));
        let (opened, seen) = mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                supervise_camera(&stop, &slot, &wake, &handoff, |_, device, _| {
                    let (events, rx) = mpsc::sync_channel(1);
                    let (quality, changes) = mpsc::channel();
                    opened.send((device.id.clone(), events, changes)).unwrap();
                    Ok(Driver { events: rx, quality })
                })
            });
            let result = std::panic::catch_unwind(|| {
                let timeout = Duration::from_secs(2);
                let (path, first, changes) = seen.recv_timeout(timeout).unwrap();
                assert_eq!(path, "new");
                first.send(DriverEvent::Opened).unwrap();
                let until = Instant::now() + timeout;
                while !matches!(*lock_unpoisoned(&slot.status), Some(CameraStatus::Live)) {
                    assert!(Instant::now() < until);
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert_eq!(*lock_unpoisoned(&slot.request), saved);
                let missing_scene =
                    CaptureRequest { device: "missing-scene".into(), resolution: Resolution::R480, ..saved };
                *lock_unpoisoned(&slot.request) = missing_scene.clone();
                assert_eq!(changes.recv_timeout(timeout).unwrap(), missing_scene);
                assert!(seen.try_recv().is_err());
                assert!(matches!(*lock_unpoisoned(&slot.status), Some(CameraStatus::Live)));
                // A menu click increments choice. Applying a snapshot Scene replaces settings directly.
                let menu = CaptureRequest {
                    choice: 1,
                    device: "new".into(),
                    label: "Desk".into(),
                    resolution: Resolution::R1080,
                };
                *lock_unpoisoned(&slot.request) = menu.clone();
                assert_eq!(changes.recv_timeout(timeout).unwrap(), menu);
                let scene = CaptureRequest { device: "old".into(), resolution: Resolution::R720, ..menu.clone() };
                *lock_unpoisoned(&slot.request) = scene.clone();
                assert_eq!(changes.recv_timeout(timeout).unwrap(), scene);
                assert!(seen.try_recv().is_err());
                store_frame(
                    &slot,
                    &wake,
                    frame_for_display(&generate_demo_pattern(2, 2, 0), OutputView::default()).unwrap(),
                    Some(generate_demo_pattern(2, 2, 0)),
                );
                *lock_unpoisoned(&slot.request) =
                    CaptureRequest { choice: 2, device: "b".into(), label: "Other".into(), ..scene };
                let (path, second, _) = seen.recv_timeout(timeout).unwrap();
                assert_eq!(path, "b");
                assert!(matches!(*lock_unpoisoned(&slot.status), Some(CameraStatus::Starting)));
                assert!(lock_unpoisoned(&slot.frame).is_none() && lock_unpoisoned(&slot.halo).is_none());
                second.send(DriverEvent::Opened).unwrap();
                *lock_unpoisoned(&slot.request) = CaptureRequest { choice: 3, ..menu };
                let (path, busy, _) = seen.recv_timeout(timeout).unwrap();
                assert_eq!(path, "new");
                busy.send(DriverEvent::Failed(CAMERA_IN_USE_MESSAGE.into())).unwrap();
                let (path, retry, _) = seen.recv_timeout(timeout).unwrap();
                assert_eq!(path, "new");
                *lock_unpoisoned(&slot.status) = None;
                retry.send(DriverEvent::Opened).unwrap();
                let until = Instant::now() + timeout;
                while !matches!(*lock_unpoisoned(&slot.status), Some(CameraStatus::Live)) {
                    assert!(Instant::now() < until);
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            stop.store(true, Ordering::Relaxed);
            worker.join().unwrap();
            result.unwrap();
        });
    }

    #[test]
    fn a_stalled_read_does_not_hold_up_reconnection_busy_retries_or_a_new_choice() {
        let slot = CameraSlot::default();
        let (wake, updates) = async_channel::unbounded();
        let stop = AtomicBool::new(false);
        let handoff = FrameHandoff::default();
        let a = nokhwa::utils::CameraInfo::new("Desk", "", "a", CameraIndex::Index(0));
        let b = nokhwa::utils::CameraInfo::new("Other", "", "b", CameraIndex::Index(1));
        let returned = nokhwa::utils::CameraInfo::new("Desk", "", "new", CameraIndex::Index(1));
        *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![a, b.clone()]));
        let (opened, seen) = mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                supervise_camera(&stop, &slot, &wake, &handoff, |_, device, _| {
                    let (events, rx) = mpsc::sync_channel(1);
                    let (quality, _) = mpsc::channel();
                    opened.send((device.id.clone(), events)).unwrap();
                    Ok(Driver { events: rx, quality })
                })
            });
            let result = std::panic::catch_unwind(|| {
                let status = || {
                    let until = Instant::now() + Duration::from_secs(3);
                    while updates.try_recv().is_err() {
                        assert!(Instant::now() < until);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    lock_unpoisoned(&slot.status).take().unwrap()
                };
                let (first, stalled) = seen.recv_timeout(Duration::from_secs(2)).unwrap();
                assert_eq!(first, "a");
                stalled.send(DriverEvent::Opened).unwrap();
                assert!(matches!(status(), CameraStatus::Live));
                *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![b.clone()]));
                assert!(matches!(status(),CameraStatus::Unavailable(m) if m==CAMERA_LOST_MESSAGE));
                assert!(stalled.send(DriverEvent::Read(Ok(gray_buffer(5)))).is_err());
                // Leave the other camera alone through a retry, then reconnect under a new path.
                assert!(matches!(status(),CameraStatus::Unavailable(m) if m==CAMERA_LOST_MESSAGE));
                assert!(seen.try_recv().is_err());
                *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![b.clone(), returned]));
                let (path, busy) = seen.recv_timeout(Duration::from_secs(2)).unwrap();
                assert_eq!(path, "new");
                busy.send(DriverEvent::Failed(CAMERA_IN_USE_MESSAGE.into())).unwrap();
                assert!(matches!(status(),CameraStatus::Unavailable(m) if m==CAMERA_IN_USE_MESSAGE));
                let (path, freed) = seen.recv_timeout(Duration::from_secs(2)).unwrap();
                assert_eq!(path, "new");
                freed.send(DriverEvent::Opened).unwrap();
                assert!(matches!(status(), CameraStatus::Live));
                *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![b]));
                assert!(matches!(status(),CameraStatus::Unavailable(m) if m==CAMERA_LOST_MESSAGE));
                lock_unpoisoned(&slot.request).device = "b".into();
                let (second, _) = seen.recv_timeout(Duration::from_millis(600)).unwrap();
                assert_eq!(second, "b");
            });
            stop.store(true, Ordering::Relaxed);
            worker.join().unwrap();
            result.unwrap();
        });
    }

    #[test]
    fn a_running_camera_whose_frames_stop_decoding_says_first_that_it_was_disconnected() {
        let slot = CameraSlot::default();
        let (wake, updates) = async_channel::unbounded();
        let stop = AtomicBool::new(false);
        let handoff = FrameHandoff::default();
        let bad = Buffer::new(nokhwa::utils::Resolution::new(2, 2), &[0; 4], FrameFormat::MJPEG);
        let desk = nokhwa::utils::CameraInfo::new("Desk", "", "a", CameraIndex::Index(0));
        *lock_unpoisoned(&slot.inventory) = Some(Ok(vec![desk]));
        let (opened, seen) = mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                supervise_camera(&stop, &slot, &wake, &handoff, |_, _, _| {
                    let (events, rx) = mpsc::sync_channel(1);
                    let (quality, _) = mpsc::channel();
                    opened.send(events).unwrap();
                    Ok(Driver { events: rx, quality })
                })
            });
            let result = std::panic::catch_unwind(|| {
                let status = || {
                    let until = Instant::now() + Duration::from_secs(3);
                    while updates.try_recv().is_err() {
                        assert!(Instant::now() < until);
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    lock_unpoisoned(&slot.status).take().unwrap()
                };
                let camera = seen.recv_timeout(Duration::from_secs(2)).unwrap();
                camera.send(DriverEvent::Opened).unwrap();
                assert!(matches!(status(), CameraStatus::Live));
                let session = lock_unpoisoned(&handoff.state).session;
                for _ in 0..MAX_CONSECUTIVE_FAILURES {
                    decode_and_show(session, bad.clone(), &handoff, &slot, &wake);
                }
                assert!(matches!(status(), CameraStatus::Unavailable(m) if m == CAMERA_LOST_MESSAGE));
            });
            stop.store(true, Ordering::Relaxed);
            worker.join().unwrap();
            result.unwrap();
        });
    }

    #[test]
    fn capture_uses_stable_identity_after_reordering() {
        let a = nokhwa::utils::CameraInfo::new("  Desk  ", "", "native-a", CameraIndex::Index(0));
        let b = nokhwa::utils::CameraInfo::new("Default", "", "native-b", CameraIndex::Index(1));
        let request =
            CaptureRequest { choice: 0, device: "native-a".into(), label: "Desk".into(), resolution: Resolution::R720 };
        let mut selection = request.selection();
        assert_eq!(selection.choose(&[identity(&b), identity(&a)]), DeviceChoice::Open(1));
        selection.attempted(&identity(&a), true);
        assert_eq!(selection.choose(&[identity(&b)]), DeviceChoice::Wait);
        assert_eq!(failure_message(CAMERA_FAILED_MESSAGE, selection.opened), CAMERA_LOST_MESSAGE);
        assert_eq!(failure_message(CAMERA_IN_USE_MESSAGE, selection.opened), CAMERA_IN_USE_MESSAGE);
    }

    #[test]
    fn blur_halo_has_transparent_corners_and_a_bounded_working_size() {
        let source = generate_demo_pattern(288, 288, 0);
        let halo = blur_halo(&source, camframe_core::settings::Shape::Circle, 288, 12, 72);
        assert!(halo.width <= 180 && halo.height <= 180);
        assert_eq!(halo.bytes[3], 0);
        assert!(halo.bytes.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0));
    }

    #[test]
    fn quality_selection_uses_the_requested_resolution() {
        let formats = [
            CameraFormat::new_from(1280, 720, FrameFormat::MJPEG, 60),
            CameraFormat::new_from(1920, 1080, FrameFormat::MJPEG, 60),
            CameraFormat::new_from(3840, 2160, FrameFormat::MJPEG, 30),
        ];
        assert_eq!(pick_best_format(&formats, Resolution::R1080), Some(formats[1]));
        assert_eq!(pick_best_format(&formats, Resolution::R2160), Some(formats[2]));
    }

    #[test]
    fn camera_names_have_a_number_when_the_driver_provides_none() {
        assert_eq!(camera_label("", 1), "Camera 2");
        assert_eq!(camera_label("  Elgato  ", 0), "Elgato");
    }

    #[test]
    fn camera_errors_use_the_same_words_as_camframe_090() {
        assert_eq!(classify_error("Access is denied by the system"), CAMERA_BLOCKED_MESSAGE);
        assert_eq!(classify_error("Permission not authorized"), CAMERA_BLOCKED_MESSAGE);
        assert_eq!(classify_error("device busy"), "This camera is already in use by another app.");
        assert_eq!(classify_error("stream ended"), "CamFrame could not start this camera.");
        assert_eq!(NO_CAMERA_MESSAGE, "CamFrame could not start this camera.");
    }

    #[test]
    fn the_blocked_camera_message_names_the_right_settings_app() {
        #[cfg(target_os = "macos")]
        assert_eq!(
            CAMERA_BLOCKED_MESSAGE,
            "Camera access is blocked. In System Settings, allow CamFrame to use the camera."
        );
        #[cfg(target_os = "windows")]
        assert_eq!(
            CAMERA_BLOCKED_MESSAGE,
            "Camera access is blocked. In Windows Settings, allow camera access for desktop apps."
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert_eq!(
            CAMERA_BLOCKED_MESSAGE,
            "Camera access is blocked. Allow CamFrame to use the camera in system privacy settings."
        );
    }

    #[test]
    fn the_camera_gives_up_after_too_many_bad_frames_in_a_row() {
        let mut failures = FailureCount::default();
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            assert!(!failures.add());
        }
        assert!(failures.add(), "the limit is reached on the last allowed failure");
        failures.reset();
        assert!(!failures.add(), "a good frame starts the count again");
    }

    #[test]
    fn decodes_raw_rgb_to_bgra() {
        let rgb = [10u8, 20, 30, 40, 50, 60];
        let frame = decode_to_bgra(FrameFormat::RAWRGB, &rgb, 2, 1).expect("valid rgb");
        assert_eq!(frame.bytes, vec![30, 20, 10, 255, 60, 50, 40, 255]);
    }

    #[test]
    fn decodes_nv12_and_rejects_odd_dimensions() {
        assert!(decode_to_bgra(FrameFormat::NV12, &[0; 12], 3, 2).is_none());
        let mut nv12 = vec![128u8; 4 + 2];
        nv12[4] = 128;
        nv12[5] = 128;
        let frame = decode_to_bgra(FrameFormat::NV12, &nv12, 2, 2).expect("valid nv12");
        assert_eq!(frame.bytes.len(), 16);
        assert_eq!(frame.bytes[3], 255);
    }

    #[test]
    fn cover_resample_mirrors_horizontally_and_preserves_dimensions() {
        // 2x1 source: left pixel = blue [255,0,0,255], right pixel = red [0,0,255,255]
        let src = BgraFrame { width: 2, height: 1, bytes: vec![255, 0, 0, 255, 0, 0, 255, 255] };
        let mirrored = cover_resample(&src, view(2, 1));
        assert_eq!(&mirrored.bytes[0..4], &[0, 0, 255, 255]);
        assert_eq!(&mirrored.bytes[4..8], &[255, 0, 0, 255]);

        let unmirrored = cover_resample(&src, OutputView { mirror: false, ..view(2, 1) });
        assert_eq!(&unmirrored.bytes[0..4], &[255, 0, 0, 255]);
        assert_eq!(&unmirrored.bytes[4..8], &[0, 0, 255, 255]);
    }

    fn view(width: u32, height: u32) -> OutputView {
        OutputView { width, height, mirror: true, position: CameraPosition { x: 50.0, y: 50.0 }, zoom: 100 }
    }

    /// Known gap KG-10: a mirrored, off-centre framing must still fill the bubble with the part of
    /// the picture the framing points at, flipped as a whole.
    #[test]
    fn mirrored_framing_keeps_the_chosen_part_and_covers_the_bubble() {
        // 4x1 source: A B C D, shown on a 2x1 surface.
        let a = [10, 0, 0, 255];
        let b = [20, 0, 0, 255];
        let c = [30, 0, 0, 255];
        let d = [40, 0, 0, 255];
        let src = BgraFrame { width: 4, height: 1, bytes: [a, b, c, d].concat() };
        let left = cover_resample(&src, OutputView { position: CameraPosition { x: 0.0, y: 50.0 }, ..view(2, 1) });
        assert_eq!(left.bytes, [b, a].concat());
        let right = cover_resample(&src, OutputView { position: CameraPosition { x: 100.0, y: 50.0 }, ..view(2, 1) });
        assert_eq!(right.bytes, [d, c].concat());
        let zoomed = cover_resample(
            &src,
            OutputView { position: CameraPosition { x: 100.0, y: 50.0 }, zoom: 200, ..view(1, 1) },
        );
        assert_eq!(zoomed.bytes, d.to_vec());
    }

    #[test]
    fn demo_pattern_has_expected_size_and_full_alpha() {
        let frame = generate_demo_pattern(64, 48, 0);
        assert_eq!(frame.bytes.len(), 64 * 48 * 4);
        assert!(frame.bytes.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
    }

    fn gray_buffer(value: u8) -> Buffer {
        Buffer::new(nokhwa::utils::Resolution::new(2, 2), &[value; 4], FrameFormat::GRAY)
    }

    #[test]
    fn the_frame_handoff_keeps_only_the_newest_frame() {
        let handoff = FrameHandoff::default();
        handoff.put(gray_buffer(10));
        handoff.put(gray_buffer(20));
        handoff.put(gray_buffer(30));
        let (_, newest) = handoff.take().expect("a frame is waiting");
        assert_eq!(newest.buffer(), &[30; 4]);
        handoff.close();
        assert!(handoff.take().is_none(), "a closed handoff with no frame ends the decoding");
    }

    #[test]
    fn decoding_skips_frames_that_a_newer_frame_replaced() {
        // When decoding falls behind, the picture must jump to the newest frame instead of
        // working through old ones (TOOLS-523: old frames make the picture lag behind the sound).
        let slot = CameraSlot::default();
        let (wake, woken) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        handoff.put(gray_buffer(10));
        handoff.put(gray_buffer(200));
        handoff.close();
        decode_newest_frames(&handoff, &slot, &wake);
        let shown = lock_unpoisoned(&slot.frame).clone().expect("a frame was shown");
        assert!(shown.image.bytes.as_chunks::<4>().0.iter().all(|px| *px == [200, 200, 200, 255]));
        assert_eq!(woken.len(), 1, "only the newest frame is decoded and shown");
    }

    #[test]
    fn bad_frames_in_a_row_make_the_camera_give_up_and_a_good_frame_resets_the_count() {
        let slot = CameraSlot::default();
        let (wake, _woken) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        let bad = Buffer::new(nokhwa::utils::Resolution::new(2, 2), &[0; 4], FrameFormat::MJPEG);
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            decode_and_show(0, bad.clone(), &handoff, &slot, &wake);
            assert!(!handoff.too_many_bad_frames());
        }
        decode_and_show(0, gray_buffer(50), &handoff, &slot, &wake);
        assert!(lock_unpoisoned(&slot.frame).is_some(), "a good frame below the limit is shown");
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            decode_and_show(0, bad.clone(), &handoff, &slot, &wake);
            assert!(!handoff.too_many_bad_frames(), "a good frame started the count again");
        }
        assert!(lock_unpoisoned(&slot.status).is_none());
        decode_and_show(0, bad, &handoff, &slot, &wake);
        assert!(handoff.too_many_bad_frames(), "the limit is reached on the last allowed bad frame");
        assert!(lock_unpoisoned(&slot.status).is_none(), "the capture loop chooses the message");
        // A good frame after the limit is skipped: the capture loop still stops and reopens the
        // camera, which shows it as live again.
        *lock_unpoisoned(&slot.frame) = None;
        decode_and_show(0, gray_buffer(50), &handoff, &slot, &wake);
        assert!(handoff.too_many_bad_frames(), "only the reading thread clears a reached limit");
        assert!(lock_unpoisoned(&slot.frame).is_none(), "no frame is shown once the limit is reached");
        let mut failures = FailureCount::default();
        assert_eq!(
            judge_read(Ok(()), handoff.too_many_bad_frames(), &mut failures),
            ReadOutcome::GiveUp(CAMERA_FAILED_MESSAGE.to_string())
        );
    }

    #[test]
    fn a_waiting_decoder_wakes_for_a_new_frame_and_for_close() {
        // If `close` did not wake a waiting decoder, quitting the app would hang.
        let handoff = FrameHandoff::default();
        // Waits until the decoder is blocked inside `take()` with no frame waiting, so each wake-up
        // below starts from a decoder that really waits.
        let wait_until_blocked = || {
            while {
                let state = lock_unpoisoned(&handoff.state);
                state.blocked != 1 || state.waiting.is_some()
            } {
                std::thread::yield_now();
            }
        };
        std::thread::scope(|scope| {
            let decoder = scope.spawn(|| (handoff.take(), handoff.take()));
            wait_until_blocked();
            handoff.put(gray_buffer(70));
            wait_until_blocked();
            handoff.close();
            let (first, second) = decoder.join().expect("the decoder finished");
            assert_eq!(first.expect("the new frame arrived").1.buffer(), &[70; 4]);
            assert!(second.is_none(), "close ends a decoder that is waiting");
        });
    }

    #[test]
    fn a_frame_from_the_previous_camera_is_dropped_on_a_switch() {
        let slot = CameraSlot::default();
        let (wake, _woken) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        handoff.put(gray_buffer(10));
        handoff.start_new_session();
        handoff.close();
        decode_newest_frames(&handoff, &slot, &wake);
        assert!(lock_unpoisoned(&slot.frame).is_none(), "the old camera's last frame is not shown");
    }

    #[test]
    fn a_reading_thread_that_panics_still_ends_the_decoder() {
        // Without this, a panic while reading would leave the decoder waiting and quitting would hang.
        let handoff = FrameHandoff::default();
        std::thread::scope(|scope| {
            let decoder = scope.spawn(|| handoff.take());
            let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _close = CloseOnDrop(&handoff);
                panic!("reading failed");
            }));
            assert!(read.is_err());
            assert!(decoder.join().expect("the decoder finished").is_none());
        });
    }

    #[test]
    fn the_reading_thread_gives_up_on_read_errors_or_on_too_many_bad_frames() {
        let mut failures = FailureCount::default();
        assert_eq!(judge_read(Ok(1), false, &mut failures), ReadOutcome::Show(1));
        assert_eq!(
            judge_read(Ok(1), true, &mut failures),
            ReadOutcome::GiveUp(CAMERA_FAILED_MESSAGE.to_string()),
            "frames arrive but too many in a row could not be decoded"
        );
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            assert_eq!(judge_read(Err::<u8, _>("busy".into()), false, &mut failures), ReadOutcome::Retry);
        }
        assert_eq!(judge_read(Ok(2), false, &mut failures), ReadOutcome::Show(2), "a good read");
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            assert_eq!(judge_read(Err::<u8, _>("busy".into()), false, &mut failures), ReadOutcome::Retry);
        }
        assert_eq!(
            judge_read(Err::<u8, _>("busy".into()), false, &mut failures),
            ReadOutcome::GiveUp("busy".into()),
            "read errors in a row give up with their own message, after a good read reset the count"
        );
    }

    #[test]
    fn a_frame_being_decoded_during_a_switch_is_not_shown() {
        // The decoder took the old camera's frame and is still decoding it when the camera is
        // switched; it must not show that frame over the new camera.
        let slot = CameraSlot::default();
        let (wake, _woken) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        handoff.put(gray_buffer(10));
        let (session, frame) = handoff.take().expect("a frame is waiting");
        handoff.start_new_session();
        decode_and_show(session, frame, &handoff, &slot, &wake);
        assert!(lock_unpoisoned(&slot.frame).is_none(), "the old camera's frame is not shown");
    }

    #[test]
    fn a_bad_frame_from_the_previous_camera_does_not_hide_the_new_camera() {
        // The last bad frame the old camera allowed is still being decoded when the reading thread
        // opens a new camera and shows it as live. The old camera's failure must not replace that.
        let slot = CameraSlot::default();
        let (wake, _woken) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        let bad = Buffer::new(nokhwa::utils::Resolution::new(2, 2), &[0; 4], FrameFormat::MJPEG);
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            handoff.put(bad.clone());
            let (session, frame) = handoff.take().expect("a frame is waiting");
            decode_and_show(session, frame, &handoff, &slot, &wake);
        }
        handoff.put(bad);
        let (session, last) = handoff.take().expect("a frame is waiting");
        handoff.start_new_session();
        publish_status(&slot, &wake, CameraStatus::Live);
        decode_and_show(session, last, &handoff, &slot, &wake);
        assert!(matches!(lock_unpoisoned(&slot.status).as_ref(), Some(CameraStatus::Live)));
        assert!(!handoff.too_many_bad_frames(), "the new camera starts with no bad frames");
    }

    #[test]
    fn a_quality_switch_after_too_many_bad_frames_shows_the_camera_again() {
        // The decoding thread reaches the bad-frame limit just before the driver switches the
        // quality. The switch clears the count, so frames of the new mode are shown.
        let slot = CameraSlot::default();
        let (wake, _woken) = async_channel::unbounded();
        let handoff = FrameHandoff::default();
        let bad = Buffer::new(nokhwa::utils::Resolution::new(2, 2), &[0; 4], FrameFormat::MJPEG);
        for _ in 0..MAX_CONSECUTIVE_FAILURES {
            handoff.put(bad.clone());
            let (session, frame) = handoff.take().expect("a frame is waiting");
            decode_and_show(session, frame, &handoff, &slot, &wake);
        }
        assert!(handoff.too_many_bad_frames());
        finish_switch(&handoff, &slot, &wake);
        handoff.put(gray_buffer(90));
        let (session, frame) = handoff.take().expect("a frame is waiting");
        decode_and_show(session, frame, &handoff, &slot, &wake);
        assert!(matches!(lock_unpoisoned(&slot.status).as_ref(), Some(CameraStatus::Live)));
        assert!(lock_unpoisoned(&slot.frame).is_some(), "the new mode's frame is shown");
    }

    #[test]
    fn the_reading_thread_gives_up_on_too_many_bad_frames_also_when_a_read_fails() {
        // Bad frames reached the limit and the next read fails: give up now, not after 30 more
        // read errors.
        let mut failures = FailureCount::default();
        assert_eq!(
            judge_read(Err::<u8, _>("busy".into()), true, &mut failures),
            ReadOutcome::GiveUp(CAMERA_FAILED_MESSAGE.to_string())
        );
    }

    /// Times the work CamFrame does for each camera frame (decode, framing, glow). It measures
    /// this machine only, so it is ignored in normal runs. Run it with
    /// `cargo test --release -p camframe-rust frame_work_timing -- --ignored --nocapture`.
    /// Set `CAMFRAME_JPEG_DIR` to a folder with `frame-720.jpg`, `frame-1080.jpg` and
    /// `frame-2160.jpg` to time MJPEG decoding too. See
    /// docs/experiments/2026-12-03-picture-lags-behind-the-sound.md.
    #[test]
    #[ignore = "timing probe for this machine; run by hand"]
    fn frame_work_timing() {
        fn time(work: &mut dyn FnMut()) -> (f64, f64) {
            for _ in 0..3 {
                work();
            }
            let mut runs: Vec<f64> = (0..30)
                .map(|_| {
                    let start = Instant::now();
                    work();
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            runs.sort_by(f64::total_cmp);
            (runs[15], runs[28])
        }
        let jpeg_dir = std::env::var("CAMFRAME_JPEG_DIR").ok();
        for (name, w, h) in [("720", 1280u32, 720u32), ("1080", 1920, 1080), ("2160", 3840, 2160)] {
            if let Some(dir) = &jpeg_dir {
                let data = std::fs::read(format!("{dir}/frame-{name}.jpg")).expect("JPEG test frame");
                let (p50, p95) = time(&mut || {
                    std::hint::black_box(decode_to_bgra(FrameFormat::MJPEG, &data, 0, 0));
                });
                println!("decode MJPEG {name}p: p50 {p50:.1} ms, p95 {p95:.1} ms");
            }
            let yuyv = vec![128u8; (w * h * 2) as usize];
            let (p50, p95) = time(&mut || {
                std::hint::black_box(decode_to_bgra(FrameFormat::YUYV, &yuyv, w, h));
            });
            println!("decode YUYV {name}p: p50 {p50:.1} ms, p95 {p95:.1} ms");
            let nv12 = vec![128u8; (w * h * 3 / 2) as usize];
            let (p50, p95) = time(&mut || {
                std::hint::black_box(decode_to_bgra(FrameFormat::NV12, &nv12, w, h));
            });
            println!("decode NV12 {name}p: p50 {p50:.1} ms, p95 {p95:.1} ms");
            let decoded = decode_to_bgra(FrameFormat::NV12, &nv12, w, h).expect("valid NV12");
            for (vw, vh) in [(576, 576), (1080, 1080), (1920, 1080), (3840, 2160)] {
                let view = OutputView { width: vw, height: vh, ..OutputView::default() };
                let (p50, p95) = time(&mut || {
                    std::hint::black_box(cover_resample(&decoded, view));
                });
                println!("framing {name}p -> {vw}x{vh}: p50 {p50:.1} ms, p95 {p95:.1} ms");
            }
        }
        let bubble = generate_demo_pattern(576, 576, 0);
        for size in [288, 576] {
            let (p50, p95) = time(&mut || {
                std::hint::black_box(blur_halo(&bubble, camframe_core::settings::Shape::Circle, size, 12, 72));
            });
            println!("glow, bubble size {size}: p50 {p50:.1} ms, p95 {p95:.1} ms");
        }
    }
}
