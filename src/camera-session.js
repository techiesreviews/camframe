import { cameraConstraintsFor, cameraTrackConstraintsFor } from './cameras.js'

export const DEFAULT_CAMERA_LABEL = 'Default camera'
export const STARTING_CAMERA_MESSAGE = 'Starting camera.'
const CAMERA_FAILED_MESSAGE = 'CamFrame could not start this camera.'
const CAMERA_LOST_MESSAGE = 'Your camera was disconnected. CamFrame will show it again when it is back.'
const CAMERA_RETRY_DELAY_MS = 1000

const systemTimers = {
  setTimeout: (callback, ms) => setTimeout(callback, ms),
  clearTimeout: (timer) => clearTimeout(timer),
}

export function cameraErrorMessage(error, platform) {
  if (error?.name === 'NotAllowedError') {
    if (platform === 'darwin') {
      return 'Camera access is blocked. In System Settings, allow CamFrame to use the camera.'
    }
    if (platform === 'win32') {
      return 'Camera access is blocked. In Windows Settings, allow camera access for desktop apps.'
    }
    return 'Camera access is blocked. Allow CamFrame to use the camera in system privacy settings.'
  }
  if (error?.name === 'NotReadableError') return 'This camera is already in use by another app.'
  return CAMERA_FAILED_MESSAGE
}

function cameraOptionsFrom(devices = []) {
  return devices
    .filter((device) => device.kind === 'videoinput')
    .map((device, index) => ({
      deviceId: device.deviceId,
      label: device.label || `Camera ${index + 1}`,
    }))
}

function stopTracks(stream) {
  stream?.getTracks().forEach((track) => track.stop())
}

