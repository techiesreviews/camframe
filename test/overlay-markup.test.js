import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { BRIDGE_CONTRACT } from '../src/bridge.js'
import { ONBOARDING_STEP_COUNT } from '../src/onboarding.js'

// Static contracts for markup, styles, and Electron wiring that have no testable interface.
// Behavior lives in the module suites; keep these to what only the source text can show.

const sourceRoot = join(import.meta.dirname, '..', 'src')
// .gitattributes keeps new checkouts LF; an older Windows checkout may still hold CRLF, and the contracts below match LF.
const read = (file) => readFileSync(join(sourceRoot, file), 'utf8').replace(/\r\n/g, '\n')
const overlayHtml = read('overlay.html')
const overlayCss = read('overlay.css')
const overlaySource = read('overlay.js')
const mainSource = read('main.js')

test('onboarding is reachable through the Overlay and tray Help', () => {
  assert.match(overlayHtml, /class="onboarding-coachmark"[^>]*id="onboarding-panel"[^>]*role="dialog"/)
  assert.doesNotMatch(overlayHtml, /id="onboarding-panel"[^>]*aria-modal="true"/)
  assert.match(overlayHtml, /id="onboarding-title"[^>]*tabindex="-1"/)
  assert.match(overlayHtml, /id="onboarding-progress-label">Getting started<\/p>/)
  assert.match(overlayHtml, /id="onboarding-progress"[^>]*role="progressbar"[^>]*aria-valuenow="1"/)
  assert.match(overlayHtml, /id="onboarding-demo-mouse"[^>]*aria-hidden="true"[^>]*hidden/)
  assert.equal((overlayHtml.match(/data-onboarding-progress=/g) ?? []).length, ONBOARDING_STEP_COUNT)
  assert.match(mainSource, /label: 'Help & onboarding', click: showOnboarding/)
})

test('the onboarding coach mark sits above the toolbar in the reserved space', () => {
  assert.match(overlaySource, /const toolbarTop = onboardingOffset \+ 22/)
  assert.match(overlaySource, /onboardingPanel\.dataset\.placement = 'above'/)
  assert.match(overlaySource, /new ResizeObserver\(\(\) => tour\.relayout\(\)\)\.observe\(overlay\)/)
  assert.doesNotMatch(overlaySource, /Getting started · Step/)
  assert.match(overlayCss, /top:\s*calc\(22px \+ var\(--onboarding-offset\)\)/)
  assert.match(overlayCss, /top:\s*var\(--settings-top\)/)
  assert.match(overlayCss, /max-height:\s*calc\(100% - var\(--settings-top\)\)/)
  assert.match(overlayCss, /\.overlay\[data-onboarding='true'\] \.hover-toolbar\s*\{[^}]*transform:\s*none[^}]*transition:\s*none/s)
})

