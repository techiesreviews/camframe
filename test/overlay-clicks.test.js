import test from 'node:test'
import assert from 'node:assert/strict'
import { openFullscreen, openSettings } from '../rust/scripts/overlay-clicks.mjs'

// A stand-in page: the first `lost` clicks do nothing, and the open panel answers only after `slow` waits.
function overlay({ lost = 0, slow = 0 }) {
  const state = { clicks: 0, open: false }
  const waitFor = async () => {
    if (state.open && slow-- <= 0) return
    throw Object.assign(new Error('late'), { name: 'TimeoutError' })
  }
  const page = {
    locator: () => ({
      hover: async () => {},
      isVisible: async () => state.open,
      waitFor,
      click: async () => {
        state.clicks++
        if (state.clicks > lost) state.open = !state.open
      }
    })
  }
  return { state, page, tab: { waitFor } }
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

test('a lost click on the full screen button is sent again, a slow one is not', async () => {
  const lost = overlay({ lost: 1 })
  await openFullscreen(lost.page)
  assert.deepEqual(lost.state, { clicks: 2, open: true })
  const slow = overlay({ slow: 2 })
  await openFullscreen(slow.page)
  assert.deepEqual(slow.state, { clicks: 1, open: true })
})