// Owns the Overlay's one camera MediaStream: acquiring the selected camera at the selected Camera
// quality, reusing it when the selection resolves to the same device, discarding stale results,
// applying quality changes in order without renegotiating, feeding the blur Frame effect's second
// video, and scanning devices. The Overlay renders what the callbacks report.
//
// Every change of capture mode on a live track is a visible risk on Windows (stale, black or another
// camera's frames, GitHub issue 5), so the track is only switched when the final Camera quality
// differs from the one it runs at, and a quality chosen while the camera starts is applied before
// the camera is shown.
//
// A camera that drops out or cannot start is tried again every second until it shows, another camera
// is chosen or CamFrame quits. Only that same camera is tried: another one could put the wrong
// picture in a recording. A refused permission is not retried. States: docs/state-machines.md.
//
// `mediaDevices` is `navigator.mediaDevices` (or a fake). Without it the session runs as the
// browser QA preview: it reports a working camera and never scans devices.
export function createCameraSession({
  mediaDevices,
  video,
  effectVideo,
  platform,
  onStatus = () => {},
  onSettled = () => {},
  onDevices = () => {},
  onSelectedCameraMissing = () => {},
  timers = systemTimers,
}) {
  let current
  let activeStream
  let activeCameraId
  // The Camera quality the active track runs at: the one it opened with, or the last one applied.
  let activeResolution
  // Camera qualities the camera being started or shown refused: never tried on it again.
  let refusedResolutions = new Set()
  // A started stream that is still getting its late Camera quality, not yet shown.
  let startingStream
  let startRequest = 0
  let deviceRequest = 0
  let qualityUpdates = Promise.resolve()
  // Bumped at every camera start: operations queued on an older chain do nothing.
  let qualityChain = 0
  // The camera that failed or dropped out and is waited for. For a lost "Default camera" this is the
  // device that was running, since the default may be another device by now.
  let awaitedCameraId
  // The awaited camera was running and dropped out, until its picture is back.
  let cameraLost = false
  let retryTimer
  let shownStatus

  const activeTrack = () => activeStream?.getVideoTracks()[0]
  const activeDeviceId = () => activeTrack()?.getSettings().deviceId

  // Retries that fail the same way report nothing new, so a screen reader does not repeat it.
  function setStatus(message) {
    if (message === shownStatus) return
    shownStatus = message
    onStatus(message)
  }

  function releaseCamera() {
    stopTracks(startingStream)
    stopTracks(activeStream)
    startingStream = undefined
    activeStream = undefined
    activeCameraId = undefined
    video.srcObject = null
    effectVideo.srcObject = null
  }

  function cameraFailed(cameraId, error) {
    releaseCamera()
    if (error?.name !== 'NotAllowedError') {
      awaitedCameraId = cameraId
      retryTimer = timers.setTimeout(() => open(cameraId), CAMERA_RETRY_DELAY_MS)
    }
    const message = cameraErrorMessage(error, platform)
    setStatus(cameraLost && message === CAMERA_FAILED_MESSAGE ? CAMERA_LOST_MESSAGE : message)
    onSettled()
  }

  function watchForLoss(stream, deviceId) {
    const [track] = stream.getVideoTracks()
    track?.addEventListener('ended', () => {
      if (stream !== activeStream && stream !== startingStream) return
      startRequest++
      if (stream === activeStream) cameraLost = true
      cameraFailed(deviceId)
    })
  }

  async function refreshDevices() {
    if (!mediaDevices) return
    const request = ++deviceRequest
    try {
      const devices = await mediaDevices.enumerateDevices()
      if (request !== deviceRequest) return
      const cameras = cameraOptionsFrom(devices)
      const selected = current?.cameraId || activeDeviceId()
      onDevices({
        cameras,
        selectedDeviceId: cameras.some((camera) => camera.deviceId === selected) ? selected : undefined,
      })
    } catch {
      if (request !== deviceRequest) return
      onDevices({ error: 'Camera scan failed' })
    }
  }

  async function syncEffectVideo() {
    if (current?.effect !== 'blur' || !activeStream) {
      effectVideo.pause()
      effectVideo.srcObject = null
      return
    }
    if (effectVideo.srcObject !== activeStream) effectVideo.srcObject = activeStream
    try {
      await effectVideo.play()
    } catch {
      // The primary camera video owns playback; a later update can retry the halo.
    }
  }

  function queueQualityUpdate() {
    const chain = qualityChain
    qualityUpdates = qualityUpdates.then(async () => {
      if (chain !== qualityChain) return
      const track = activeTrack()
      const { resolution } = current
      if (!track || track.readyState === 'ended' || !track.applyConstraints) return
      if (resolution === activeResolution || refusedResolutions.has(resolution)) return
      try {
        await track.applyConstraints(cameraTrackConstraintsFor({ resolution }))
        if (track === activeTrack()) activeResolution = resolution
      } catch (error) {
        // An unsupported profile leaves the camera running at its current mode.
        if (error?.name === 'OverconstrainedError' && track === activeTrack()) refusedResolutions.add(resolution)
      }
    })
    return qualityUpdates
  }

  async function getStream(cameraId, resolution, isCurrent) {
    try {
      return await mediaDevices.getUserMedia(cameraConstraintsFor(cameraId, { resolution }))
    } catch (error) {
      // A slower frame rate does not help when the camera itself is not there.
      if (error.name !== 'OverconstrainedError' || error.constraint === 'deviceId' || !isCurrent()) throw error
      return mediaDevices.getUserMedia(
        cameraConstraintsFor(cameraId, { allowSlowerFrameRate: true, resolution }),
      )
    }
  }

  async function start(cameraId) {
    if (!mediaDevices) {
      onStatus(undefined)
      onSettled()
      return
    }
    const deviceId = activeDeviceId()
    const reusable =
      cameraId === activeCameraId || (Boolean(cameraId) && cameraId === deviceId)
    if (activeStream && reusable) {
      activeCameraId = cameraId
      // The same update may also have changed the Camera quality or Frame effect (a Scene naming this
      // device).
      await Promise.all([queueQualityUpdate(), syncEffectVideo(), refreshDevices()])
      return
    }

    // Naming the camera that is waited for keeps its message.
    if (cameraId !== awaitedCameraId) {
      awaitedCameraId = undefined
      cameraLost = false
      setStatus(STARTING_CAMERA_MESSAGE)
    }
    await open(cameraId)
  }

  async function open(cameraId) {
    const request = ++startRequest
    const isCurrent = () => request === startRequest
    timers.clearTimeout(retryTimer)
    releaseCamera()
    // A switch still pending on the old camera (a stalled driver) must not hold back the new one.
    // Operations queued behind it belong to the old chain and do nothing when they finally run, and
    // the pending one no longer matches the active track, so it changes nothing either.
    qualityChain++
    qualityUpdates = Promise.resolve()
    const refused = new Set()
    refusedResolutions = refused
    // "Default camera" has no known device until its stream arrives. From then on a failure waits for
    // that device.
    let deviceId = cameraId

    try {
      let { resolution } = current
      const stream = await getStream(cameraId, resolution, isCurrent)
      if (!isCurrent()) {
        stopTracks(stream)
        return
      }
      const [track] = stream.getVideoTracks()
      // A Camera quality chosen while the camera was starting was skipped then. It is applied to
      // the new track here, before the stream reaches either video, so the change of mode is never
      // seen; and directly, not through the quality chain, which may still wait on the old camera.
      startingStream = stream
      deviceId = cameraId || track?.getSettings().deviceId || ''
      watchForLoss(stream, deviceId)
      const pending = () => current.resolution !== resolution && !refused.has(current.resolution)
      while (track?.applyConstraints && pending()) {
        const wanted = current.resolution
        let failure
        try {
          await track.applyConstraints(cameraTrackConstraintsFor({ resolution: wanted }))
          resolution = wanted
        } catch (error) {
          failure = error ?? new Error('applyConstraints failed')
        }
        if (!isCurrent()) {
          stopTracks(stream)
          return
        }
        if (failure?.name === 'OverconstrainedError') refused.add(wanted)
        else if (failure) break
      }
      if (track?.readyState !== 'live') throw new Error('The camera has no live video track')
      startingStream = undefined
      activeStream = stream
      activeCameraId = current.cameraId
      activeResolution = resolution
      awaitedCameraId = undefined
      // A late quality that failed for another reason gets one more try on the shown camera.
      if (pending()) queueQualityUpdate()
      video.srcObject = stream
      if (track && 'contentHint' in track) track.contentHint = 'motion'
      await video.play()
      if (!isCurrent()) return
      await syncEffectVideo()
      if (!isCurrent()) return
      await refreshDevices()
      if (!isCurrent()) return
      cameraLost = false
      setStatus(undefined)
      onSettled()
    } catch (error) {
      if (!isCurrent()) return
      const missing = error.name === 'OverconstrainedError' || error.name === 'NotFoundError'
      if (cameraId && missing && cameraId !== awaitedCameraId) {
        onSelectedCameraMissing()
        return
      }
      cameraFailed(deviceId, error)
    }
  }

  return {
    // Applies the camera-related Preferences. The first call starts the camera. Later calls only
    // change what changed: a new camera restarts capture, a new Camera quality is applied to the
    // running track, and a new Frame effect attaches or detaches the halo video.
    update({ cameraId = '', resolution, effect }) {
      const previous = current
      current = { cameraId, resolution, effect }
      if (!previous || previous.cameraId !== cameraId) return start(cameraId)
      const work = []
      if (mediaDevices && previous.resolution !== resolution) work.push(queueQualityUpdate())
      if (previous.effect !== effect) work.push(syncEffectVideo())
      return Promise.all(work)
    },
    refreshDevices,
    stop() {
      startRequest++
      timers.clearTimeout(retryTimer)
      releaseCamera()
    },
  }
}
