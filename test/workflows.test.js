import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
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
