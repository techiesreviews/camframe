import assert from 'node:assert/strict'
import test from 'node:test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { watch } from 'node:fs'
import { chmod, mkdir, mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { createServer, request as httpRequest } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve, sep } from 'node:path'
import { _electron as electron } from 'playwright-core'

const require = createRequire(import.meta.url)
const projectRoot = resolve(import.meta.dirname, '..')
const electronExecutable = require('electron')
const artifactDirectory = join(projectRoot, 'qa', 'electron-smoke')

async function launchCamFrame(userDataDirectory, { args = [] } = {}) {
  const environment = { ...process.env }
  delete environment.ELECTRON_RUN_AS_NODE
  environment.CAMFRAME_E2E = '1'
  environment.CAMFRAME_E2E_USER_DATA_DIR = userDataDirectory

  return electron.launch({
    executablePath: electronExecutable,
    args: [...args, '.'],
    cwd: projectRoot,
    env: environment,
    timeout: 30_000,
  })
}

async function overlayBounds(application) {
  return application.evaluate(({ BrowserWindow }) => {
    const overlay = BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')
    return overlay?.getBounds()
  })
}

async function captureOverlay(application, filename) {
  const png = await application.evaluate(async ({ BrowserWindow }) => {
    const overlay = BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')
    const image = await overlay?.capturePage()
    return image?.toPNG().toString('base64')
  })
  assert.ok(png, `Electron should capture ${filename}`)
  await writeFile(join(artifactDirectory, filename), Buffer.from(png, 'base64'))
}

