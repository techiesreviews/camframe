import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')
const script = join(root, 'rust/scripts/verify-macos-retry.sh')
const late = 'Full screen reuses a scaled Compact scene instead of repainting the toolbar and camera'
const skip = process.platform === 'win32' && 'the script only runs on Macs'

// Each entry is one try of a stand-in check: the failures it prints, none for a pass.
function run(t, tries, failCode = 1) {
  const dir = mkdtempSync(join(tmpdir(), 'verify-retry-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  tries.forEach((failures, index) => {
    const lines = failures.length
      ? ['macOS see-through / shape-switch verification FAILED:', ...failures.map((text) => `  - ${text}`), '--- app output ---', '  - app noise']
      : ['ALL PASSED']
    writeFileSync(join(dir, `try${index + 1}`), `${lines.join('\n')}\n`)
  })
  const check = join(dir, 'check')
  writeFileSync(check, `#!/usr/bin/env bash
n=$(($(cat "${dir}/count" 2>/dev/null || echo 0) + 1)); echo $n > "${dir}/count"
mkdir -p "$4"; echo $n > "$4/picture"
cat "${dir}/try$n" >&2
if grep -q FAILED "${dir}/try$n"; then exit ${failCode}; fi
`, { mode: 0o755 })
  const out = join(dir, 'out')
  const result = spawnSync('bash', [script, check, 'app', out], { encoding: 'utf8' })
  return {
    status: result.status,
    count: Number(readFileSync(join(dir, 'count'), 'utf8')),
    warnings: result.stdout.split('\n').filter((line) => line.startsWith('::warning')).length,
    picture: readFileSync(join(out, 'picture'), 'utf8').trim(),
    kept: [1, 2, 3].filter((n) => existsSync(join(out, `late-toolbar-${n}`, 'picture')))
  }
}

test('a passing Mac check runs once', { skip }, (t) => {
  assert.deepEqual(run(t, [[]]), { status: 0, count: 1, warnings: 0, picture: '1', kept: [] })
})

test('a late toolbar alone is tried again, with a warning and its pictures kept', { skip }, (t) => {
  assert.deepEqual(run(t, [[late, late], []]), { status: 0, count: 2, warnings: 1, picture: '2', kept: [1] })
})

test('a toolbar that is late three times fails the job', { skip }, (t) => {
  assert.deepEqual(run(t, [[late], [late], [late]]), { status: 1, count: 3, warnings: 3, picture: '3', kept: [1, 2] })
})

test('any other failure fails at once, also next to a late toolbar', { skip }, (t) => {
  assert.equal(run(t, [['Escape did not restore compact bounds']]).count, 1)
  const both = run(t, [[late, 'Escape did not restore compact bounds']])
  assert.deepEqual([both.status, both.count], [1, 1])
  const crash = run(t, [[late]], 2)
  assert.deepEqual([crash.status, crash.count, crash.warnings], [2, 1, 0])
})

test('the wording the retry looks for is the one the Mac check prints, and both checks use the retry', () => {
  const swift = readFileSync(join(root, 'rust/scripts/verify-macos.swift'), 'utf8')
  for (const text of [`"${late}"`, 'verification FAILED:")', '"  - \\(', '"--- app output ---']) assert.ok(swift.includes(text), text)
  assert.ok(readFileSync(script, 'utf8').includes(`'  - ${late}'`))
  const workflow = readFileSync(join(root, '.github/workflows/rust-macos.yml'), 'utf8')
  assert.equal(workflow.match(/bash rust\/scripts\/verify-macos-retry\.sh \.\/verify-macos /g)?.length, 2)
  assert.doesNotMatch(workflow, /\.\/verify-macos --exe/)
})
