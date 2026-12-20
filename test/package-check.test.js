import test from 'node:test'
import assert from 'node:assert/strict'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { createPackage } from '@electron/asar'
import { checkBuild, executableArch, report } from '../scripts/package-check-lib.mjs'

const PE = { x64: 0x8664, arm64: 0xaa64 }
const MACH_O = { x64: 0x01000007, arm64: 0x0100000c }

function windowsProgram(arch) {
  const bytes = Buffer.alloc(0x100)
  bytes.write('MZ', 0, 'latin1')
  bytes.writeUInt32LE(0x80, 0x3c)
  bytes.write('PE', 0x80, 'latin1')
  bytes.writeUInt16LE(PE[arch], 0x84)
  return bytes
}

function macProgram(arch) {
  const bytes = Buffer.alloc(32)
  bytes.writeUInt32LE(0xfeedfacf, 0)
  bytes.writeUInt32LE(MACH_O[arch], 4)
  return bytes
}

function write(path, content) {
  mkdirSync(join(path, '..'), { recursive: true })
  writeFileSync(path, content)
}

// A small source tree with a finished build beside it; `change` edits the copy that gets packed.
async function build(t, { platform = 'win', arch = 'x64', change = () => {}, after = () => {} } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'camframe-package-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  write(join(root, 'package.json'), JSON.stringify({ name: 'camframe', version: '1.2.3', type: 'module', main: 'src/main.js', scripts: {} }))
  write(join(root, 'src/main.js'), 'start()\n')
  write(join(root, 'src/assets/icons.css'), '.icon {}\n')
  const tree = join(root, 'tree')
  cpSync(join(root, 'src'), join(tree, 'src'), { recursive: true })
  write(join(tree, 'package.json'), JSON.stringify({ name: 'camframe', version: '1.2.3', type: 'module', main: 'src/main.js' }))
  change(tree)
  const dist = join(root, 'dist')
  if (platform === 'win') {
    const app = join(dist, 'win-unpacked')
    write(join(app, 'CamFrame.exe'), windowsProgram(arch))
    write(join(app, 'locales/en-US.pak'), '')
    mkdirSync(join(app, 'resources'))
    await createPackage(tree, join(app, 'resources/app.asar'))
    write(join(dist, `CamFrame-Setup-1.2.3-Windows-${arch}.exe`), 'setup')
    write(join(dist, `CamFrame-Portable-1.2.3-Windows-${arch}.exe`), 'portable')
  } else {
    const contents = join(dist, 'mac', 'CamFrame.app', 'Contents')
    write(join(contents, 'MacOS/CamFrame'), macProgram(arch))
    write(join(contents, 'Frameworks/Electron Framework.framework/Versions/A/Resources/en.lproj/locale.pak'), '')
    mkdirSync(join(contents, 'Resources'))
    await createPackage(tree, join(contents, 'Resources/app.asar'))
    write(join(dist, `CamFrame-1.2.3-macOS-${arch}.dmg`), 'dmg')
    write(join(dist, `CamFrame-1.2.3-macOS-${arch}.zip`), 'zip')
  }
  after(dist)
  return root
}

for (const platform of ['win', 'mac']) {
  test(`a ${platform} package of the current source passes and lists its downloads`, async (t) => {
    const result = await checkBuild({ root: await build(t, { platform }), arch: 'x64' })
    assert.deepEqual(result.problems, [])
    assert.equal(result.downloads.length, 2)
    assert.match(report(result), /\| CamFrame-\S+-x64\.(exe|dmg) \| \d+ \| `[0-9a-f]{64}` \|/)
  })
}

test('a changed, missing or extra file in the package is named', async (t) => {
  const root = await build(t, {
    change: (tree) => {
      write(join(tree, 'src/main.js'), 'old()\n')
      rmSync(join(tree, 'src/assets/icons.css'))
      write(join(tree, 'notes.txt'), 'private')
    }
  })
  const { problems } = await checkBuild({ root, arch: 'x64' })
  assert.deepEqual(problems.sort(), [
    'notes.txt is in the package but not in the source',
    'src/assets/icons.css is missing from the package',
    'src/main.js differs from the source'
  ])
})

