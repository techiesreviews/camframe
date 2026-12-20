import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')

// Stand-ins for hdiutil and sleep: the first `failures` creates fail with `reason`.
function run(t, failures, reason, verifyStatus = 0) {
  const dir = mkdtempSync(join(tmpdir(), 'make-dmg-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  writeFileSync(join(dir, 'sleep'), '#!/bin/sh\n', { mode: 0o755 })
  writeFileSync(join(dir, 'hdiutil'), `#!/bin/sh
echo "$1" >> '${dir}/calls'
if [ "$1" = verify ]; then exit ${verifyStatus}; fi
if [ "$(grep -c create '${dir}/calls')" -le ${failures} ]; then echo 'hdiutil: create failed - ${reason}' >&2; exit 1; fi
`, { mode: 0o755 })
  const result = spawnSync('bash', [join(root, 'rust/scripts/make-dmg.sh'), 'CamFrame', 'folder', 'out.dmg'], {
    encoding: 'utf8',
    env: { ...process.env, PATH: `${dir}:${process.env.PATH}` }
  })
  return { status: result.status, out: result.stdout, calls: readFileSync(join(dir, 'calls'), 'utf8').trim().split('\n').join(' ') }
}

const options = { skip: process.platform === 'win32' }

test('a busy disk image is made again, with a warning, and then verified', options, (t) => {
  const result = run(t, 2, 'Resource busy')
  assert.equal(result.status, 0)
  assert.equal(result.calls, 'create create create verify')
  assert.equal(result.out.match(/::warning/g).length, 2)
})

test('a disk image that stays busy fails after three tries', options, (t) => {
  const result = run(t, 9, 'Resource busy')
  assert.equal(result.status, 1)
  assert.equal(result.calls, 'create create create')
})

test('any other disk image failure fails at once', options, (t) => {
  const result = run(t, 9, 'No space left on device')
  assert.equal(result.status, 1)
  assert.equal(result.calls, 'create')
})

test('a disk image that does not verify fails', options, (t) => {
  assert.equal(run(t, 0, '', 1).status, 1)
})

test('the Mac workflow makes its disk image with this script', () => {
  const workflow = readFileSync(join(root, '.github/workflows/rust-macos.yml'), 'utf8')
  assert.match(workflow, /bash rust\/scripts\/make-dmg\.sh "CamFrame Rust beta" dist\/dmg /)
  assert.doesNotMatch(workflow, /hdiutil/)
})
