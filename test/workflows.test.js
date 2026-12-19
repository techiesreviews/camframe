import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

// The GitHub checks run the unit tests on every pull request and on pushes to dev, with no secrets and nothing published.

const workflow = (name) =>
  readFileSync(join(import.meta.dirname, '..', '.github', 'workflows', name), 'utf8').replace(/\r\n/g, '\n')
const checks = workflow('checks.yml')
const devTestBuild = workflow('dev-test-build.yml')

test('checks.yml runs npm test on pull requests and on pushes to dev', () => {
  assert.match(checks, /^on:\n {2}push:\n {4}branches: \[dev\]\n {2}pull_request:\n/m)
  assert.ok(checks.split('\n').some((line) => line.trim() === '- run: npm test'))
})

test('checks.yml has a read-only token, no secrets and no build or publish step', () => {
  assert.match(checks, /^permissions:\n {2}contents: read$/m)
  assert.doesNotMatch(checks, /secrets\.|contents: write|electron-builder|npm run (dist|pack)|gh release/)
})

test('dev-test-build.yml builds every push to dev and can publish nothing', () => {
  assert.match(devTestBuild, /^ {2}push:\n {4}branches: \[dev\]\n/m)
  assert.match(devTestBuild, /^permissions:\n {2}contents: read$/m)
  assert.match(devTestBuild, /^concurrency:\n {2}group: dev-test-build-\$\{\{ github\.ref \}\}\n {2}cancel-in-progress: true$/m, 'the newest merge wins')
  assert.doesNotMatch(devTestBuild, /secrets[.:]|: write|gh release|tags:/)
})

test('dev-test-build.yml links every build it uploads, and nothing else', () => {
  const platforms = [...devTestBuild.matchAll(/^ {10}- platform: (\S+)$/gm)].map((match) => match[1])
  const uploaded = ['dev-test-build.yml', 'rust-windows.yml', 'rust-macos.yml']
    .flatMap((name) => [...workflow(name).matchAll(/^ {10}name: (\S.*)$/gm)].map((match) => match[1]))
    .flatMap((name) => (name.includes('${{ matrix.platform }}') ? platforms.map((platform) => name.replace('${{ matrix.platform }}', platform)) : [name]))
    .flatMap((name) => (name.includes('${{ matrix.arch }}') ? ['arm64', 'x64'].map((arch) => name.replace('${{ matrix.arch }}', arch)) : [name]))
  const linked = [...devTestBuild.matchAll(/^ {12}link (\S+) '/gm)].map((match) => match[1])
  const builds = uploaded.filter((name) => !/parity|verification/.test(name))
  assert.deepEqual(linked.toSorted(), builds.toSorted())
})

test('dev-test-build.yml builds the Electron app with the commands build-desktop.yml uses', () => {
  const commands = (text) => [...text.matchAll(/^ +command: (.+)$/gm)].map((match) => match[1])
  assert.equal(commands(devTestBuild).length, 3)
  assert.deepEqual(commands(devTestBuild), commands(workflow('build-desktop.yml')))
})

test('the download list links the builds that worked and names the ones that did not', { skip: process.platform === 'win32' }, (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'downloads-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  writeFileSync(join(dir, 'gh'), "#!/bin/sh\nprintf 'camframe-parity-windows\\t1\\ncamframe-windows-x64\\t42\\n'\n", { mode: 0o755 })
  const script = devTestBuild.split('Write the download links on the run page')[1].split('run: |\n')[1].replace(/^ {10}/gm, '')
  const result = spawnSync('bash', ['-e', '-c', script], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, RUN_PAGE: 'https://run', GITHUB_STEP_SUMMARY: join(dir, 'summary') }
  })
  assert.equal(result.status, 0, result.stderr)
  const summary = readFileSync(join(dir, 'summary'), 'utf8')
  assert.match(summary, /^- \[CamFrame for Windows\]\(https:\/\/run\/artifacts\/42\)$/m)
  assert.equal(summary.match(/not built, see the failed job/g).length, 5)
})

test('every Electron build is checked against the source before its downloads are uploaded', () => {
  for (const name of ['dev-test-build.yml', 'build-desktop.yml']) {
    const steps = workflow(name)
    const order = ['run: ${{ matrix.command }}', 'run: node scripts/package-check.mjs ${{ matrix.arch }}', 'name: camframe-${{ matrix.platform }}'].map((line) => steps.indexOf(line))
    assert.ok(order[0] > 0 && order[0] < order[1] && order[1] < order[2], name)
    const builds = [...steps.matchAll(/- platform: (\S+)\n +arch: (\S+)\n +os: .*\n +command: .* --(\S+)$/gm)]
    assert.equal(builds.length, 3, name)
    for (const [, platform, arch, flag] of builds) assert.ok(platform.endsWith(`-${arch}`) && arch === flag, `${name} ${platform}`)
  }
})