test('real Electron exercises the Overlay, IPC, camera profile, and accessibility state', async () => {
  await mkdir(artifactDirectory, { recursive: true })
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  const errors = []
  let application

  try {
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    page.on('pageerror', (error) => errors.push(`pageerror: ${error.message}`))
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(`console: ${message.text()}`)
    })

    await page.locator('#overlay').waitFor({ state: 'visible' })
    await page.waitForFunction(() => document.querySelector('#camera-state').hidden && document.querySelector('#camera').videoWidth > 0)
    assert.equal(await page.locator('#onboarding-panel').isVisible(), false)
    assert.equal((await page.evaluate(() => window.camFrame.getState())).completedOnboardingVersion, 0)
    await application.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].webContents.send('onboarding:show'))
    await page.locator('#onboarding-panel').waitFor({ state: 'visible' })
    await page.waitForFunction(() => document.querySelector('#inline-settings')?.dataset.activePanel === 'camera')

    assert.equal(await page.locator('#overlay-resolution-select').count(), 1)
    assert.equal(await page.locator('#fullscreen-resolution-select').count(), 0)
    assert.equal(await page.locator('#onboarding-title').textContent(), 'Choose your camera')
    await captureOverlay(application, '01-onboarding-camera.png')

    await page.locator('#onboarding-skip').click()
    await page.locator('#onboarding-panel').waitFor({ state: 'hidden' })
    await page.locator('#controls-button').click({ force: true })
    await page.locator('#inline-settings').waitFor({ state: 'visible' })
    await page.locator('#overlay-resolution-select').selectOption('1080p')
    await page.waitForTimeout(100)
    await captureOverlay(application, '02-camera-settings.png')

    const beforeProfile = await page.evaluate(() => {
      const track = document.querySelector('#camera')?.srcObject?.getVideoTracks()[0]
      return track?.getSettings() ?? null
    })
    assert.ok(beforeProfile, 'synthetic camera track should be active')

    await page.locator('#fullscreen-button').click({ force: true })
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.fullscreen === 'true')
    await page.waitForTimeout(350)
    const fullscreenBounds = await overlayBounds(application)
    const afterProfile = await page.evaluate(() => {
      const track = document.querySelector('#camera')?.srcObject?.getVideoTracks()[0]
      return track?.getSettings() ?? null
    })
    assert.equal(afterProfile?.deviceId, beforeProfile.deviceId)
    assert.equal(afterProfile?.width, beforeProfile.width)
    assert.equal(afterProfile?.height, beforeProfile.height)
    assert.ok(fullscreenBounds?.width > 640)

    await page.evaluate(() => window.camFrame.exitFullscreen())
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.fullscreen === 'false')
    await page.waitForTimeout(350)
    const compactBounds = await overlayBounds(application)
    assert.ok(compactBounds?.width <= 676)

    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.reducedMotion === 'true')
    await page.evaluate(() => window.camFrame.toggleFullscreen())
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.fullscreen === 'true')
    const reducedMotionBounds = await overlayBounds(application)
    assert.deepEqual(reducedMotionBounds, fullscreenBounds)

    const cdp = await page.context().newCDPSession(page)
    await cdp.send('Emulation.setEmulatedMedia', {
      features: [
        { name: 'prefers-reduced-motion', value: 'reduce' },
        { name: 'forced-colors', value: 'active' },
      ],
    })
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.highContrast === 'true')
    await captureOverlay(application, '03-fullscreen-high-contrast.png')

    const persistedState = await page.evaluate(() => window.camFrame.getState())
    assert.equal(persistedState.completedOnboardingVersion, 1)
    assert.equal(persistedState.overlayResolution, '1080p')
    assert.deepEqual(errors, [])
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: a camera that drops out shows a message and comes back by itself', async () => {
  await mkdir(artifactDirectory, { recursive: true })
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  let application

  try {
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    const cameraId = () => page.evaluate(() => {
      const video = document.querySelector('#camera')
      if (!document.querySelector('#camera-state').hidden || !video.videoWidth) return null
      return video.srcObject?.getVideoTracks()[0].getSettings().deviceId ?? null
    })
    const waitForPicture = () => page.waitForFunction(
      () => document.querySelector('#camera-state').hidden && document.querySelector('#camera').videoWidth > 0,
    )
    await waitForPicture()
    const before = await cameraId()
    assert.ok(before)

    // Chromium reads cameras in a process of its own: ending it ends the track, as a pulled cable does.
    await page.evaluate(() => {
      window.cameraMessages = []
      const state = document.querySelector('#camera-state')
      new MutationObserver(() => {
        window.cameraMessages.push({
          message: state.hidden ? null : state.innerText.trim(),
          picture: Boolean(document.querySelector('#camera').srcObject),
        })
      }).observe(state, { attributes: true, childList: true, characterData: true, subtree: true })
    })
    const ended = await application.evaluate(({ app }) => {
      const capture = app.getAppMetrics().find((metric) => metric.serviceName?.startsWith('video_capture'))
      return capture ? process.kill(capture.pid) : app.getAppMetrics().map((metric) => metric.serviceName ?? metric.type)
    })
    assert.equal(ended, true, `no video capture process in ${JSON.stringify(ended)}`)

    await page.waitForFunction(() => window.cameraMessages.length > 0)
    await captureOverlay(application, '05-camera-lost.png')
    await waitForPicture()
    const messages = await page.evaluate(() => window.cameraMessages)
    assert.deepEqual(messages[0], { message: 'Your camera was disconnected. CamFrame will show it again when it is back.', picture: false })
    assert.ok(messages.every(({ message }) => message === null || message === messages[0].message), JSON.stringify(messages))
    assert.equal(messages.at(-1).message, null)
    assert.equal(await cameraId(), before)
    await captureOverlay(application, '06-camera-back.png')

    // A camera that is not connected fails on its id, so CamFrame asks for it only once.
    assert.equal(await page.evaluate(() => navigator.mediaDevices
      .getUserMedia({ video: { deviceId: { exact: 'not-connected' }, frameRate: { min: 30 } } })
      .catch((error) => error.constraint)), 'deviceId')

    // While a camera is gone, the only other one must not look chosen already: choosing it would do nothing.
    await page.evaluate((lost) => {
      const devices = navigator.mediaDevices
      const open = devices.getUserMedia.bind(devices)
      devices.enumerateDevices = async () => [{ kind: 'videoinput', deviceId: 'other', label: 'Other camera' }]
      devices.getUserMedia = async (constraints) => {
        if (constraints.video.deviceId?.exact !== 'other') throw new DOMException('gone', 'NotFoundError')
        return open({ ...constraints, video: { ...constraints.video, deviceId: { exact: lost } } })
      }
      document.querySelector('#camera').srcObject.getVideoTracks()[0].dispatchEvent(new Event('ended'))
      devices.dispatchEvent(new Event('devicechange'))
    }, before)
    await page.waitForFunction(
      () => document.querySelector('#overlay-camera-select').options[0]?.value === 'other',
    )
    assert.equal(await page.evaluate(() => document.querySelector('#overlay-camera-select').selectedIndex), -1)
    assert.equal(await page.evaluate(() => document.querySelector('#camera-state').hidden), false)
    // The toolbar hides without a pointer over it, so a real click would miss it.
    await page.locator('#controls-button').dispatchEvent('click')
    await page.locator('#overlay-camera-select').selectOption('other', { timeout: 10_000 })
    await waitForPicture()
    assert.equal((await page.evaluate(() => window.camFrame.getState())).cameraId, 'other')
  } finally {
    await application?.close().catch(() => {}) // Safe to drop: the test already has its result.
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

function prompterCall(method, path, body) {
  return new Promise((resolve, reject) => {
    const request = httpRequest(
      {
        host: '127.0.0.1',
        port: 47833,
        method,
        path,
        agent: false,
        headers: { Origin: 'https://prompter.techies.tools', 'Content-Type': 'application/json' },
      },
      (response) => {
        let text = ''
        response.on('data', (chunk) => {
          text += chunk
        })
        response.on('end', () => resolve({ status: response.statusCode, body: JSON.parse(text) }))
      },
    )
    request.on('error', reject)
    if (body) request.write(JSON.stringify(body))
    request.end()
  })
}

// The smoke drives the real link port, so a CamFrame already running with the link on would get
// these cues (and move its Overlay). Stop before launching instead.
function portFree(port) {
  return new Promise((resolve) => {
    const probe = createServer()
    probe.once('error', () => resolve(false))
    probe.listen(port, '127.0.0.1', () => probe.close(() => resolve(true)))
  })
}

test('real Electron: starting CamFrame again shows the running one and leaves its Preferences alone', async () => {
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  const file = join(userDataDirectory, 'preferences.json')
  let application
  let second
  let watcher

  try {
    await writeFile(file, JSON.stringify({ schemaVersion: 14, completedOnboardingVersion: 1, size: 333, presets: [] }))
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    await page.waitForFunction(() => document.querySelector('#overlay'))
    const visible = () => application.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].isVisible())
    await page.evaluate(() => window.camFrame.updateState({ overlayVisible: false }))
    const until = async (wanted) => {
      const deadline = Date.now() + 5000
      while (await visible() !== wanted && Date.now() < deadline) await page.waitForTimeout(50) // the main process holds this state; no page event tells it
      assert.equal(await visible(), wanted)
    }
    await until(false)

    const environment = { ...process.env, CAMFRAME_E2E: '1', CAMFRAME_E2E_USER_DATA_DIR: userDataDirectory }
    delete environment.ELECTRON_RUN_AS_NODE
    // Every save names its temporary file by process, so a save by the second copy shows here.
    const touched = new Set()
    watcher = watch(userDataDirectory, (_, name) => touched.add(name))
    second = spawn(electronExecutable, ['.'], { cwd: projectRoot, env: environment, stdio: 'ignore' })
    const [code] = await once(second, 'exit', { signal: AbortSignal.timeout(20_000) })
    assert.equal(code, 0)

    await until(true)
    const readSaved = async () => JSON.parse(await readFile(file, 'utf8'))
    const savedBy = Date.now() + 5000
    let saved = await readSaved()
    while (saved.overlayVisible !== true && Date.now() < savedBy) {
      await page.waitForTimeout(50) // the save is a file on disk; no page event tells it
      saved = await readSaved()
    }
    assert.equal(saved.size, 333)
    assert.equal(saved.overlayVisible, true)
    const saves = [...touched].filter((name) => name?.startsWith('preferences.json.'))
    assert.ok(saves.length > 0, 'the running copy saves that its camera shows')
    assert.deepEqual(saves.filter((name) => name.includes(`.${second.pid}-`)), [], 'the second copy saves nothing')
  } finally {
    watcher?.close()
    if (second && second.exitCode === null) second.kill()
    await application?.close()
    const expectedPrefix = `${resolve(tmpdir())}${sep}`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: Prompter link cues switch Full screen, spots, and Scenes', async () => {
  assert.ok(
    await portFree(47833),
    'Port 47833 is busy (is CamFrame running with the Prompter link on?). Quit it and run the smoke again.',
  )
  await mkdir(artifactDirectory, { recursive: true })
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  await writeFile(
    join(userDataDirectory, 'preferences.json'),
    JSON.stringify({
      schemaVersion: 13,
      completedOnboardingVersion: 1,
      prompterLink: true,
      prompterMargin: 40,
      position: { x: 200, y: 200 },
      presets: [
        { id: 'preset-demo', name: 'Demo', settings: { size: 240, shape: 'rounded', position: { x: 120, y: 140 } } },
      ],
    }),
  )
  let application

  try {
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    await page.locator('#overlay').waitFor({ state: 'visible' })
    await page.waitForFunction(() => window.camFrame && true)

    const status = await prompterCall('GET', '/camframe/status')
    assert.equal(status.status, 200)
    assert.deepEqual(status.body.scenes, ['Demo'])

    const display = await application.evaluate(({ BrowserWindow, screen }) => {
      const overlay = BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')
      return screen.getDisplayMatching(overlay.getBounds())
    })

    assert.equal((await prompterCall('POST', '/camframe/cue', { size: 'full' })).status, 200)
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.fullscreen === 'true')
    await page.waitForTimeout(400)
    assert.deepEqual(await overlayBounds(application), display.bounds)

    assert.equal((await prompterCall('POST', '/camframe/cue', { size: 'small', position: 'bottom-right' })).status, 200)
    await page.waitForFunction(() => document.querySelector('#overlay')?.dataset.fullscreen === 'false')
    await page.waitForTimeout(400)
    const corner = await overlayBounds(application)
    const workArea = display.workArea
    assert.equal(corner.x + corner.width - 18, workArea.x + workArea.width - 40)
    assert.equal(corner.y + corner.height - 18, workArea.y + workArea.height - 40)
    await captureOverlay(application, '04-prompter-bottom-right.png')

    const scene = await prompterCall('POST', '/camframe/cue', { scene: 'demo' })
    assert.equal(scene.status, 200)
    await page.waitForTimeout(400)
    const sceneBounds = await overlayBounds(application)
    assert.deepEqual({ x: sceneBounds.x, y: sceneBounds.y, width: sceneBounds.width }, { x: 120, y: 140, width: 240 + 36 })
    assert.equal((await page.evaluate(() => window.camFrame.getState())).activePresetId, 'preset-demo')

    // A placed cue saves the new position in Preferences and clears the active Scene.
    assert.equal((await prompterCall('POST', '/camframe/cue', { size: 'small', position: 'top-left' })).status, 200)
    await page.waitForTimeout(400)
    const topLeft = await overlayBounds(application)
    const placedState = await page.evaluate(() => window.camFrame.getState())
    assert.equal(placedState.activePresetId, '')
    assert.deepEqual(placedState.position, { x: topLeft.x, y: topLeft.y })
    const saved = JSON.parse(await readFile(join(userDataDirectory, 'preferences.json'), 'utf8'))
    assert.deepEqual(saved.position, { x: topLeft.x, y: topLeft.y })

    const missing = await prompterCall('POST', '/camframe/cue', { scene: 'Outro' })
    assert.equal(missing.status, 404)

    // The toolbar button is the Prompter link's only control (ADR 0037): it flips the stored setting
    // through main, and its hidden description follows the link status.
    const linkControls = () =>
      page.evaluate(() => ({
        pressed: document.querySelector('#prompter-button').getAttribute('aria-pressed'),
        linkState: document.querySelector('#prompter-button').dataset.linkState,
        switchOn: document.querySelector('#overlay-prompter-status').textContent.startsWith('On.'),
      }))
    await page.evaluate(() => document.querySelector('#prompter-button').click())
    await page.waitForFunction(() => document.querySelector('#prompter-button').dataset.linkState === 'off')
    assert.deepEqual(await linkControls(), { pressed: 'false', linkState: 'off', switchOn: false })
    assert.equal((await page.evaluate(() => window.camFrame.getState())).prompterLink, false)
    await assert.rejects(prompterCall('GET', '/camframe/status'), /ECONNREFUSED/)

    await page.evaluate(() => document.querySelector('#prompter-button').click())
    await page.waitForFunction(() => document.querySelector('#prompter-button').dataset.linkState === 'on')
    assert.deepEqual(await linkControls(), { pressed: 'true', linkState: 'on', switchOn: true })
    assert.equal((await prompterCall('GET', '/camframe/status')).status, 200)

    // Quick presses before main answers: every press flips the one recent request, so an even batch
    // ends where it started and an odd batch flips it. One renderer's IPC messages arrive in order,
    // so `getState()` answers after the presses' patches.
    for (const [presses, end] of [
      [2, true],
      [3, false],
      [3, true],
    ]) {
      await page.evaluate((presses) => {
        for (let press = 0; press < presses; press += 1) document.querySelector('#prompter-button').click()
      }, presses)
      assert.equal((await page.evaluate(() => window.camFrame.getState())).prompterLink, end, `${presses} presses`)
      const linkState = end ? 'on' : 'off'
      await page.waitForFunction((linkState) => document.querySelector('#prompter-button').dataset.linkState === linkState, linkState)
      assert.deepEqual(await linkControls(), { pressed: String(end), linkState, switchOn: end })
      if (end) assert.equal((await prompterCall('GET', '/camframe/status')).status, 200)
      else await assert.rejects(prompterCall('GET', '/camframe/status'), /ECONNREFUSED/)
    }

    await page.evaluate(() => document.querySelector('#prompter-button').click())
    await page.waitForFunction(() => document.querySelector('#prompter-button').dataset.linkState === 'off')
    assert.deepEqual(await linkControls(), { pressed: 'false', linkState: 'off', switchOn: false })
    await assert.rejects(prompterCall('GET', '/camframe/status'), /ECONNREFUSED/)
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: layout Scenes go large and back to the original small size, and persist', async () => {
  assert.ok(await portFree(47833), 'Port 47833 is busy (is CamFrame running with the Prompter link on?).')
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  const look = { borderWidth: 4, frameEffect: 'glow', cameraZoom: 140, cameraPosition: { x: 40, y: 55 }, mirror: false }
  await writeFile(
    join(userDataDirectory, 'preferences.json'),
    JSON.stringify({
      schemaVersion: 13,
      completedOnboardingVersion: 1,
      prompterLink: true,
      size: 288,
      ...look,
      presets: [{ id: 'preset-demo', name: 'Demo', settings: { size: 240, shape: 'rounded', position: { x: 120, y: 140 } } }],
    }),
  )
  const chrome = { left: 18, top: 84 }
  const windowAt = (camera) => ({ x: camera.x - chrome.left, y: camera.y - chrome.top, width: camera.width + 36, height: camera.height + 102 })
  let application
  try {
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    await page.locator('#overlay').waitFor({ state: 'visible' })
    const status = async () => (await prompterCall('GET', '/camframe/status')).body
    // Re-reads the status until the camera has stopped moving (the move takes about 0.3 s).
    const settledOn = async (view) => {
      const deadline = Date.now() + 3000
      for (;;) {
        await view.waitForTimeout(50)
        const body = await status()
        if (body.view?.settled) return body
        assert.ok(Date.now() < deadline, 'the camera did not stop moving within 3 s')
      }
    }
    const settled = () => settledOn(page)

    const before = await status()
    assert.equal(before.smallSize, 288, 'a schema-13 document gets its size as the small size')
    const small = await prompterCall('POST', '/camframe/scenes', { name: 'Live small corner', size: 'small', position: 'bottom-right' })
    assert.equal(small.status, 200)
    const large = await prompterCall('POST', '/camframe/scenes', { name: 'Live right large', size: 432, position: 'right', withinRight: 0.3 })
    assert.equal(large.status, 200)
    const { workArea } = large.body.saved
    assert.ok(large.body.saved.camera.x >= workArea.x + workArea.width * 0.7)

    assert.equal((await prompterCall('POST', '/camframe/cue', { scene: 'Live right large' })).status, 200)
    const inLarge = await settled()
    assert.deepEqual(inLarge.view.camera, large.body.saved.camera)
    assert.deepEqual(await overlayBounds(application), windowAt(large.body.saved.camera))
    assert.equal(inLarge.smallSize, 288)
    assert.deepEqual(inLarge.look, before.look)

    assert.equal((await prompterCall('POST', '/camframe/cue', { scene: 'Live small corner' })).status, 200)
    const inSmall = await settled()
    assert.deepEqual(inSmall.view.camera, small.body.saved.camera)
    assert.equal(inSmall.view.camera.width, 288)
    assert.deepEqual(await overlayBounds(application), windowAt(small.body.saved.camera))
    assert.deepEqual(inSmall.look, before.look)

    assert.equal((await prompterCall('POST', '/camframe/cue', { scene: 'Live right large' })).status, 200)
    await settled()
    assert.equal((await prompterCall('POST', '/camframe/cue', { size: 'small', position: 'bottom-right' })).status, 200)
    assert.deepEqual((await settled()).view.camera, small.body.saved.camera)

    await page.waitForTimeout(300)
    await application.close()
    application = undefined
    const saved = JSON.parse(await readFile(join(userDataDirectory, 'preferences.json'), 'utf8'))
    assert.equal(saved.schemaVersion, 15)
    assert.equal(saved.prompterSmallSize, 288)
    assert.deepEqual(saved.presets.map((scene) => scene.name), ['Demo', 'Live small corner', 'Live right large'])
    assert.deepEqual(saved.presets[1].layout, { size: 'small', position: 'bottom-right' })
    assert.deepEqual(saved.presets[2].layout, { size: 432, position: 'right', withinRight: 0.3 })

    application = await launchCamFrame(userDataDirectory)
    const again = await application.firstWindow()
    await again.locator('#overlay').waitFor({ state: 'visible' })
    const relaunched = await status()
    assert.deepEqual(relaunched.scenes, ['Demo', 'Live small corner', 'Live right large'])
    assert.equal((await prompterCall('POST', '/camframe/cue', { scene: 'Live right large' })).status, 200)
    assert.deepEqual((await settledOn(again)).view.camera, large.body.saved.camera)
    assert.equal((await prompterCall('POST', '/camframe/cue', { scene: 'Live small corner' })).status, 200)
    assert.deepEqual((await settledOn(again)).view.camera, small.body.saved.camera)
    assert.deepEqual((await status()).look, before.look)

    // The Inline settings, tray and shortcut path (main's sceneContext wiring): change the look,
    // then apply the large Scene through the bridge. Size and place follow the Scene; the look stays.
    await again.evaluate(() => window.camFrame.updateState({ borderWidth: 9 }))
    await again.waitForTimeout(200)
    const changedLook = (await status()).look
    assert.notEqual(changedLook.signature, before.look.signature)
    const largeId = relaunched.sceneDetails.find((scene) => scene.name === 'Live right large').id
    await again.evaluate((id) => window.camFrame.applyPreset(id), largeId)
    const byBridge = await settledOn(again)
    assert.deepEqual(byBridge.view.camera, large.body.saved.camera)
    assert.deepEqual(await overlayBounds(application), windowAt(large.body.saved.camera))
    assert.equal(byBridge.look.signature, changedLook.signature)
    // Nothing is drawn for the Scene (ADR 0036); the name goes to the hidden screen-reader region.
    await again.waitForTimeout(200)
    assert.equal(await again.evaluate(() => document.querySelector('#presentation-toast').hidden), true)
    assert.equal(await again.evaluate(() => document.querySelector('#scene-announcer').textContent), 'Live right large')
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: the Scenes tab applies, autosaves, undoes, deletes, renames, saves, and switches list and grid', async () => {
  assert.ok(await portFree(47833), 'Port 47833 is busy (is CamFrame running with the Prompter link on?).')
  await mkdir(artifactDirectory, { recursive: true })
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  // A schema-14 file from before the Scenes tab: Start at login on, no Scenes, so the starters arrive.
  await writeFile(
    join(userDataDirectory, 'preferences.json'),
    JSON.stringify({ schemaVersion: 14, completedOnboardingVersion: 1, launchAtLogin: true, presets: [] }),
  )
  const errors = []
  let application
  try {
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    page.on('pageerror', (error) => errors.push(`pageerror: ${error.message}`))
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(`console: ${message.text()}`)
    })
    await page.locator('#overlay').waitFor({ state: 'visible' })
    const state = () => page.evaluate(() => window.camFrame.getState())
    const until = async (check, what) => {
      const deadline = Date.now() + 4000
      for (;;) {
        const current = await state()
        if (check(current)) return current
        assert.ok(Date.now() < deadline, `timed out waiting for ${what}`)
        await page.waitForTimeout(50)
      }
    }
    const tile = (name) => page.locator('.scene-main', { hasText: name })

    const first = await state()
    assert.equal(Object.hasOwn(first, 'launchAtLogin'), false)
    assert.deepEqual(first.presets.map((scene) => scene.name), ['Small bottom', 'Big right'])

    // The Overlay opens without focus; focus it as a click on it would, so its settings stay open.
    await application.evaluate(({ BrowserWindow }) => {
      BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')?.focus()
    })
    await page.waitForFunction(() => document.querySelector('.scenes-panel .scene-main'))
    // The toolbar shows while the pointer is over the camera.
    await page.locator('#camera-surface').hover()
    await page.locator('#controls-button').click()
    await page.locator('#inline-settings').waitFor({ state: 'visible' })
    await page.locator('[data-settings-tab="presets"]').click()
    assert.equal(await page.locator('#overlay-launch-toggle').count(), 0)
    assert.equal(await page.locator('#overlay-prompter-toggle').count(), 0)
    assert.equal(await page.locator('.scene-grid .scene-main').count(), 2)
    assert.equal(await page.locator('.scene-add-tile .scene-name').textContent(), 'Save look')

    // Putting a Scene on camera keeps the settings open.
    await tile('Big right').click()
    const big = await until((current) => current.activePresetId === 'starter-big-right', 'Big right on camera')
    assert.equal(big.size, 540)
    await page.waitForTimeout(400)
    assert.equal(await page.locator('#inline-settings').isVisible(), true)
    const bigBounds = await overlayBounds(application)
    assert.equal(bigBounds.width, 540 + 36)
    // The tile draws the camera where the window really put it, as a share of its display (the
    // Windows CI runner's display is 1024x768, so a fixed share would not hold).
    const display = await application.evaluate(
      ({ screen }, bounds) => screen.getDisplayNearestPoint({ x: bounds.x + bounds.width / 2, y: bounds.y + bounds.height / 2 }).bounds,
      bigBounds,
    )
    const drawn = await page.locator('.scene-tile.active .scene-screen-camera').evaluate((item) => ({
      left: Number.parseFloat(item.style.left),
      width: Number.parseFloat(item.style.width),
    }))
    const expected = {
      left: ((bigBounds.x + 18 - display.x) / display.width) * 100,
      width: (540 / display.width) * 100,
    }
    assert.ok(
      Math.abs(drawn.left - expected.left) < 0.5 && Math.abs(drawn.width - expected.width) < 0.5,
      `Big right's tile matches its place on a ${display.width}x${display.height} display (drawn ${JSON.stringify(drawn)}, real ${JSON.stringify(expected)})`,
    )
    assert.ok(drawn.left + drawn.width > 90, `Big right's tile camera reaches the right edge (${drawn.left + drawn.width}%)`)
    await captureOverlay(application, '10-scenes-grid.png')

    // Autosave: a hand change of the look is saved into the active Scene; its number shows a check
    // and Undo shows on it.
    await page.locator('#shape-button').click({ force: true })
    const changed = await until(
      (current) => current.presets[1].settings.shape === 'rounded' && current.sceneUndo?.id === 'starter-big-right',
      'the shape saved into Big right',
    )
    assert.equal(changed.activePresetId, 'starter-big-right')
    assert.equal(changed.presets[1].layout, undefined)
    await page.locator('.scene-tile.active .scene-slot.saved').waitFor({ state: 'visible' })
    await page.locator('.scene-tile.active [data-act="undo-change"]').waitFor({ state: 'visible' })
    await captureOverlay(application, '11-scenes-autosaved.png')

    // Undo puts Big right back as it was when it went on camera.
    await page.locator('.scene-tile.active [data-act="undo-change"]').click()
    const undone = await until((current) => current.presets[1].layout?.position === 'right', 'Big right restored')
    assert.equal(undone.shape, 'circle')
    assert.equal(undone.activePresetId, 'starter-big-right')

    // Rename keeps the look.
    await tile('Big right').focus()
    await page.keyboard.press('F2')
    await page.locator('[data-role="rename"]').fill('Talk')
    await page.keyboard.press('Enter')
    const renamed = await until((current) => current.presets[1].name === 'Talk', 'the rename')
    assert.deepEqual(renamed.presets[1].layout, undone.presets[1].layout)

    // Save look by keyboard: a third Scene from the live look, on camera at once, and focus on it.
    await page.locator('[data-act="save-open"]').focus()
    await page.keyboard.press('Enter')
    await page.locator('[data-role="new-name"]').waitFor({ state: 'visible' })
    const nameField = await page.locator('[data-role="new-name"]').elementHandle()
    const fieldKept = () => nameField.evaluate((field) => field.isConnected && document.activeElement === field)
    const saveButton = () =>
      page.locator('[data-act="save-ok"]').evaluate((button) => ({
        disabled: button.disabled,
        label: button.getAttribute('aria-label'),
        text: button.textContent.trim(),
      }))
    // Typing never swaps the name field (a swap cancels input-method composition and makes screen
    // readers read the field again); the save button follows the name in place.
    await page.keyboard.type('talk', { delay: 20 })
    assert.equal(await fieldKept(), true, 'the name field survives typing')
    assert.deepEqual(await saveButton(), { disabled: false, label: 'Replace Talk', text: 'Replace' })
    await page.keyboard.press('Control+a')
    await page.keyboard.press('Backspace')
    assert.equal(await fieldKept(), true, 'the name field survives clearing')
    assert.equal((await saveButton()).disabled, true)
    const composed = await nameField.evaluate((field) => {
      field.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true, data: '' }))
      field.value = 'Interv'
      field.dispatchEvent(new InputEvent('input', { bubbles: true, isComposing: true, data: 'Interv' }))
      // Enter and Escape while composing belong to the input method: no save, the form stays open.
      for (const key of ['Enter', 'Escape']) field.dispatchEvent(new KeyboardEvent('keydown', { key, isComposing: true, bubbles: true }))
      const during = field.isConnected && document.activeElement === field
      field.value = 'Interview'
      field.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: 'Interview' }))
      field.dispatchEvent(new InputEvent('input', { bubbles: true, data: 'Interview' }))
      return { during, after: field.isConnected && document.activeElement === field }
    })
    assert.deepEqual(composed, { during: true, after: true }, 'the name field survives input-method composition')
    assert.deepEqual(await saveButton(), { disabled: false, label: 'Save as scene 3', text: '' })
    await page.keyboard.press('Enter')
    const saved = await until((current) => current.presets.length === 3, 'the new Scene')
    assert.equal(saved.presets[2].name, 'Interview')
    assert.equal(saved.activePresetId, saved.presets[2].id)
    await page
      .waitForFunction((key) => document.activeElement?.dataset.key === key, `apply:${saved.presets[2].id}`, { timeout: 2000 })
      .catch(() => {})
    assert.equal(
      await page.evaluate(() => document.activeElement?.dataset.key),
      `apply:${saved.presets[2].id}`,
      'focus follows the saved Scene onto the camera',
    )
    // Save look with a taken name replaces that Scene (Small bottom, then a snapshot Scene); focus goes to it too.
    const smallId = saved.presets[0].id
    await page.locator('[data-act="save-open"]').focus()
    await page.keyboard.press('Enter')
    await page.locator('[data-role="new-name"]').waitFor({ state: 'visible' })
    await page.keyboard.type('Small bottom')
    assert.equal((await saveButton()).text, 'Replace')
    await page.keyboard.press('Enter')
    const replaced = await until((current) => current.activePresetId === smallId, 'Small bottom replaced and on camera')
    assert.equal(replaced.presets.length, 3)
    await page.waitForFunction((key) => document.activeElement?.dataset.key === key, `apply:${smallId}`, { timeout: 2000 }).catch(() => {})
    assert.equal(await page.evaluate(() => document.activeElement?.dataset.key), `apply:${smallId}`, 'focus follows a replaced Scene')

    // Delete shows Undo in the Scene's place; Ctrl+Z brings it back.
    await tile('Small bottom').focus()
    await page.keyboard.press('Delete')
    await until((current) => current.presets.length === 2 && current.sceneDeleted?.name === 'Small bottom', 'the delete')
    await page.locator('.scene-deleted [data-act="undo-delete"]').waitFor({ state: 'visible' })
    await page.keyboard.press('Control+z')
    const restored = await until((current) => current.presets.length === 3, 'the delete undone')
    assert.equal(restored.presets[0].name, 'Small bottom')

    // Alt+arrow moves a Scene; its number follows.
    await tile('Interview').focus()
    await page.keyboard.press('Alt+ArrowUp')
    const moved = await until((current) => current.presets[1].name === 'Interview', 'the reorder')
    assert.deepEqual(moved.presets.map((scene) => scene.name), ['Small bottom', 'Interview', 'Talk'])

    // Grid arrows go to the nearest Scene in the row above or below, also around a wide rename tile.
    const focusedName = () => page.evaluate(() => document.activeElement?.closest('[data-id]')?.querySelector('.scene-name')?.textContent)
    await tile('Talk').focus()
    await page.keyboard.press('ArrowUp')
    assert.equal(await focusedName(), 'Small bottom')
    await page.keyboard.press('ArrowUp')
    assert.equal(await focusedName(), 'Small bottom', 'up from the top row stays')
    await page.keyboard.press('ArrowRight')
    assert.equal(await focusedName(), 'Interview')
    await page.keyboard.press('F2')
    await tile('Small bottom').focus()
    await page.keyboard.press('ArrowDown')
    assert.equal(await focusedName(), 'Talk', 'down skips the wide rename tile to the nearest Scene below')
    await page.locator('[data-role="rename"]').focus()
    await page.keyboard.press('Escape')
    await page.locator('[data-role="rename"]').waitFor({ state: 'detached' })

    // List view, kept in Preferences.
    await page.locator('[data-view="list"]').click()
    await until((current) => current.sceneView === 'list', 'the list view')
    assert.equal(await page.locator('.scene-list .scene-main').count(), 3)
    await captureOverlay(application, '12-scenes-list.png')

    // Escape closes the settings; the Prompter link still answers with the Scenes and applies one by name.
    await page.locator('.scene-list .scene-main').first().focus()
    await page.keyboard.press('Escape')
    await page.locator('#inline-settings').waitFor({ state: 'hidden' })
    await page.locator('#prompter-button').click({ force: true })
    await until((current) => current.prompterLinkStatus?.state === 'on', 'the Prompter link')
    const status = await prompterCall('GET', '/camframe/status')
    assert.deepEqual(status.body.scenes, ['Small bottom', 'Interview', 'Talk'])
    assert.equal(status.body.sceneDetails[2].kind, 'layout')
    assert.equal((await prompterCall('POST', '/camframe/cue', { scene: 'talk' })).status, 200)
    await until((current) => current.activePresetId === 'starter-big-right', 'the cue')
    assert.deepEqual(errors, [])

    await application.close()
    application = undefined
    const file = JSON.parse(await readFile(join(userDataDirectory, 'preferences.json'), 'utf8'))
    assert.equal(file.schemaVersion, 15)
    assert.equal(file.sceneView, 'list')
    assert.equal(Object.hasOwn(file, 'launchAtLogin'), false)
    assert.deepEqual(file.presets.map((scene) => scene.name), ['Small bottom', 'Interview', 'Talk'])
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

