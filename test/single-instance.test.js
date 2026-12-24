import assert from 'node:assert/strict'
import { EventEmitter } from 'node:events'
import test from 'node:test'
import { createSingleInstance } from '../src/single-instance.js'

function fakeApp({ lock }) {
  const app = new EventEmitter()
  app.calls = []
  app.requestSingleInstanceLock = () => lock
  app.exit = (code) => app.calls.push(`exit ${code}`)
  app.quit = () => app.calls.push('quit')
  return app
}

test('the first copy runs on, and shows itself each time CamFrame is started again', () => {
  const app = fakeApp({ lock: true })
  let shown = 0
  const instance = createSingleInstance({ app, showRunning: () => { shown += 1 } })
  assert.equal(instance.first, true)
  instance.ready()
  assert.equal(shown, 0)
  app.emit('second-instance')
  app.emit('second-instance')
  assert.equal(shown, 2)
  assert.deepEqual(app.calls, [])
})

test('a start before the window exists shows it once, when it does', () => {
  const app = fakeApp({ lock: true })
  let shown = 0
  const instance = createSingleInstance({ app, showRunning: () => { shown += 1 } })
  app.emit('second-instance')
  app.emit('second-instance')
  assert.equal(shown, 0)
  instance.ready()
  assert.equal(shown, 1)
})

test('on a Mac, opening the running CamFrame shows it; the activate of the first launch does not', () => {
  const app = fakeApp({ lock: true })
  let shown = 0
  const instance = createSingleInstance({ app, showRunning: () => { shown += 1 } })
  app.emit('activate')
  instance.ready()
  assert.equal(shown, 0)
  app.emit('activate')
  assert.equal(shown, 1)
})

test('a second copy ends without the quit that saves Preferences, and never shows itself', () => {
  const app = fakeApp({ lock: false })
  const instance = createSingleInstance({ app, showRunning: () => assert.fail('the second copy must not show') })
  assert.equal(instance.first, false)
  assert.deepEqual(app.calls, ['exit 0'])
  assert.equal(app.listenerCount('second-instance'), 0)
  assert.equal(app.listenerCount('activate'), 0)
})
