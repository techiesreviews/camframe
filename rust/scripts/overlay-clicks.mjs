// A slow runner can lose a click while the Overlay is still settling, so click again, at most five times.
// Both buttons also undo what they did, so click only while the result is not there yet.
async function clickUntil({ what, page, button, done, arrived }) {
  for (let attempt = 1; attempt <= 5; attempt++) {
    if (!await done()) {
      await page.locator('#camera-surface').hover({ force: true })
      await page.locator(button).click({ force: true })
    }
    const ready = await arrived({ timeout: 3_000 }).then(() => true, error => {
      if (error.name !== 'TimeoutError') throw error
      return false
    })
    if (ready) return
    console.log(`parity: ${what} not ready after try ${attempt}`)
  }
  throw new Error(`${what} did not open after 5 tries`)
}

export const openSettings = (page, tabButton) => clickUntil({
  what: 'Inline settings',
  page,
  button: '#controls-button',
  done: () => page.locator('#inline-settings').isVisible(),
  arrived: options => tabButton.waitFor({ state: 'visible', ...options })
})

export const openFullscreen = page => clickUntil({
  what: 'Full screen',
  page,
  button: '#fullscreen-button',
  done: () => page.locator('#overlay[data-fullscreen="true"]').isVisible(),
  arrived: options => page.locator('#overlay[data-fullscreen="true"]').waitFor({ state: 'visible', ...options })
})