test('an old version, another processor and extra languages are named', async (t) => {
  const root = await build(t, {
    arch: 'arm64',
    change: (tree) => write(join(tree, 'package.json'), JSON.stringify({ name: 'camframe', version: '1.2.2', type: 'module', main: 'src/main.js' })),
    after: (dist) => write(join(dist, 'win-unpacked/locales/nl.pak'), '')
  })
  const { problems } = await checkBuild({ root, arch: 'x64' })
  assert.deepEqual(problems, [
    'package.json version is 1.2.2, the source says 1.2.3',
    'the program is built for arm64, not x64',
    'languages are en-US.pak, nl.pak, expected en-US.pak',
    'the download CamFrame-Setup-1.2.3-Windows-x64.exe is missing',
    'the download CamFrame-Portable-1.2.3-Windows-x64.exe is missing',
    'CamFrame-Portable-1.2.3-Windows-arm64.exe is not a download of 1.2.3 for x64',
    'CamFrame-Setup-1.2.3-Windows-arm64.exe is not a download of 1.2.3 for x64'
  ])
})

test('a Mac program for the other processor and a missing download are named', async (t) => {
  const root = await build(t, { platform: 'mac', arch: 'arm64', after: (dist) => rmSync(join(dist, 'CamFrame-1.2.3-macOS-arm64.zip')) })
  assert.deepEqual((await checkBuild({ root, arch: 'arm64' })).problems, ['the download CamFrame-1.2.3-macOS-arm64.zip is missing'])
  assert.ok((await checkBuild({ root, arch: 'x64' })).problems.includes('the program is built for arm64, not x64'))
})

test('a build without exactly one unpacked app fails', async (t) => {
  const none = await build(t, { after: (dist) => rmSync(join(dist, 'win-unpacked'), { recursive: true }) })
  assert.deepEqual((await checkBuild({ root: none, arch: 'x64' })).problems, ['dist has 0 unpacked apps, expected 1'])
  const two = await build(t, { after: (dist) => cpSync(join(dist, 'win-unpacked'), join(dist, 'win-arm64-unpacked'), { recursive: true }) })
  assert.deepEqual((await checkBuild({ root: two, arch: 'x64' })).problems, ['dist has 2 unpacked apps, expected 1'])
})

test('the command passes a good build, fails a wrong one and asks for a processor', async (t) => {
  const root = await build(t)
  cpSync(join(import.meta.dirname, '../scripts'), join(root, 'scripts'), { recursive: true })
  symlinkSync(join(import.meta.dirname, '../node_modules'), join(root, 'node_modules'), 'junction')
  const env = { ...process.env, GITHUB_STEP_SUMMARY: join(root, 'summary.md') }
  const run = (...args) => spawnSync(process.execPath, [join(root, 'scripts/package-check.mjs'), ...args], { encoding: 'utf8', env })
  const good = run('x64')
  assert.equal(good.status, 0, good.stderr)
  assert.match(good.stdout, /holds exactly the source/)
  const wrong = run('arm64')
  assert.equal(wrong.status, 1, wrong.stderr)
  assert.match(wrong.stdout, /- the program is built for x64, not arm64/)
  const summary = readFileSync(env.GITHUB_STEP_SUMMARY, 'utf8')
  assert.match(summary, /holds exactly the source/)
  assert.match(summary, /does not match the source/)
  assert.equal(run().status, 2)
})

test('a file that is no complete Windows or Mac program has an unknown processor', () => {
  for (const bytes of [Buffer.alloc(0), Buffer.from('#!/bin/sh\n'), Buffer.from('MZ'), windowsProgram('x64').subarray(0, 0x82), macProgram('x64').subarray(0, 6)]) {
    assert.equal(executableArch(bytes), 'unknown')
  }
})

test('a full-length file without the Windows program signature has an unknown processor', () => {
  const bytes = windowsProgram('x64')
  bytes.write('XX', 0x80, 'latin1')
  assert.equal(executableArch(bytes), 'unknown')
})
