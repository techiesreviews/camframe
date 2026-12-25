import test from 'node:test'
import assert from 'node:assert/strict'
import { cameraConstraintsFor, cameraTrackConstraintsFor } from '../src/cameras.js'
import {
  STARTING_CAMERA_MESSAGE,
  cameraErrorMessage,
  createCameraSession,
} from '../src/camera-session.js'

function expectedCameraProfile(width, height) {
  const requestedSize = { width: { min: width }, height: { min: height } }
  return {
    width: { ideal: width },
    height: { ideal: height },
    frameRate: { min: 30 },
    advanced: [
      { ...requestedSize, frameRate: { min: 50 } },
      requestedSize,
      { frameRate: { min: 50 } },
    ],
  }
}

function frameRateLimitsIn(constraints) {
  return [constraints, ...(constraints.advanced ?? [])]
    .map((set) => set.frameRate)
    .filter((frameRate) => frameRate && ('ideal' in frameRate || 'max' in frameRate || 'exact' in frameRate))
}

const namedError = (name) => Object.assign(new Error(name), { name })

function deferred() {
  let resolve
  let reject
  const promise = new Promise((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

// Runs nothing by itself: `tick()` lets the one waiting timer go off, `delays` holds every wait asked for.
function fakeTimers() {
  const waiting = new Map()
  const timers = {
    delays: [],
    setTimeout(callback, ms) {
      const id = timers.delays.push(ms)
      waiting.set(id, callback)
      return id
    },
    clearTimeout: (id) => waiting.delete(id),
    waiting: () => waiting.size,
    async tick() {
      assert.equal(waiting.size, 1, 'exactly one retry waits')
      const [[id, callback]] = waiting
      waiting.delete(id)
      callback()
      await settle()
    },
  }
  return timers
}

// One macrotask lets every promise step finish.
const settle = () => new Promise((resolve) => setImmediate(resolve))

function fakeTrack(deviceId) {
  const endedListeners = []
  const track = {
    deviceId,
    readyState: 'live',
    addEventListener: (type, listener) => {
      if (type === 'ended') endedListeners.push(listener)
    },
    // The cable or capture card drops out. As in a browser, stop() never reports this event.
    dropOut() {
      track.readyState = 'ended'
      endedListeners.forEach((listener) => listener())
    },
    contentHint: '',
    applied: [],
    stopped: false,
    getSettings: () => ({ deviceId }),
    stop() {
      track.stopped = true
      track.readyState = 'ended'
    },
    async applyConstraints(constraints) {
      track.applied.push(constraints)
      if (track.rejectConstraints) throw namedError('OverconstrainedError')
    },
  }
  return track
}

function fakeStream(deviceId) {
  const track = fakeTrack(deviceId)
  return { track, getTracks: () => [track], getVideoTracks: () => [track] }
}

function fakeVideo() {
  const video = {
    srcObject: null,
    playing: false,
    play: async () => {
      video.playing = true
    },
    pause: () => {
      video.playing = false
    },
  }
  return video
}

// `respond(constraints)` returns a stream, throws, or returns a promise the test controls.
function harness({ respond, devices = [], platform = 'win32' } = {}) {
  const requests = []
  const events = { status: [], settled: 0, devices: [], missing: 0 }
  const mediaDevices = {
    devices,
    async getUserMedia(constraints) {
      requests.push(constraints)
      const deviceId = constraints.video.deviceId?.exact ?? 'default-cam'
      return respond ? respond(constraints, requests.length) : fakeStream(deviceId)
    },
    enumerateDevices: async () => mediaDevices.devices,
  }
  const video = fakeVideo()
  const effectVideo = fakeVideo()
  const timers = fakeTimers()
  const session = createCameraSession({
    mediaDevices,
    video,
    effectVideo,
    platform,
    timers,
    onStatus: (message) => events.status.push(message),
    onSettled: () => events.settled++,
    onDevices: (report) => events.devices.push(report),
    onSelectedCameraMissing: () => events.missing++,
  })
  return { session, requests, events, video, effectVideo, mediaDevices, timers }
}

const camera = (cameraId = '', resolution = '720p', effect = 'none') => ({ cameraId, resolution, effect })

test('Chromium never receives a frame-rate limit that discards early camera frames (ADR 0028)', () => {
  for (const resolution of ['480p', '720p', '1080p', '2160p']) {
    for (const allowSlowerFrameRate of [false, true]) {
      assert.deepEqual(frameRateLimitsIn(cameraTrackConstraintsFor({ resolution, allowSlowerFrameRate })), [])
    }
  }
  assert.equal(cameraTrackConstraintsFor({ allowSlowerFrameRate: true }).frameRate, undefined)
  assert.deepEqual(cameraTrackConstraintsFor({ allowSlowerFrameRate: true }).advanced, expectedCameraProfile(1280, 720).advanced)
  assert.deepEqual(cameraTrackConstraintsFor(), expectedCameraProfile(1280, 720))
  assert.deepEqual(cameraTrackConstraintsFor({ resolution: '1080p' }), expectedCameraProfile(1920, 1080))
  assert.deepEqual(cameraConstraintsFor('cam-link'), {
    audio: false,
    video: { deviceId: { exact: 'cam-link' }, ...expectedCameraProfile(1280, 720) },
  })
})

test('starting the camera requests the selected device and quality, then reports it settled', async () => {
  const { session, requests, events, video } = harness({
    devices: [{ kind: 'videoinput', deviceId: 'cam-link', label: 'Cam Link 4K' }],
  })
  await session.update(camera('cam-link', '1080p'))

  assert.deepEqual(requests, [cameraConstraintsFor('cam-link', { resolution: '1080p' })])
  assert.equal(video.srcObject.track.deviceId, 'cam-link')
  assert.equal(video.playing, true)
  assert.equal(video.srcObject.track.contentHint, 'motion')
  assert.deepEqual(events.status, [STARTING_CAMERA_MESSAGE, undefined])
  assert.equal(events.settled, 1)
  assert.deepEqual(events.devices.at(-1), {
    cameras: [{ deviceId: 'cam-link', label: 'Cam Link 4K' }],
    selectedDeviceId: 'cam-link',
  })
})

test('an overconstrained camera retries once without the frame-rate floor', async () => {
  const { session, requests, events } = harness({
    respond: (constraints, attempt) => {
      if (attempt === 1) throw namedError('OverconstrainedError')
      return fakeStream('default-cam')
    },
  })
  await session.update(camera())

  assert.deepEqual(requests, [
    cameraConstraintsFor('', { resolution: '720p' }),
    cameraConstraintsFor('', { allowSlowerFrameRate: true, resolution: '720p' }),
  ])
  assert.equal(events.settled, 1)
})

test('a missing selected camera falls back to the default camera instead of an error', async () => {
  const { session, events } = harness({
    respond: () => {
      throw namedError('NotFoundError')
    },
  })
  await session.update(camera('unplugged'))

  assert.equal(events.missing, 1)
  assert.equal(events.settled, 0)
  assert.deepEqual(events.status, [STARTING_CAMERA_MESSAGE])
})

test('camera errors become platform recovery copy and still settle', async () => {
  const { session, events } = harness({
    platform: 'darwin',
    respond: () => {
      throw namedError('NotAllowedError')
    },
  })
  await session.update(camera())

  assert.match(events.status.at(-1), /System Settings/)
  assert.equal(events.settled, 1)
  assert.match(cameraErrorMessage(namedError('NotAllowedError'), 'win32'), /Windows Settings.*desktop apps/)
  assert.doesNotMatch(cameraErrorMessage(namedError('NotAllowedError'), 'darwin'), /Windows/)
  assert.equal(cameraErrorMessage(namedError('NotReadableError')), 'This camera is already in use by another app.')
  assert.equal(cameraErrorMessage(namedError('AbortError')), 'CamFrame could not start this camera.')
})

test('a stale camera result is stopped and never shown', async () => {
  const first = deferred()
  const { session, video, events } = harness({
    respond: (constraints, attempt) => (attempt === 1 ? first.promise : fakeStream('second')),
  })
  const slowStart = session.update(camera('first'))
  await session.update(camera('second'))
  const lateStream = fakeStream('first')
  first.resolve(lateStream)
  await slowStart

  assert.equal(video.srcObject.track.deviceId, 'second')
  assert.equal(lateStream.track.stopped, true)
  assert.equal(events.settled, 1)
})

test('selecting the device the default camera already uses keeps the running stream', async () => {
  const { session, requests, video } = harness()
  await session.update(camera(''))
  const stream = video.srcObject
  await session.update(camera('default-cam'))

  assert.equal(requests.length, 1)
  assert.equal(video.srcObject, stream)
  assert.equal(stream.track.stopped, false)

  // Returning to "Default camera" asks the OS again, because the default may be another device.
  await session.update(camera(''))
  assert.equal(requests.length, 2)
})

test('switching to a different camera stops the previous stream first', async () => {
  const { session, video } = harness()
  await session.update(camera('one'))
  const previous = video.srcObject
  await session.update(camera('two'))

  assert.equal(previous.track.stopped, true)
  assert.equal(video.srcObject.track.deviceId, 'two')
})

test('rapid Camera quality changes switch the running track once, to the final quality', async () => {
  const { session, requests, video } = harness()
  await session.update(camera('cam', '720p'))
  const { track } = video.srcObject
  session.update(camera('cam', '1080p'))
  await session.update(camera('cam', '2160p'))

  assert.equal(requests.length, 1)
  assert.deepEqual(track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
})

test('Camera quality changes that end on the running quality never switch the camera mode', async () => {
  const { session, requests, video } = harness()
  await session.update(camera('cam', '720p'))
  const { track } = video.srcObject
  session.update(camera('cam', '2160p'))
  await session.update(camera('cam', '720p'))

  assert.equal(requests.length, 1)
  assert.deepEqual(track.applied, [])
})

test('Camera quality changes made during a switch collapse into one switch to the latest choice', async () => {
  const { session, video } = harness()
  await session.update(camera('cam', '720p'))
  const { track } = video.srcObject
  const holding = deferred()
  const switching = deferred()
  const applyConstraints = track.applyConstraints
  track.applyConstraints = async (constraints) => {
    switching.resolve()
    await holding.promise
    return applyConstraints(constraints)
  }
  session.update(camera('cam', '2160p'))
  await switching.promise
  session.update(camera('cam', '1080p'))
  const last = session.update(camera('cam', '720p'))
  holding.resolve()
  await last

  assert.deepEqual(track.applied, [
    cameraTrackConstraintsFor({ resolution: '2160p' }),
    cameraTrackConstraintsFor({ resolution: '720p' }),
  ])
})

test('choosing the running device by id with a new Camera quality keeps the stream and applies the quality', async () => {
  const { session, requests, video } = harness()
  await session.update(camera('', '720p'))
  const stream = video.srcObject
  await session.update(camera('default-cam', '2160p'))

  assert.equal(requests.length, 1)
  assert.equal(video.srcObject, stream)
  assert.deepEqual(stream.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
})

test('an old camera switch that ends after the next camera is live never changes what that camera runs at', async () => {
  const { session, video } = harness({
    respond: (constraints, attempt) => fakeStream(attempt === 1 ? 'old' : 'new'),
  })
  await session.update(camera('old', '720p'))
  const answer = deferred()
  const switching = deferred()
  video.srcObject.track.applyConstraints = () => {
    switching.resolve()
    return answer.promise
  }
  session.update(camera('old', '1080p'))
  await switching.promise
  await session.update(camera('new', '720p'))
  answer.resolve()
  await new Promise((resolve) => setImmediate(resolve))
  await session.update(camera('new', '1080p'))

  assert.deepEqual(video.srcObject.track.applied, [cameraTrackConstraintsFor({ resolution: '1080p' })])
})

test('a Camera quality change while the camera starts is applied before the camera is shown', async () => {
  const opening = deferred()
  const { session, requests, video } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p'))
  const qualityChange = session.update(camera('cam', '2160p'))
  const stream = fakeStream('cam')
  const shownWhenApplied = []
  const applyConstraints = stream.track.applyConstraints
  stream.track.applyConstraints = (constraints) => {
    shownWhenApplied.push(video.srcObject)
    return applyConstraints(constraints)
  }
  opening.resolve(stream)
  await Promise.all([starting, qualityChange])

  assert.equal(requests.length, 1)
  assert.equal(video.srcObject, stream)
  assert.deepEqual(stream.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
  assert.deepEqual(shownWhenApplied, [null])
})

test('a camera replaced while its late Camera quality is applied is stopped and never shown', async () => {
  const opening = deferred()
  const applying = deferred()
  const { session, video } = harness({
    respond: (constraints, attempt) => (attempt === 1 ? opening.promise : fakeStream('second')),
  })
  const starting = session.update(camera('first', '720p'))
  session.update(camera('first', '2160p'))
  const late = fakeStream('first')
  late.track.applyConstraints = () => applying.promise
  opening.resolve(late)
  await new Promise((resolve) => setImmediate(resolve))
  await session.update(camera('second', '2160p'))
  // Stopped at once, even if its driver never answers the switch.
  assert.equal(late.track.stopped, true)
  applying.resolve()
  await starting

  assert.equal(late.track.stopped, true)
  assert.equal(video.srcObject.track.deviceId, 'second')
})

test('a stalled Camera quality change on the old camera never holds back the next camera', async () => {
  const opening = deferred()
  const { session, video } = harness({
    respond: (constraints, attempt) => (attempt === 1 ? fakeStream('old') : opening.promise),
  })
  await session.update(camera('old', '720p'))
  // The old camera's driver never answers this switch.
  const stalled = deferred()
  video.srcObject.track.applyConstraints = () => {
    stalled.resolve()
    return new Promise(() => {})
  }
  session.update(camera('old', '1080p'))
  await stalled.promise
  const starting = session.update(camera('new', '1080p'))
  session.update(camera('new', '2160p'))
  const stream = fakeStream('new')
  opening.resolve(stream)
  // Settles without waiting on the stalled driver: one macrotask lets every promise step finish.
  // Do not lengthen this into a timeout, which would hide a real hang.
  const settled = (work) =>
    Promise.race([work.then(() => 'done'), new Promise((resolve) => setImmediate(() => resolve('stuck')))])

  assert.equal(await settled(starting), 'done')
  assert.equal(video.srcObject, stream)
  assert.deepEqual(stream.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])

  // Later Camera quality changes reach the new camera too.
  assert.equal(await settled(session.update(camera('new', '1080p'))), 'done')
  assert.deepEqual(stream.track.applied.at(-1), cameraTrackConstraintsFor({ resolution: '1080p' }))
})

test('Camera quality changes queued behind a stalled old camera never reach the next camera', async () => {
  const { session, video } = harness({
    respond: (constraints, attempt) => fakeStream(attempt === 1 ? 'old' : 'new'),
  })
  await session.update(camera('old', '720p'))
  const answer = deferred()
  const stalled = deferred()
  video.srcObject.track.applyConstraints = () => {
    stalled.resolve()
    return answer.promise
  }
  session.update(camera('old', '1080p'))
  await stalled.promise
  session.update(camera('old', '2160p'))
  await session.update(camera('new', '2160p'))
  const { track } = video.srcObject
  const holding = deferred()
  const applyConstraints = track.applyConstraints
  track.applyConstraints = async (constraints) => {
    await holding.promise
    return applyConstraints(constraints)
  }
  const change = session.update(camera('new', '720p'))
  // The old camera's driver answers late, while the new camera is mid-switch.
  answer.resolve()
  await new Promise((resolve) => setImmediate(resolve))
  holding.resolve()
  await change
  await new Promise((resolve) => setImmediate(resolve))

  assert.deepEqual(track.applied, [cameraTrackConstraintsFor({ resolution: '720p' })])
})

test('a Camera quality the camera rejects while starting is tried once and the camera still shows', async () => {
  const opening = deferred()
  const { session, video, events } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p'))
  session.update(camera('cam', '2160p'))
  const stream = fakeStream('cam')
  stream.track.rejectConstraints = true
  opening.resolve(stream)
  await starting

  assert.equal(video.srcObject, stream)
  assert.equal(events.settled, 1)
  assert.deepEqual(stream.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])

  // The camera never left 720p, so going back to it switches nothing.
  await session.update(camera('cam', '720p'))
  assert.equal(stream.track.applied.length, 1)
})

test('each Camera quality a starting camera rejects is tried only once', async () => {
  const opening = deferred()
  const { session, video } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p'))
  session.update(camera('cam', '2160p'))
  const stream = fakeStream('cam')
  const choices = ['1080p', '2160p']
  stream.track.applyConstraints = async (constraints) => {
    stream.track.applied.push(constraints)
    // The user keeps changing the quality while the camera refuses each one.
    const next = choices.shift()
    if (next) session.update(camera('cam', next))
    throw namedError('OverconstrainedError')
  }
  opening.resolve(stream)
  await starting

  assert.equal(video.srcObject, stream)
  assert.deepEqual(stream.track.applied, [
    cameraTrackConstraintsFor({ resolution: '2160p' }),
    cameraTrackConstraintsFor({ resolution: '1080p' }),
  ])
})

test('a camera replaced while its late Camera quality fails with another error is never shown', async () => {
  const opening = deferred()
  const applying = deferred()
  const { session, video } = harness({
    respond: (constraints, attempt) => (attempt === 1 ? opening.promise : fakeStream('second')),
  })
  const starting = session.update(camera('first', '720p'))
  session.update(camera('first', '2160p'))
  const late = fakeStream('first')
  late.track.applyConstraints = () => applying.promise
  opening.resolve(late)
  await new Promise((resolve) => setImmediate(resolve))
  await session.update(camera('second', '2160p'))
  // Chromium rejects a switch on an ended track with InvalidStateError.
  applying.reject(namedError('InvalidStateError'))
  await starting

  assert.equal(late.track.stopped, true)
  assert.equal(video.srcObject.track.deviceId, 'second')
})

test('a late Camera quality that fails for another reason is tried again once the camera shows', async () => {
  const opening = deferred()
  const { session, video } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p'))
  session.update(camera('cam', '2160p'))
  const stream = fakeStream('cam')
  let attempts = 0
  const applyConstraints = stream.track.applyConstraints
  stream.track.applyConstraints = (constraints) => {
    attempts++
    if (attempts === 1) return Promise.reject(namedError('AbortError'))
    return applyConstraints(constraints)
  }
  opening.resolve(stream)
  await starting
  await new Promise((resolve) => setImmediate(resolve))

  assert.equal(video.srcObject, stream)
  assert.equal(attempts, 2)
  assert.deepEqual(stream.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
})

test('Camera quality changes during start that end on the opening quality never switch the camera', async () => {
  const opening = deferred()
  const { session } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p'))
  session.update(camera('cam', '1080p'))
  session.update(camera('cam', '720p'))
  const stream = fakeStream('cam')
  opening.resolve(stream)
  await starting

  assert.deepEqual(stream.track.applied, [])
})

test('a Camera quality a camera refused is tried again after the camera restarts', async () => {
  const { session, video } = harness()
  await session.update(camera('cam', '720p'))
  video.srcObject.track.rejectConstraints = true
  await session.update(camera('cam', '2160p'))
  await session.update(camera('cam', '720p'))
  await session.update(camera('other', '720p'))
  await session.update(camera('cam', '720p'))
  await session.update(camera('cam', '2160p'))

  assert.deepEqual(video.srcObject.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
})

test('stopping while a starting camera gets its late Camera quality never shows it', async () => {
  const opening = deferred()
  const applying = deferred()
  const { session, video } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p'))
  session.update(camera('cam', '2160p'))
  const stream = fakeStream('cam')
  stream.track.applyConstraints = () => applying.promise
  opening.resolve(stream)
  await new Promise((resolve) => setImmediate(resolve))
  session.stop()
  applying.resolve()
  await starting

  assert.equal(stream.track.stopped, true)
  assert.equal(video.srcObject, null)
})

test('the blur halo never shows a starting camera while its late Camera quality is applied', async () => {
  const opening = deferred()
  const applying = deferred()
  const { session, video, effectVideo } = harness({ respond: () => opening.promise })
  const starting = session.update(camera('cam', '720p', 'none'))
  session.update(camera('cam', '2160p', 'none'))
  const stream = fakeStream('cam')
  const applyConstraints = stream.track.applyConstraints
  stream.track.applyConstraints = async (constraints) => {
    await applying.promise
    return applyConstraints(constraints)
  }
  opening.resolve(stream)
  await new Promise((resolve) => setImmediate(resolve))
  await session.update(camera('cam', '2160p', 'blur'))

  assert.equal(effectVideo.srcObject, null)
  assert.equal(video.srcObject, null)

  applying.resolve()
  await starting
  assert.equal(video.srcObject, stream)
  assert.equal(effectVideo.srcObject, stream)
  assert.deepEqual(stream.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
})

test('an unsupported Camera quality leaves the camera running', async () => {
  const { session, video, events } = harness()
  await session.update(camera('cam', '720p'))
  video.srcObject.track.rejectConstraints = true
  await session.update(camera('cam', '2160p'))

  assert.equal(video.srcObject.track.stopped, false)
  assert.equal(events.status.at(-1), undefined)

  // The camera never left 720p, so going back to it switches nothing.
  await session.update(camera('cam', '720p'))
  assert.deepEqual(video.srcObject.track.applied, [cameraTrackConstraintsFor({ resolution: '2160p' })])
})

test('unrelated preference changes never touch the camera', async () => {
  const { session, requests, video } = harness()
  await session.update(camera('cam', '720p', 'none'))
  await session.update(camera('cam', '720p', 'none'))

  assert.equal(requests.length, 1)
  assert.deepEqual(video.srcObject.track.applied, [])
})

test('the blur Frame effect shares the stream with a second video', async () => {
  const { session, video, effectVideo } = harness()
  await session.update(camera('cam', '720p', 'blur'))
  assert.equal(effectVideo.srcObject, video.srcObject)
  assert.equal(effectVideo.playing, true)

  await session.update(camera('cam', '720p', 'glow'))
  assert.equal(effectVideo.srcObject, null)
  assert.equal(effectVideo.playing, false)

  await session.update(camera('cam', '720p', 'blur'))
  assert.equal(effectVideo.srcObject, video.srcObject)
})

test('device scans label unnamed cameras and report failures', async () => {
  const { session, events, mediaDevices } = harness({
    devices: [
      { kind: 'audioinput', deviceId: 'mic', label: 'Microphone' },
      { kind: 'videoinput', deviceId: 'cam-link', label: 'Cam Link 4K' },
      { kind: 'videoinput', deviceId: 'camera-2', label: '' },
    ],
  })
  await session.update(camera('missing-from-list'))
  assert.deepEqual(events.devices.at(-1), {
    cameras: [
      { deviceId: 'cam-link', label: 'Cam Link 4K' },
      { deviceId: 'camera-2', label: 'Camera 2' },
    ],
    selectedDeviceId: undefined,
  })

  mediaDevices.enumerateDevices = async () => {
    throw new Error('denied')
  }
  await session.refreshDevices()
  assert.deepEqual(events.devices.at(-1), { error: 'Camera scan failed' })
})

test('only the newest device scan is reported', async () => {
  const slow = deferred()
  const { session, events, mediaDevices } = harness()
  mediaDevices.enumerateDevices = () => slow.promise
  const first = session.refreshDevices()
  mediaDevices.enumerateDevices = async () => [{ kind: 'videoinput', deviceId: 'new', label: 'New' }]
  await session.refreshDevices()
  slow.resolve([{ kind: 'videoinput', deviceId: 'old', label: 'Old' }])
  await first

  assert.equal(events.devices.length, 1)
  assert.equal(events.devices[0].cameras[0].deviceId, 'new')
})

const requestedCamera = (constraints) => constraints.video.deviceId?.exact
const FAILED_MESSAGE = 'CamFrame could not start this camera.'
const LOST_MESSAGE = 'Your camera was disconnected. CamFrame will show it again when it is back.'
// What Chromium answers when the exact camera asked for is not connected.
const notConnected = () => Object.assign(namedError('OverconstrainedError'), { constraint: 'deviceId' })
const IN_USE_MESSAGE = 'This camera is already in use by another app.'

test('a camera that drops out leaves no frozen picture, shows a message and comes back by itself', async () => {
  let plugged = true
  const { session, requests, events, video, effectVideo, timers } = harness({
    respond: (constraints) => {
      if (!plugged) throw notConnected()
      return fakeStream('cam-link')
    },
  })
  await session.update(camera('cam-link', '1080p', 'blur'))
  const { track } = video.srcObject
  plugged = false
  track.dropOut()

  assert.equal(video.srcObject, null)
  assert.equal(effectVideo.srcObject, null)
  assert.equal(events.status.at(-1), LOST_MESSAGE)

  // Still gone: it keeps waiting once a second, and says nothing new to a screen reader.
  // Each try asks for the camera once.
  const said = events.status.length
  const asked = requests.length
  await timers.tick()
  assert.equal(requests.length, asked + 1)
  await timers.tick()
  assert.equal(requests.length, asked + 2)
  assert.equal(events.status.length, said)
  assert.equal(events.missing, 0)

  plugged = true
  await timers.tick()
  assert.equal(video.srcObject.track.deviceId, 'cam-link')
  assert.equal(video.playing, true)
  assert.equal(effectVideo.srcObject, video.srcObject)
  assert.equal(events.status.at(-1), undefined)
  assert.equal(timers.waiting(), 0)
  assert.deepEqual([...new Set(timers.delays)], [1000])
  assert.deepEqual([...new Set(requests.map(requestedCamera))], ['cam-link'])
  assert.deepEqual(requests.at(-1), cameraConstraintsFor('cam-link', { resolution: '1080p' }))
})

test('a default camera that drops out is waited for by its own id, never replaced by another camera', async () => {
  let plugged = true
  const { session, requests, events, video, timers } = harness({
    respond: (constraints) => {
      const wanted = requestedCamera(constraints)
      if (plugged) return fakeStream('capture-card')
      if (wanted === 'capture-card') throw namedError('NotFoundError')
      return fakeStream('laptop-webcam')
    },
  })
  await session.update(camera(''))
  plugged = false
  video.srcObject.track.dropOut()
  await timers.tick()

  assert.equal(requestedCamera(requests.at(-1)), 'capture-card')
  assert.equal(video.srcObject, null)

  // Naming the camera that is waited for (a Scene can) keeps waiting for it too.
  await session.update(camera('capture-card'))
  assert.equal(events.missing, 0)
  assert.equal(video.srcObject, null)
  assert.deepEqual(events.status.slice(2), [LOST_MESSAGE])

  plugged = true
  await timers.tick()
  assert.equal(video.srcObject.track.deviceId, 'capture-card')

  // Back on "Default camera", a second drop-out is handled like the first.
  video.srcObject.track.dropOut()
  assert.equal(events.status.at(-1), LOST_MESSAGE)
  await timers.tick()
  assert.equal(requestedCamera(requests.at(-1)), 'capture-card')
  assert.equal(events.status.at(-1), undefined)
})

test('a lost camera keeps its message until another one is true', async () => {
  let failure
  const { session, events, video, timers } = harness({
    respond: (constraints) => {
      if (failure && requestedCamera(constraints) === 'cam') throw namedError(failure)
      return fakeStream(requestedCamera(constraints))
    },
  })
  const messageAfter = async (name) => {
    failure = name
    await timers.tick()
    return events.status.at(-1)
  }
  await session.update(camera('cam'))
  video.srcObject.track.dropOut()
  assert.equal(await messageAfter('NotFoundError'), LOST_MESSAGE)
  assert.equal(await messageAfter('AbortError'), LOST_MESSAGE)
  assert.equal(await messageAfter('NotReadableError'), IN_USE_MESSAGE)
  assert.equal(await messageAfter('NotFoundError'), LOST_MESSAGE)
  assert.match(await messageAfter('NotAllowedError'), /Camera access is blocked/)

  // Another camera is chosen: the old loss says nothing about it, nor about a later start.
  await session.update(camera('other'))
  assert.equal(events.status.at(-1), undefined)
  failure = 'AbortError'
  await session.update(camera('cam'))
  assert.equal(events.status.at(-1), FAILED_MESSAGE)
})

test('a camera that is back but does not play yet still counts as lost', async () => {
  const { session, events, video, timers } = harness()
  await session.update(camera('cam'))
  const { play } = video
  video.srcObject.track.dropOut()
  video.play = async () => {
    throw namedError('AbortError')
  }
  await timers.tick()
  assert.equal(events.status.at(-1), LOST_MESSAGE)
  video.play = play
  await timers.tick()
  assert.equal(events.status.at(-1), undefined)
})

test('a lost camera that needs the slower frame rate still comes back', async () => {
  const { session, requests, video, timers } = harness({
    respond: (constraints) => {
      if (constraints.video.frameRate) throw Object.assign(namedError('OverconstrainedError'), { constraint: 'frameRate' })
      return fakeStream('cam')
    },
  })
  await session.update(camera('cam'))
  video.srcObject.track.dropOut()
  await timers.tick()

  assert.equal(video.srcObject.track.deviceId, 'cam')
  assert.equal(requests.length, 4)
})

test('a camera that drops out while it starts is waited for and never shown', async () => {
  const applying = deferred()
  const opening = deferred()
  const { session, video, events, timers } = harness({
    respond: (constraints, attempt) => (attempt === 1 ? opening.promise : fakeStream('cam')),
  })
  const starting = session.update(camera('cam', '720p'))
  session.update(camera('cam', '2160p'))
  const stream = fakeStream('cam')
  stream.track.applyConstraints = () => applying.promise
  opening.resolve(stream)
  await settle()
  stream.track.dropOut()
  applying.resolve()
  await starting

  assert.equal(video.srcObject, null)
  assert.equal(events.status.at(-1), FAILED_MESSAGE)
  await timers.tick()
  assert.notEqual(video.srcObject, stream)
  assert.equal(video.srcObject.track.deviceId, 'cam')
  assert.equal(events.status.at(-1), undefined)
})

test('a default camera whose video fails to play is tried again itself, not the new default', async () => {
  let systemDefault = 'capture-card'
  const { session, requests, events, video, timers } = harness({
    respond: (constraints) => fakeStream(requestedCamera(constraints) ?? systemDefault),
  })
  const { play } = video
  video.play = async () => {
    throw namedError('AbortError')
  }
  await session.update(camera(''))
  assert.equal(events.status.at(-1), FAILED_MESSAGE)
  systemDefault = 'laptop-webcam'
  video.play = play
  await timers.tick()

  assert.equal(requestedCamera(requests.at(-1)), 'capture-card')
  assert.equal(video.srcObject.track.deviceId, 'capture-card')
  assert.equal(events.status.at(-1), undefined)
})

test('a camera that arrives without a live picture is never shown and is tried again', async () => {
  const ended = fakeStream('cam')
  ended.track.readyState = 'ended'
  const empty = { getTracks: () => [], getVideoTracks: () => [] }
  for (const dead of [ended, empty]) {
    const { session, video, events, timers } = harness({
      respond: (constraints, attempt) => (attempt === 1 ? dead : fakeStream('cam')),
    })
    await session.update(camera('cam'))
    assert.equal(video.srcObject, null)
    assert.deepEqual(events.status, [STARTING_CAMERA_MESSAGE, FAILED_MESSAGE])

    await timers.tick()
    assert.equal(video.srcObject.track.deviceId, 'cam')
    assert.equal(events.status.at(-1), undefined)
    assert.equal(timers.waiting(), 0)
  }
})

test('naming the running default camera and turning blur on in one step attaches the halo', async () => {
  const { session, requests, video, effectVideo } = harness()
  await session.update(camera('', '720p', 'none'))
  await session.update(camera('default-cam', '720p', 'blur'))

  assert.equal(requests.length, 1)
  assert.equal(effectVideo.srcObject, video.srcObject)
  assert.equal(effectVideo.playing, true)
})

test('a camera that is busy at the start is tried again until the other app lets go', async () => {
  let busy = true
  const { session, requests, events, video, timers } = harness({
    respond: () => {
      if (busy) throw namedError('NotReadableError')
      return fakeStream('cam')
    },
  })
  await session.update(camera('cam'))
  assert.equal(events.status.at(-1), IN_USE_MESSAGE)
  await timers.tick()
  assert.deepEqual(events.status, [STARTING_CAMERA_MESSAGE, IN_USE_MESSAGE])

  busy = false
  await timers.tick()
  assert.equal(video.srcObject.track.deviceId, 'cam')
  assert.equal(events.status.at(-1), undefined)
  assert.equal(requests.length, 3)
  assert.equal(timers.waiting(), 0)
})

test('a busy default camera is tried again as the default, with the quality chosen meanwhile', async () => {
  let busy = true
  const { session, requests, events, video, timers } = harness({
    respond: () => {
      if (busy) throw namedError('NotReadableError')
      return fakeStream('default-cam')
    },
  })
  await session.update(camera('', '720p'))
  await session.update(camera('', '1080p'))
  busy = false
  await timers.tick()

  assert.deepEqual(requests, [
    cameraConstraintsFor('', { resolution: '720p' }),
    cameraConstraintsFor('', { resolution: '1080p' }),
  ])
  assert.equal(video.srcObject.track.deviceId, 'default-cam')
  assert.deepEqual(video.srcObject.track.applied, [])
  assert.equal(events.missing, 0)
})

test('a camera that drops out before its video plays keeps its message', async () => {
  const playing = deferred()
  const { session, video, events, timers } = harness()
  video.play = () => playing.promise
  const starting = session.update(camera('cam'))
  await settle()
  video.srcObject.track.dropOut()
  playing.resolve()
  await starting

  assert.equal(events.status.at(-1), LOST_MESSAGE)
  assert.equal(events.devices.length, 0)
  assert.equal(timers.waiting(), 1)
})

test('a busy camera that is unplugged while CamFrame waits is not replaced by the default camera', async () => {
  let failure = 'NotReadableError'
  const { session, events, timers } = harness({
    respond: () => {
      throw namedError(failure)
    },
  })
  await session.update(camera('cam'))
  failure = 'NotFoundError'
  await timers.tick()

  assert.equal(events.missing, 0)
  assert.equal(events.status.at(-1), FAILED_MESSAGE)
  assert.equal(timers.waiting(), 1)
})

test('a refused camera permission is never asked for again by a timer', async () => {
  let failure = 'NotAllowedError'
  const { session, video, events, timers } = harness({
    respond: () => {
      if (failure) throw namedError(failure)
      return fakeStream('cam')
    },
  })
  await session.update(camera('cam'))
  assert.equal(timers.waiting(), 0)

  // Permission taken away while the camera is gone ends the retries too.
  failure = undefined
  await session.update(camera('other'))
  video.srcObject.track.dropOut()
  failure = 'NotAllowedError'
  await timers.tick()
  assert.match(events.status.at(-1), /Camera access is blocked/)
  assert.equal(timers.waiting(), 0)
})

test('a camera switch or quitting ends the wait for the old camera', async () => {
  const { session, requests, video, timers } = harness({
    respond: (constraints) => {
      if (requestedCamera(constraints) === 'busy') throw namedError('NotReadableError')
      return fakeStream(requestedCamera(constraints))
    },
  })
  await session.update(camera('busy'))
  assert.equal(timers.waiting(), 1)
  await session.update(camera('free'))
  assert.equal(timers.waiting(), 0)
  assert.equal(video.srcObject.track.deviceId, 'free')

  await session.update(camera('busy'))
  assert.equal(timers.waiting(), 1)
  session.stop()
  assert.equal(timers.waiting(), 0)
  assert.equal(requests.length, 3)
})

test('quitting while a retry is opening the camera shows nothing and waits for nothing', async () => {
  const opening = deferred()
  const { session, video, timers } = harness({
    respond: (constraints, attempt) => {
      if (attempt === 1) throw namedError('NotReadableError')
      return opening.promise
    },
  })
  await session.update(camera('cam'))
  await timers.tick()
  session.stop()
  const late = fakeStream('cam')
  opening.resolve(late)
  await settle()

  assert.equal(late.track.stopped, true)
  assert.equal(video.srcObject, null)
  assert.equal(timers.waiting(), 0)
})

test('an old camera that reports its end late changes nothing', async () => {
  const { session, video, events, timers } = harness()
  await session.update(camera('old'))
  const old = video.srcObject.track
  await session.update(camera('new'))
  const shown = video.srcObject
  const said = events.status.length
  old.dropOut()

  assert.equal(video.srcObject, shown)
  assert.equal(events.status.length, said)
  assert.equal(timers.waiting(), 0)

  session.stop()
  shown.track.dropOut()
  assert.equal(events.status.length, said)
  assert.equal(timers.waiting(), 0)
})

test('an older device scan that ends late never clears the message of a newer failure', async () => {
  const scan = deferred()
  const { session, events, mediaDevices } = harness({
    respond: (constraints) => {
      if (requestedCamera(constraints) === 'busy') throw namedError('NotReadableError')
      return fakeStream('first')
    },
  })
  mediaDevices.enumerateDevices = () => scan.promise
  const first = session.update(camera('first'))
  await settle()
  await session.update(camera('busy'))
  assert.equal(events.status.at(-1), IN_USE_MESSAGE)
  scan.resolve([])
  await first

  assert.equal(events.status.at(-1), IN_USE_MESSAGE)
  assert.equal(events.settled, 1)
})

test('a camera replaced while its video starts playing never clears the newer message', async () => {
  const playing = deferred()
  const { session, events, video } = harness({
    respond: (constraints) => {
      if (requestedCamera(constraints) === 'busy') throw namedError('NotReadableError')
      return fakeStream('first')
    },
  })
  video.play = () => playing.promise
  const first = session.update(camera('first'))
  await settle()
  await session.update(camera('busy'))
  playing.resolve()
  await first

  assert.equal(events.status.at(-1), IN_USE_MESSAGE)
  assert.equal(events.devices.length, 0)
})

test('a camera replaced after its first refusal is not opened a second time', async () => {
  const refusal = deferred()
  const { session, requests } = harness({
    respond: (constraints, attempt) => (attempt === 1 ? refusal.promise : fakeStream('second')),
  })
  const first = session.update(camera('first'))
  await session.update(camera('second'))
  refusal.reject(namedError('OverconstrainedError'))
  await first

  assert.deepEqual(requests.map(requestedCamera), ['first', 'second'])
})

test('stopping ends every track and detaches the halo', async () => {
  const { session, video, effectVideo } = harness()
  await session.update(camera('cam', '720p', 'blur'))
  const { track } = video.srcObject
  session.stop()
  assert.equal(track.stopped, true)
  assert.equal(effectVideo.srcObject, null)
})

test('the browser QA preview reports a working camera without capture', async () => {
  const events = { status: [], settled: 0 }
  const session = createCameraSession({
    video: fakeVideo(),
    effectVideo: fakeVideo(),
    onStatus: (message) => events.status.push(message),
    onSettled: () => events.settled++,
  })
  await session.update(camera('cam', '1080p', 'blur'))
  await session.update(camera('cam', '2160p', 'none'))
  await session.refreshDevices()

  assert.deepEqual(events, { status: [undefined], settled: 1 })
})
