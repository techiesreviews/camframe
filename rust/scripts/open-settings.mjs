// A slow runner can lose the first click while the Overlay is still settling, so click again.
// The button also closes Inline settings, so click only while they are hidden.
export async function openSettings(page, tabButton) {
  for (let attempt = 1; attempt <= 5; attempt++) {
    if (!await page.locator('#inline-settings').isVisible()) {
      await page.locator('#camera-surface').hover({ force: true })
      await page.locator('#controls-button').click({ force: true })
    }
    const opened = await tabButton.waitFor({ state: 'visible', timeout: 3_000 }).then(() => true, error => {
      if (error.name !== 'TimeoutError') throw error
      return false
    })
    if (opened) return
    console.log(`parity: Inline settings not ready after try ${attempt}`)
  }
  throw new Error('Inline settings did not open after 5 tries')
}
