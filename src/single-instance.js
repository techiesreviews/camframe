// One CamFrame at a time (ADR 0050). The first copy keeps running; a second one only asks it to show
// itself, then ends.

/**
 * Take the place of the running CamFrame. False when another copy has it: this copy must do nothing
 * more. `showRunning` runs here each time someone starts CamFrame again. A start that comes before
 * `ready()` is kept until then, because there is no window to show yet.
 *
 * macOS starts no second copy from Finder, Launchpad, Spotlight or the Dock: it sends the running one
 * `activate`. It also sends that on the first launch, so one before `ready()` is not a second start.
 */
export function createSingleInstance({ app, showRunning }) {
  const first = app.requestSingleInstanceLock()
  let isReady = false
  let isWanted = false

  if (first) {
    app.on('second-instance', () => {
      if (isReady) showRunning()
      else isWanted = true
    })
    app.on('activate', () => {
      if (isReady) showRunning()
    })
  } else {
    // exit() and not quit(): once Electron is ready, quit() runs the before-quit save. This copy has
    // loaded no Preferences, so it would save the defaults over the real ones.
    app.exit(0)
  }

  return {
    first,
    ready() {
      isReady = true
      if (isWanted) showRunning()
      isWanted = false
    },
  }
}