// TOOLS-156: a window position saved on a display that is gone ran CamFrame out of sight.
test('real Electron: a saved place off every screen opens on screen, and a lost window comes back', async () => {
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  const offScreen = { x: 30000, y: -20000 }
  await writeFile(
    join(userDataDirectory, 'preferences.json'),
    JSON.stringify({
      schemaVersion: 15,
      completedOnboardingVersion: 1,
      position: offScreen,
      presets: [{ id: 'preset-desk', name: 'Desk', settings: { size: 288, position: { x: 30000, y: 400 } } }],
    }),
  )
  // Whether the Overlay's camera is mostly on a connected display's work area.
  const onScreen = (application) =>
    application.evaluate(({ BrowserWindow, screen }) => {
      const overlay = BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')
      const bounds = overlay.getBounds()
      const camera = { x: bounds.x + 18, y: bounds.y + 84, width: bounds.width - 36, height: bounds.height - 102 }
      let visible = 0
      for (const { workArea: area } of screen.getAllDisplays()) {
        const width = Math.min(camera.x + camera.width, area.x + area.width) - Math.max(camera.x, area.x)
        const height = Math.min(camera.y + camera.height, area.y + area.height) - Math.max(camera.y, area.y)
        if (width > 0 && height > 0) visible += width * height
      }
      return { visible: overlay.isVisible(), share: visible / (camera.width * camera.height), bounds }
    })
  let application
  try {
    // Wayland reports no window positions, so Linux runs this one through X11 (Xwayland).
    application = await launchCamFrame(userDataDirectory, { args: process.platform === 'linux' ? ['--ozone-platform=x11'] : [] })
    const page = await application.firstWindow()
    await page.locator('#overlay').waitFor({ state: 'visible' })
    const until = async (what) => {
      const deadline = Date.now() + 4000
      for (;;) {
        const current = await onScreen(application)
        if (current.visible && current.share >= 0.5) return current
        assert.ok(Date.now() < deadline, `${what}: ${JSON.stringify(current)}`)
        await page.waitForTimeout(50)
      }
    }
    const started = await until('the Overlay did not open on screen')
    const state = await page.evaluate(() => window.camFrame.getState())
    assert.deepEqual(state.position, { x: started.bounds.x, y: started.bounds.y }, 'the place it opened at is stored')
    assert.deepEqual(state.presets[0].settings.position, { x: 30000, y: 400 }, 'the Scenes are kept as saved')

    // A display change (the desk display unplugged) with the window lost brings it back.
    await application.evaluate(({ BrowserWindow, screen }) => {
      const overlay = BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')
      overlay.setPosition(30000, -20000)
      screen.emit('display-removed', {}, screen.getPrimaryDisplay())
    })
    await until('the Overlay did not come back after a display change')

    // The Desk Scene, saved on a display that is gone, opens clamped onto the display nearest it,
    // against its right edge at its saved height (not moved to the bottom right corner).
    await page.evaluate(() => window.camFrame.applyPreset('preset-desk'))
    await page.waitForTimeout(500)
    const desk = await until('the Desk Scene opened off screen')
    const nearest = await application.evaluate(({ screen }) => screen.getDisplayNearestPoint({ x: 30018, y: 484 }).workArea)
    assert.deepEqual(
      { x: desk.bounds.x, y: desk.bounds.y },
      { x: nearest.x + nearest.width - desk.bounds.width, y: Math.min(400, nearest.y + nearest.height - desk.bounds.height) },
    )

    // Bringing the window back stores the place in Preferences only: the active Scene keeps its spot.
    await application.evaluate(({ BrowserWindow, screen }) => {
      const overlay = BrowserWindow.getAllWindows().find((window) => window.getTitle() === 'CamFrame overlay')
      overlay.setPosition(30000, -20000)
      screen.emit('display-removed', {}, screen.getPrimaryDisplay())
    })
    const back = await until('the Overlay did not come back with Desk on camera')
    const after = await page.evaluate(() => window.camFrame.getState())
    assert.equal(after.activePresetId, 'preset-desk')
    assert.deepEqual(after.position, { x: back.bounds.x, y: back.bounds.y })
    assert.deepEqual(after.presets[0].settings.position, { x: 30000, y: 400 })
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: a Shape change saves the place the window lands on, and the Scene opens there again (B1)', async () => {
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  await writeFile(
    join(userDataDirectory, 'preferences.json'),
    JSON.stringify({
      schemaVersion: 15,
      completedOnboardingVersion: 1,
      position: { x: 300, y: 200 },
      presets: [
        { id: 'preset-desk', name: 'Desk', settings: { shape: 'circle', size: 288, position: { x: 300, y: 200 } } },
        { id: 'preset-talk', name: 'Talk', settings: { shape: 'rounded', size: 240, position: { x: 120, y: 140 } } },
      ],
    }),
  )
  let application
  try {
    // Wayland reports no window positions, so Linux runs this one through X11 (Xwayland).
    application = await launchCamFrame(userDataDirectory, { args: process.platform === 'linux' ? ['--ozone-platform=x11'] : [] })
    const page = await application.firstWindow()
    await page.locator('#overlay').waitFor({ state: 'visible' })
    await page.waitForFunction(() => window.camFrame && true)
    const state = () => page.evaluate(() => window.camFrame.getState())
    // Waits until the window's top-left and the stored state both pass `check`.
    const until = async (check, what) => {
      const deadline = Date.now() + 4000
      for (;;) {
        const current = { bounds: await overlayBounds(application), state: await state() }
        if (check(current)) return current
        assert.ok(Date.now() < deadline, `timed out waiting for ${what}: ${JSON.stringify(current.bounds)}`)
        await page.waitForTimeout(50)
      }
    }
    const at = (bounds, place) => bounds.x === place.x && bounds.y === place.y

    await page.evaluate(() => window.camFrame.applyPreset('preset-desk'))
    await until(({ bounds, state }) => state.activePresetId === 'preset-desk' && at(bounds, { x: 300, y: 200 }), 'Desk on camera')
    // Let the Scene's move animation end; a change during it leaves the window as it is.
    await page.waitForTimeout(500)

    // A circle to Wide keeps the camera's centre, so the window moves down; the Scene saves where it went.
    await page.evaluate(() => window.camFrame.updateState({ shape: 'landscape' }))
    const wide = await until(
      ({ bounds, state }) => state.presets[0].settings.shape === 'landscape' && bounds.y !== 200,
      'the Wide shape saved into Desk',
    )
    await page.waitForTimeout(300)
    const landed = await overlayBounds(application)
    const saved = (await state()).presets[0].settings.position
    assert.deepEqual(saved, { x: landed.x, y: landed.y }, 'Desk saved the place the window landed on')
    assert.deepEqual(wide.state.position, saved, 'Preferences hold the same place')
    assert.equal(wide.state.activePresetId, 'preset-desk')

    // Another Scene, then Desk again: Desk opens exactly where it was left.
    await page.evaluate(() => window.camFrame.applyPreset('preset-talk'))
    // Wait for the window to reach Talk's place, so Desk's check below sees a real move back.
    await until(({ bounds, state }) => state.activePresetId === 'preset-talk' && at(bounds, { x: 120, y: 140 }), 'Talk on camera')
    await page.evaluate(() => window.camFrame.applyPreset('preset-desk'))
    await until(({ bounds, state }) => state.activePresetId === 'preset-desk' && at(bounds, saved), 'Desk back where it was left')
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: a cut-off preferences.json opens with the last good copy, and the next save repairs it', async () => {
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  const good = JSON.stringify({
    schemaVersion: 15,
    completedOnboardingVersion: 1,
    presets: [{ id: 'preset-interview', name: 'Interview', settings: { size: 288 } }],
  })
  // What an in-place write cut short by a crash or power cut leaves behind (bug B4, ADR 0039).
  await writeFile(join(userDataDirectory, 'preferences.json'), good.slice(0, 60))
  await writeFile(join(userDataDirectory, 'preferences.last-good.json'), good)
  let application
  try {
    application = await launchCamFrame(userDataDirectory)
    const page = await application.firstWindow()
    await page.locator('#overlay').waitFor({ state: 'visible' })
    const state = await page.evaluate(() => window.camFrame.getState())
    assert.deepEqual(state.presets.map((scene) => scene.name), ['Interview'], 'the Scenes come back from the last good copy')
    assert.equal(state.completedOnboardingVersion, 1, 'no onboarding, as for a returning user')

    await application.close()
    application = undefined
    const saved = JSON.parse(await readFile(join(userDataDirectory, 'preferences.json'), 'utf8'))
    assert.deepEqual(saved.presets.map((scene) => scene.name), ['Interview'], 'the quit save writes a whole file again')
    assert.equal(await readFile(join(userDataDirectory, 'preferences.last-good.json'), 'utf8'), good, 'the broken file never became the copy')
  } finally {
    await application?.close().catch(() => {})
    const expectedPrefix = `${resolve(tmpdir())}${sep}camframe-electron-smoke-`
    if (resolve(userDataDirectory).startsWith(expectedPrefix)) {
      await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
    }
  }
})

test('real Electron: startup records load reasons without settings contents', async () => {
  for (const primary of ['missing', 'damaged', 'unreadable']) {
    for (const backup of [false, true]) {
      const directory = await mkdtemp(join(tmpdir(), 'camframe-load-outcome-'))
      const path = join(directory, 'preferences.json')
      if (primary === 'damaged') await writeFile(path, '{Private primary Scene')
      if (primary === 'unreadable') await mkdir(path)
      if (backup) await writeFile(join(directory, 'preferences.last-good.json'), JSON.stringify({
        schemaVersion: 15,
        completedOnboardingVersion: 1,
        presets: [{ id: 'private', name: 'Private backup Scene', settings: { size: 350 } }],
      }))
      let application
      try {
        application = await launchCamFrame(directory)
        const page = await application.firstWindow()
        await page.locator('#overlay').waitFor({ state: 'visible' })
        const state = await page.evaluate(() => window.camFrame.getState())
        const recovered = primary !== 'missing' && backup
        assert.equal(state.presets[0].name, recovered ? 'Private backup Scene' : 'Small bottom')
        const outcome = await application.evaluate((_, path) => {
          const main = process.getBuiltinModule('node:module').createRequire(path)(path)
          return main.preferencesLoadOutcome()
        }, join(projectRoot, 'src/main.js'))
        assert.equal(outcome.source, recovered ? 'backup' : 'defaults')
        assert.equal(outcome.primary.status, primary)
        if (primary === 'unreadable') assert.match(outcome.primary.code, /^E[A-Z]+$/)
        assert.doesNotMatch(JSON.stringify(outcome), /Private|presets|preferences\.json/)
        assert.equal(Object.hasOwn(state, 'loadOutcome'), false, 'diagnostics stay out of renderer settings')
      } finally {
        await application?.close().catch(() => {})
        await rm(directory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
      }
    }
  }
})

test('real Electron: unreadable Preferences survive debounced saves and quit without an error dialog', {
  skip: process.platform === 'win32' ? 'Unix read permissions; Windows rename failures are covered by the store suite' : false,
}, async () => {
  const userDataDirectory = await mkdtemp(join(tmpdir(), 'camframe-electron-smoke-'))
  const path = join(userDataDirectory, 'preferences.json')
  const original = JSON.stringify({
    schemaVersion: 15,
    completedOnboardingVersion: 1,
    size: 412,
    presets: [{ id: 'saved', name: 'Saved Interview', settings: { size: 412 } }],
  })
  await writeFile(path, original)
  const { mode } = await stat(path)
  await chmod(path, 0o000)
  let application
  let saveOutput = ''
  try {
    await assert.rejects(readFile(path), { code: 'EACCES' })
    application = await launchCamFrame(userDataDirectory)
    application.process().stderr.on('data', (chunk) => { saveOutput += chunk.toString() })
    // An uncaught timer error opens Electron's native error dialog. Capture calls without showing it.
    await application.evaluate(({ app, dialog }) => {
      const errors = []
      dialog.showErrorBox = (title, message) => errors.push({ title, message })
      globalThis.preferencesSaveErrors = errors
      globalThis.preferencesSaveLogs = []
      const log = console.error
      console.error = (...args) => {
        globalThis.preferencesSaveLogs.push({ message: args[0], code: args[1]?.code })
        log(...args, app.isQuitting ? 'preferences-quit-save' : '')
      }
    })
    const page = await application.firstWindow()
    await page.locator('#overlay').waitFor({ state: 'visible' })
    await page.evaluate(() => window.camFrame.updateState({ size: 340 }))
    await page.waitForTimeout(350)
    assert.deepEqual(await application.evaluate(() => globalThis.preferencesSaveErrors), [])
    assert.ok(await application.evaluate(() => globalThis.preferencesSaveLogs.some(
      (entry) => String(entry.message).includes('could not save Preferences') && entry.code === 'EACCES',
    )), 'the debounced save was tried and refused')
    await chmod(path, mode)
    assert.equal(await readFile(path, 'utf8'), original, 'debounced saves keep the original')

    saveOutput = ''
    await application.close()
    application = undefined
    assert.match(saveOutput, /could not save Preferences:[\s\S]*EACCES[\s\S]*preferences-quit-save/, 'quit tried and refused a save after access returned')
    assert.equal(await readFile(path, 'utf8'), original, 'the fallback session keeps the original after access returns')

    application = await launchCamFrame(userDataDirectory)
    const restored = await (await application.firstWindow()).evaluate(() => window.camFrame.getState())
    assert.equal(restored.size, 412)
    assert.deepEqual(restored.presets.map((scene) => scene.name), ['Saved Interview'])
  } finally {
    await chmod(path, mode).catch(() => {})
    await application?.close().catch(() => {})
    await rm(userDataDirectory, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
  }
})
