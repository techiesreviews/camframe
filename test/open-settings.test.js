import test from 'node:test'
import assert from 'node:assert/strict'
import { openSettings } from '../rust/scripts/open-settings.mjs'

// A stand-in page: `lost` clicks do nothing, and the tab shows `slow` waits after the panel opens.
function overlay({ lost = 0, slow = 0 }) {
  const state = { clicks: 0, open: false }
  const page = {
    locator: (selector) => ({
      hover: async () => {},
      isVisible: async () => selector === '#inline-settings' && state.open,
      click: async () => {
        state.clicks++
        if (state.clicks > lost) state.open = !state.open
      }
    })
  }
  const tab = {
    waitFor: async () => {
      if (state.open && slow-- <= 0) return
      throw Object.assign(new Error('late'), { name: 'TimeoutError' })
    }
  }
  return { state, page, tab }
}

test('a lost click on the settings button is sent again', async () => {
  const { state, page, tab } = overlay({ lost: 1 })
  await openSettings(page, tab)
  assert.deepEqual(state, { clicks: 2, open: true })
})

test('settings that open slowly are not clicked closed again', async () => {
  const { state, page, tab } = overlay({ slow: 2 })
  await openSettings(page, tab)
  assert.deepEqual(state, { clicks: 1, open: true })
})

test('settings that never open stop after five clicks', async () => {
  const { state, page, tab } = overlay({ lost: 9 })
  await assert.rejects(openSettings(page, tab), /did not open after 5 tries/)
  assert.equal(state.clicks, 5)
})