test('onboarding highlights, progress, and the demo cursor have their visual contract', () => {
  assert.match(overlayCss, /\.hover-toolbar button\[data-onboarding-target='true'\][^{]*\{[^}]*color:\s*#e5e5e5[^}]*outline:\s*2px solid #fb923c[^}]*background:\s*#19191b/s)
  assert.match(overlayCss, /\.onboarding-progress\s*\{[^}]*display:\s*grid/s)
  assert.match(overlayCss, /\.onboarding-demo-mouse\s*\{[^}]*pointer-events:\s*none/s)
  assert.match(overlayCss, /@media \(prefers-reduced-motion: reduce\)[\s\S]*\.onboarding-demo-mouse\s*\{\s*display:\s*none/s)
})

test('Camera quality is one control used in Compact mode and Full screen', () => {
  assert.match(overlayHtml, /<legend>Camera quality<\/legend>/)
  assert.equal((overlayHtml.match(/id="overlay-resolution-select"/g) ?? []).length, 1)
  assert.doesNotMatch(overlayHtml, /fullscreen-resolution-select/)
})

test('toolbar centering does not depend on the animated transform', () => {
  const toolbarRule = overlayCss.match(/(?:^|\n)\.hover-toolbar\s*\{([^}]+)\}/)?.[1] ?? ''

  assert.match(toolbarRule, /--toolbar-width:\s*min\(234px,/)
  assert.match(toolbarRule, /var\(--active-camera-left\)/)
  assert.match(toolbarRule, /var\(--active-camera-width\)/)
  assert.doesNotMatch(toolbarRule, /translateX/)
})

test('every camera shape is clipped in CSS', () => {
  assert.match(overlayCss, /\.overlay\[data-shape='circle'\] \.camera-surface\s*\{[^}]*clip-path:\s*inset\(0 round 50%\)/s)
  assert.match(overlayCss, /\.overlay\[data-shape='rounded'\] \.camera-surface\s*\{[^}]*clip-path:\s*inset\(0 round 16%\)/s)
  assert.match(overlayCss, /\.overlay\[data-shape='portrait'\] \.camera-surface[^}]*clip-path:\s*inset\(0 round 12%\)/s)
  assert.match(overlayCss, /\.overlay\[data-fullscreen='true'\] \.camera-surface\s*\{[^}]*clip-path:\s*inset\(0\)/s)
})

test('the Scenes tab holds only Scenes; Start at login, the shortcut list and the Prompter link section are gone', () => {
  const settings = overlayHtml.match(/<section class="inline-settings"[\s\S]*?<\/section>/)?.[0] ?? ''
  assert.match(settings, /<div class="scenes-panel" id="scenes-panel" data-settings-panel="presets" role="group" aria-labelledby="scenes-title"><\/div>/)
  assert.equal((settings.match(/data-settings-panel="presets"/g) ?? []).length, 1)
  for (const gone of ['overlay-launch-toggle', 'shortcut-list', 'inline-prompter', 'overlay-prompter-toggle', 'overlay-prompter-full', 'overlay-prompter-small', 'overlay-prompter-margin', 'overlay-preset-select', 'Manage scenes']) {
    assert.doesNotMatch(overlayHtml, new RegExp(gone))
  }
  assert.doesNotMatch(mainSource, /setLoginItemSettings\(\{ openAtLogin: settings/)
  assert.match(overlaySource, /const scenesPanel = createScenesPanel\(\{/)
  assert.match(overlaySource, /scenesPanel\.update\(state\)/)
  // Ctrl+Z undoes a Scene change or delete only on the Scenes tab, where the Undo it uses is shown.
  assert.match(overlaySource, /interaction\.controlsOpen &&\n {4}inlineSettings\.dataset\.activePanel === 'presets' &&\n {4}!typingIn\(event\.target\) &&\n {4}scenesPanel\.undo\(\)/)
  // The settings stay open while Scenes are applied, saved and deleted (ADR 0037).
  assert.doesNotMatch(read('scenes-panel.js'), /setControlsOpen|closeSettings\(\)\s*\n\s*camFrame/)
  assert.doesNotMatch(read('scenes-tab-state.js'), /setControlsOpen|closeSettings\(\)/)
})

test('every Scenes tab button reaches a tab state handler', () => {
  const panel = read('scenes-panel.js')
  const allowed = [...panel.match(/const BUTTON_ACTS = new Set\(\[([^\]]+)\]\)/)[1].matchAll(/'([^']+)'/g)].map((match) => match[1])
  // Literal `data-act`s, plus the ones the confirm and file button helpers are called with.
  const drawn = new Set([...panel.matchAll(/'data-act': '([^']+)'|(?:confirmButton|fileButton)\('([^']+)'/g)].map((match) => match[1] ?? match[2]))
  assert.ok(['rename-ok', 'import', 'export'].every((act) => drawn.has(act)))
  for (const act of drawn) assert.ok(allowed.includes(act), `${act} is drawn but not in BUTTON_ACTS, so its clicks are ignored`)
  const handlers = read('scenes-tab-state.js').split('\n  const handlers = {\n')[1].split('\n  }\n')[0]
  for (const act of allowed) assert.match(handlers, new RegExp(`\\n {4}('${act}'|${act}): `), `${act} has no tab state handler`)
})

test('the Scenes tab uses only Phosphor glyphs that the embedded font maps', () => {
  const icons = read('assets/icons.css')
  const panel = read('scenes-panel.js')
  const used = new Set([
    ...[...panel.matchAll(/icon\('([a-z-]+)'\)/g)].map((match) => match[1]),
    ...[...panel.matchAll(/viewButton\('[a-z]+', '[^']+', '([a-z-]+)'\)/g)].map((match) => match[1]),
    ...[...panel.matchAll(/fileButton\('[a-z]+', '([a-z-]+)'/g)].map((match) => match[1]),
  ])
  for (const glyph of ['check', 'list', 'squares-four', 'pencil-simple', 'trash', 'arrow-counter-clockwise', 'plus']) {
    assert.ok(used.has(glyph), glyph)
  }
  for (const glyph of used) assert.match(icons, new RegExp(`\\.ph-${glyph}::before \\{`), glyph)
})

test('Inline settings use tabs instead of one long control stack', () => {
  assert.match(overlayHtml, /data-settings-tab="camera" aria-pressed="true"/)
  assert.match(overlayHtml, /data-settings-tab="appearance" aria-pressed="false"/)
  assert.match(overlayHtml, /data-settings-tab="presets" aria-pressed="false"/)
  assert.match(overlayHtml, /data-settings-panel="camera"/)
  assert.match(overlayHtml, /data-settings-panel="appearance"/)
  assert.match(overlayHtml, /data-settings-panel="presets"/)
  assert.match(overlaySource, /inlineSettings\.dataset\.activePanel = panel/)
})

test('framing uses the target tool without duplicate size or zoom controls', () => {
  assert.match(overlayHtml, /id="position-button"[^>]*title="Frame camera"/)
  assert.match(overlayHtml, /class="framing-support"[^>]*aria-live="polite"/)
  assert.match(overlayHtml, /Zoom <span id="framing-zoom">100%<\/span>/)
  assert.doesNotMatch(overlayHtml, /Drag · Scroll · Double-click resets/)
  assert.doesNotMatch(overlayHtml, /id="overlay-(?:size|zoom)-range"/)
  assert.match(overlaySource, /cameraSurface\.addEventListener\(\s*'wheel'/)
  assert.match(overlaySource, /cameraZoomAfterWheel\(state\.cameraZoom, event\.deltaY\)/)
  assert.match(overlaySource, /cameraFramingStyles\(framing\)/)
  assert.match(overlaySource, /const framing = centeredFraming\(\)/)
})

test('presentation controls expose shortcuts, tray Scenes, and notices', () => {
  assert.match(overlayHtml, /id="presentation-toast"[^>]*aria-live="polite"/)
  // Scene names are read out, never drawn (ADR 0036).
  assert.match(overlayHtml, /id="scene-announcer"[^>]*role="status" aria-live="polite"/)
  assert.match(overlayCss, /\.scene-announcer,\n\.visually-hidden \{[^}]*width: 1px;[^}]*clip-path: inset\(50%\)/)
  assert.match(overlaySource, /function announce\(text\) \{\s*sceneAnnouncer\.textContent = ''/)
  assert.match(overlaySource, /camFrame\.onSceneAnnouncement\(announce\)/)
  assert.match(mainSource, /if \(result\.announce\) announceScene\(result\.announce\)/)
  assert.match(mainSource, /label: 'Scenes', submenu: presetMenu/)
  assert.match(mainSource, /CommandOrControl\+Shift\+H/)
  assert.match(mainSource, /CommandOrControl\+Shift\+F/)
  assert.match(mainSource, /CommandOrControl\+Shift\+P/)
  assert.match(mainSource, /CommandOrControl\+Shift\+\$\{index \+ 1\}/)
})

test('the mirror control lives in Inline settings instead of the toolbar', () => {
  const toolbar = overlayHtml.match(/<nav class="hover-toolbar"[\s\S]*?<\/nav>/)?.[0] ?? ''
  const settings = overlayHtml.match(/<section class="inline-settings"[\s\S]*?<\/section>/)?.[0] ?? ''

  assert.doesNotMatch(toolbar, /mirror-button/)
  assert.match(settings, /id="overlay-mirror-toggle"/)
})

test('Frame effects expose CSS tuning variables and outside-only recipes', () => {
  assert.match(overlayCss, /--effect-glow-near:/)
  assert.match(overlayCss, /--effect-glow-far:/)
  assert.match(overlayCss, /--effect-blur-radius:/)
  assert.match(overlayCss, /--effect-color:/)
  assert.match(overlayCss, /\.overlay\[data-effect='glow'\] \.camera-effect-layer/)
  assert.match(overlayCss, /\.overlay\[data-effect='blur'\] \.camera-effect-layer/)
  assert.doesNotMatch(overlayCss, /data-effect='edge'/)
})

test('effect colors stay in-app instead of opening a native color dialog', () => {
  assert.match(overlayHtml, /id="overlay-effect-color"[^>]+type="text"/)
  assert.match(overlayHtml, /data-effect-color="#fb923c"/)
  assert.doesNotMatch(overlayHtml, /id="overlay-effect-color"[^>]+type="color"/)
})

test('effect tuning controls are contextual and drive CSS variables', () => {
  assert.match(overlayHtml, /id="overlay-glow-controls"[^>]*hidden/)
  assert.match(overlayHtml, /id="overlay-blur-controls"[^>]*hidden/)
  assert.match(overlaySource, /glowControls\.hidden = state\.frameEffect !== 'glow'/)
  assert.match(overlaySource, /blurControls\.hidden = state\.frameEffect !== 'blur'/)
  assert.match(overlaySource, /--effect-glow-opacity/)
  assert.match(overlaySource, /--effect-blur-radius/)
})

test('the unreachable separate Controller and its privileged bridge stay removed', () => {
  for (const file of ['control.html', 'control.css', 'control.js']) {
    assert.equal(existsSync(join(sourceRoot, file)), false, file)
  }
  assert.doesNotMatch(mainSource, /createControlWindow|controlWindow|controller:show|overlay:center/)
  const bridgeMethods = BRIDGE_CONTRACT.map(({ method }) => method)
  for (const removed of ['onDevicesChanged', 'onCameraError', 'showController', 'centerOverlay']) {
    assert.equal(bridgeMethods.includes(removed), false, removed)
  }
})

test('leaving Full screen hides the compact chrome while the window shrinks', () => {
  const applyFullscreen = overlaySource.match(/function applyFullscreen\(nextFullscreen\) \{[\s\S]*?\n\}/)?.[0] ?? ''

  assert.match(applyFullscreen, /else interaction\.hideChrome\(\)/)
  assert.match(applyFullscreen, /fullscreen \? 'Exit full screen' : 'Enter full screen'/)
  assert.match(overlayHtml, /id="fullscreen-button" aria-label="Enter full screen"/)
})

test('window focus loss clears hover and transient Overlay controls outside onboarding', () => {
  const blurHandler = overlaySource.match(/function handleWindowBlur\(\) \{[\s\S]*?\n\}/)?.[0] ?? ''

  assert.match(blurHandler, /if \(!tour\.isOpen\)/)
  assert.match(blurHandler, /if \(interaction\.controlsOpen\) setControlsOpen\(false\)/)
  assert.match(blurHandler, /if \(interaction\.positioning\) setPositioning\(false\)/)
  assert.match(blurHandler, /interaction\.hideChrome\(\)/)
  assert.match(overlaySource, /window\.addEventListener\('blur', handleWindowBlur\)/)
})

test('live accessibility preferences reach the Overlay, main process, and onboarding', () => {
  assert.match(overlaySource, /matchMedia\('\(prefers-reduced-motion: reduce\)'\)/)
  assert.match(overlaySource, /matchMedia\('\(forced-colors: active\)'\)/)
  assert.match(overlaySource, /matchMedia\('\(prefers-contrast: more\)'\)/)
  assert.match(overlaySource, /dataset\.reducedMotion = String\(preferences\.reducedMotion\)/)
  assert.match(overlaySource, /dataset\.highContrast = String\(preferences\.highContrast\)/)
  assert.match(overlaySource, /tour\.reducedMotionChanged\(preferences\.reducedMotion\)/)
  assert.match(overlaySource, /reportAccessibilityPreferences\(preferences\)/)
  assert.match(overlaySource, /addEventListener\('change', syncAccessibilityPreferences\)/)
  assert.match(
    overlayCss,
    /\.overlay\[data-reduced-motion='true'\] \*[\s\S]*animation:\s*none !important;[\s\S]*transition:\s*none !important;/,
  )
})

test('high contrast preserves boundaries, selection, focus, and status without effect colors', () => {
  const highContrast =
    overlayCss.match(/\.overlay\[data-high-contrast='true'\][\s\S]*?@media \(prefers-reduced-motion: reduce\)/)?.[0] ??
    ''

  assert.match(highContrast, /CanvasText/)
  assert.match(highContrast, /ButtonFace/)
  assert.match(highContrast, /HighlightText/)
  assert.match(highContrast, /\.hover-toolbar button\.selected/)
  assert.match(highContrast, /\.settings-tabs button\[aria-pressed='true'\]/)
  assert.match(highContrast, /\.effect-color-swatches button\[aria-pressed='true'\]::after/)
  assert.match(highContrast, /:focus-visible/)
  assert.match(highContrast, /\.camera-state/)
  assert.match(highContrast, /\.presentation-toast/)
  assert.doesNotMatch(highContrast, /var\(--effect-color\)/)
})

test('the Prompter link is opt-in through the toolbar button and closes with the app', () => {
  assert.match(mainSource, /prompterLink\.setEnabled\(settings\(\)\.prompterLink\)/)
  // A layout Scene from the tray, the cycle shortcut or a numbered shortcut plans on the live display:
  // the Scene session asks main's geometry port for it (test/scene-session.test.js).
  assert.match(mainSource, /geometry: \{\s*sceneContext,/)
  assert.match(mainSource, /click: \(\) => sceneSession\.applyScene\(preset\.id\)/)
  assert.match(mainSource, /\(\) => sceneSession\.cycleScene\(\)/)
  assert.match(mainSource, /\(\) => sceneSession\.applySceneAt\(index\)/)
  // Resizing by hand sets the small size (KG-14) and is saved into the active Scene (ADR 0037).
  assert.match(mainSource, /onResize\(patch\) \{\s*sceneSession\.handResize\(patch\)/)
  // A Prompter link cue places the window itself, so main does not move it to the Scene again.
  assert.match(mainSource, /commit: \(result\) => sceneSession\.commit\(result, \{ placedByCaller: true \}\)/)
  // Every other Scene put on camera moves the window; a corner resize does not rebuild the tray.
  assert.match(mainSource, /if \(result\.appliedScene && !placedByCaller\) overlayGeometry\?\.showScene\(\)/)
  assert.match(mainSource, /if \(!resizing\) setTrayMenu\(\)/)
  assert.match(mainSource, /if \(Object\.hasOwn\(patch, 'prompterLink'\)\) prompterLink\?\.setEnabled\(settings\(\)\.prompterLink\)/)
  assert.match(mainSource, /app\.on\('before-quit', \(\) => \{\n {2}app\.isQuitting = true\n {2}prompterLink\?\.close\(\)/)
})

test('Scene tiles are fitted to the same displays as applying a Scene (TOOLS-295 B2)', () => {
  assert.match(mainSource, /function sceneContext\(\) \{\s*return sceneDisplays\(overlayGeometry\)/)
  assert.match(mainSource, /function previewContext\(\) \{\s*if \(!overlayGeometry\) return undefined\s*return \{\s*\.\.\.sceneDisplays\(overlayGeometry\),/)
})

test('Scene tiles are sent after the window starts moving to the display it is heading to (TOOLS-295 B2)', () => {
  // An applied Scene: the move starts before the broadcast.
  const changed = mainSource.match(/function sceneSessionChanged\([\s\S]*?\n\}/)?.[0] ?? ''
  const move = changed.indexOf('overlayGeometry?.showScene()')
  assert.ok(move >= 0 && move < changed.indexOf('emitState()'))
  // A Prompter request: the control moves the window, then main sends the tiles again.
  assert.match(mainSource, /const thenSendTiles = \(handle\) => \(request\) => \{\s*const answer = handle\(request\)\s*emitState\(\)/)
  assert.match(mainSource, /applyCue: thenSendTiles\(prompterControl\.applyCue\),\s*saveScene: thenSendTiles\(prompterControl\.saveScene\),/)
  // A display plugged in or out: the tiles are sent again for the displays there are now.
  assert.match(mainSource, /screen\.on\(event, \(\) => \{\s*overlayGeometry\?\.ensureOnScreen\(\)\s*emitState\(\)\s*\}\)/)
  // A place the window reached by itself, such as the heal after a move whose display was unplugged.
  assert.match(mainSource, /function compactPlaceReached\(position\) \{\s*sceneSession\.record\(\{ position \}\)\s*emitState\(\)/)
})

test('the toolbar Prompter link button turns the link on and off', () => {
  const toolbar = overlayHtml.match(/<nav class="hover-toolbar"[\s\S]*?<\/nav>/)?.[0] ?? ''
  const buttons = [...toolbar.matchAll(/<button type="button" id="([a-z-]+)"/g)].map((match) => match[1])
  assert.deepEqual(buttons, ['close-button', 'fullscreen-button', 'shape-button', 'position-button', 'prompter-button', 'controls-button'])
  const button = toolbar.match(/<button type="button" id="prompter-button"[^>]*>[\s\S]*?<\/button>/)?.[0] ?? ''
  assert.match(button, /aria-label="Prompter link"/)
  assert.match(button, /aria-pressed="false"/)
  assert.match(button, /aria-describedby="overlay-prompter-status"/)
  assert.match(button, /title="Prompter link: off"/)
  assert.match(button, /<i class="ph ph-scroll" aria-hidden="true"><\/i>/)
  assert.match(button, /<span class="link-dot" aria-hidden="true"><\/span>/)
  assert.match(read('assets/icons.css'), /\.ph-scroll::before\s*\{\s*content:\s*'\\eb7a';/)
  // The button is the only control: it flips the stored `prompterLink` and renders from prompterLinkView.
  const flip = /pendingPrompterLink = toggledPrompterLink\(pendingPrompterLink, state\.prompterLink\)\n {2}camFrame\.updateState\(\{ prompterLink: pendingPrompterLink \}\)/g
  assert.equal(overlaySource.match(flip)?.length, 1)
  assert.match(overlaySource, /const link = prompterLinkView\(state\)/)
  // Its description (the link status, for screen readers) stays in a visually hidden element.
  assert.match(overlayHtml, /<p class="visually-hidden" id="overlay-prompter-status">/)
  assert.match(overlaySource, /prompterStatus\.textContent = link\.status/)
  assert.match(overlaySource, /prompterButton\.setAttribute\('aria-pressed', String\(link\.on\)\)/)
  assert.match(overlaySource, /prompterButton\.dataset\.linkState = link\.state/)
  assert.match(overlayCss, /\.prompter-button\[data-link-state='error'\] \.link-dot\s*\{[^}]*background:\s*#f97316/)
})

test('on/off settings are switches, with a forced-colors fallback and no motion when reduced', () => {
  const switches = overlayHtml.match(/type="checkbox"[^>]*>/g) ?? []
  assert.equal(switches.length, 2)
  for (const item of switches) assert.match(item, /role="switch"/)
  assert.match(overlayCss, /\.inline-toggle input\[role='switch'\]\s*\{[^}]*appearance:\s*none/)
  assert.match(overlayCss, /\.overlay\[data-high-contrast='true'\] \.inline-toggle input\[role='switch'\]:checked\s*\{[^}]*background:\s*Highlight/)
  assert.match(overlayCss, /@media \(prefers-reduced-motion: reduce\)[\s\S]*\.inline-toggle input\[role='switch'\]::before\s*\{\s*animation:\s*none;\s*transition:\s*none/)
  // High contrast: pressed toolbar icons stay visible, and keyboard focus beats the control rule's `outline: 0`.
  assert.match(overlayCss, /\.overlay\[data-high-contrast='true'\] \.hover-toolbar i\s*\{\s*forced-color-adjust:\s*none/)
  assert.match(overlayCss, /\.overlay\.overlay\[data-high-contrast='true'\] :is\(button, input, select, summary\):focus-visible\s*\{[^}]*outline:\s*3px solid CanvasText/)
})

test('a list row clips its overflow, so its Scene button draws the focus ring inside, also in high contrast', () => {
  assert.match(overlayCss, /\.scene-list \.scene-item \{[^}]*overflow: hidden;/)
  assert.match(overlayCss, /\n\.scene-list \.scene-main:focus-visible \{\n {2}outline-offset: -2px;\n\}/)
  assert.match(overlayCss, /\n\.overlay\.overlay\[data-high-contrast='true'\] \.scene-list \.scene-main:focus-visible \{\n {2}outline-offset: -3px;\n\}/)
})

test('Scene tooltips name the action without key reminders', () => {
  assert.doesNotMatch(read('scenes-panel.js'), /title: .*\((Ctrl\+Z|Esc|Del|F2)\)/)
})

test('camera startup leaves Help closed in both overlays', () => {
  assert.doesNotMatch(overlaySource, /tour\.cameraSettled/)
  const native = read('../rust/app/src/overlay.rs')
  assert.doesNotMatch(native, /completed_onboarding_version < 1|Double-click resets|0 resets"/)
  assert.match(native, /TrayCommand::Help => self\.show_guide/)
})
