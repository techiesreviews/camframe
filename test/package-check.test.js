import test from 'node:test'
import assert from 'node:assert/strict'
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createPackage } from '@electron/asar'
import { checkBuild, executableArch, report } from '../scripts/package-check.mjs'

const PE = { x64: 0x8664, arm64: 0xaa64 }
const MACH_O = { x64: 0x01000007, arm64: 0x0100000c }

function windowsProgram(arch) {
  const bytes = Buffer.alloc(0x100)
  bytes.write('MZ', 0, 'latin1')
  bytes.writeUInt32LE(0x80, 0x3c)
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
  } else {
    const contents = join(dist, 'mac', 'CamFrame.app', 'Contents')
    write(join(contents, 'MacOS/CamFrame'), macProgram(arch))
    write(join(contents, 'Frameworks/Electron Framework.framework/Versions/A/Resources/en.lproj/locale.pak'), '')
    mkdirSync(join(contents, 'Resources'))
    await createPackage(tree, join(contents, 'Resources/app.asar'))
    write(join(dist, `CamFrame-1.2.3-macOS-${arch}.dmg`), 'dmg')
  }
  after(dist)
  return root
}

for (const platform of ['win', 'mac']) {
  test(`a ${platform} package of the current source passes and lists its downloads`, async (t) => {
    const result = await checkBuild({ root: await build(t, { platform }), arch: 'x64' })
    assert.deepEqual(result.problems, [])
    assert.equal(result.downloads.length, 1)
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
    'CamFrame-Setup-1.2.3-Windows-arm64.exe does not say 1.2.3 and x64'
  ])
})

test('a build without downloads or without one unpacked app fails', async (t) => {
  const root = await build(t, {
    after: (dist) => {
      rmSync(join(dist, 'win-unpacked'), { recursive: true })
      rmSync(join(dist, 'CamFrame-Setup-1.2.3-Windows-x64.exe'))
    }
  })
  assert.deepEqual((await checkBuild({ root, arch: 'x64' })).problems, ['dist has 0 unpacked apps, expected 1', 'dist has no downloads'])
})

test('a file that is no Windows or Mac program has an unknown processor', () => {
  assert.equal(executableArch(Buffer.from('#!/bin/sh\n')), 'unknown')
})
