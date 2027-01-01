import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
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

test('dev-test-build.yml offers a test build for every push to dev and can publish nothing', () => {
  assert.match(devTestBuild, /^ {2}push:\n {4}branches: \[dev\]\n/m)
  assert.match(devTestBuild, /^permissions:\n {2}contents: read$/m)
  assert.match(devTestBuild, /^concurrency:\n {2}group: dev-test-build-\$\{\{ github\.ref \}\}\n {2}cancel-in-progress: true$/m, 'the newest merge wins')
  assert.doesNotMatch(devTestBuild, /secrets[.:]|: write|gh release|tags:/)
})

test('dev-test-build.yml links every build it uploads, and nothing else', () => {
  const uploaded = ['rust-windows.yml', 'rust-macos.yml']
    .flatMap((name) => [...workflow(name).matchAll(/^ {10}name: (\S.*)$/gm)].map((match) => match[1]))
    .flatMap((name) => (name.includes('${{ matrix.arch }}') ? ['arm64', 'x64'].map((arch) => name.replace('${{ matrix.arch }}', arch)) : [name]))
  const linked = [...devTestBuild.matchAll(/^ {12}link (\S+) '/gm)].map((match) => match[1])
  const builds = uploaded.filter((name) => !/parity|verification/.test(name))
  assert.deepEqual(linked.toSorted(), builds.toSorted())
})

test('dev builds only the two Rust workflows and lists their downloads', () => {
  assert.deepEqual([...devTestBuild.split('jobs:\n')[1].matchAll(/^  ([\w-]+):$/gm)].map((m) => m[1]), ['source', 'prepare-bash', 'rust-windows', 'rust-macos', 'downloads'])
  for (const os of ['windows', 'macos']) assert.ok(devTestBuild.includes(`uses: ./.github/workflows/rust-${os}.yml`))
  assert.match(devTestBuild, /^    needs: \[source, rust-windows, rust-macos\]$/m)
  assert.doesNotMatch(devTestBuild, /npm(?:.cmd)? run dist|package-check|matrix.command/)
})

const downloadList = (t, artifacts) => {
  const dir = mkdtempSync(join(tmpdir(), 'downloads-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  writeFileSync(join(dir, 'gh'), `#!/bin/sh\nprintf '${artifacts.map((name, index) => `${name}\\t${index + 1}\\n`).join('')}'\n`, { mode: 0o755 })
  const script = devTestBuild.split('Write the download links on the run page')[1].split('run: |\n')[1].replace(/^ {10}/gm, '')
  const result = spawnSync('bash', ['-e', '-c', script], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, RUN_PAGE: 'https://run', GITHUB_STEP_SUMMARY: join(dir, 'summary') }
  })
  assert.equal(result.status, 0, result.stderr)
  const summary = readFileSync(join(dir, 'summary'), 'utf8')
  return { summary, links: summary.split('\n').filter((line) => line.startsWith('- ')) }
}

test('a test build has the time in its file names and a release keeps its own names', { skip: process.platform === 'win32' }, (t) => {
  const steps = ['rust-windows.yml', 'rust-macos.yml'].map((name) => {
    const step = workflow(name).match(/ {6}- name: Name the test files\n([\s\S]*?)\n\n( {6}- name: Upload the \w+ build)\n/)
    assert.ok(step, `${name} names the files just before the upload`)
    assert.match(step[1], /^ {8}if: github\.ref_type != 'tag'$/m)
    return step[1].split('run: |\n')[1].replace(/^ {10}/gm, '')
  })
  assert.equal(steps[0], steps[1])
  const dir = mkdtempSync(join(tmpdir(), 'names-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  mkdirSync(join(dir, 'dist'))
  for (const name of ['CamFrame-Rust-Portable-1.0.0-Windows-x64.exe', 'CamFrame-Rust-Setup-1.0.0-Windows-x64.exe', 'README.txt']) writeFileSync(join(dir, 'dist', name), '')
  const result = spawnSync('bash', ['-e', '-c', steps[0]], { cwd: dir, encoding: 'utf8' })
  assert.equal(result.status, 0, result.stderr)
  const names = readdirSync(join(dir, 'dist')).map((name) => name.replace(/^Test-\d{4}-\d\d-\d\d-\d{4}-/, 'Test-TIME-'))
  assert.deepEqual(names.toSorted(), ['README.txt', 'Test-TIME-CamFrame-Rust-Portable-1.0.0-Windows-x64.exe', 'Test-TIME-CamFrame-Rust-Setup-1.0.0-Windows-x64.exe'])
  assert.doesNotMatch(workflow('rust-windows.yml'), /dist\/camframe-rust\.exe/, 'the same program is not uploaded twice under an old name')
})

test('the download list shows only available Rust downloads and says when one is missing', { skip: process.platform === 'win32' }, (t) => {
  const { summary, links } = downloadList(t, ['camframe-parity-windows', 'camframe-windows-x64', 'camframe-rust-windows-x64'])
  assert.deepEqual(links, ['- [CamFrame for Windows](https://run/artifacts/3)'])
  assert.match(summary, /^Some downloads were not built\. See the failed jobs\.$/m)
  const none = downloadList(t, [])
  assert.deepEqual(none.links, [])
  assert.match(none.summary, /not built/)
  const all = downloadList(t, ['camframe-rust-windows-x64', 'camframe-rust-macos-arm64-beta', 'camframe-rust-macos-x64-beta'])
  assert.equal(all.links.length, 3)
  assert.doesNotMatch(all.summary, /not built/)
})

test('every Electron build is checked against the source before its downloads are uploaded', () => {
  const name = 'build-desktop.yml'
  const steps = workflow(name)
  const order = ['run: ${{ matrix.command }}', 'run: node scripts/package-check.mjs ${{ matrix.arch }}', 'name: camframe-${{ matrix.platform }}'].map((line) => steps.indexOf(line))
  assert.ok(order[0] > 0 && order[0] < order[1] && order[1] < order[2], name)
  const builds = [...steps.matchAll(/- platform: (\S+)\n +arch: (\S+)\n +os: .*\n +command: .* --(\S+)$/gm)]
  assert.equal(builds.length, 3, name)
  for (const [, platform, arch, flag] of builds) assert.ok(platform.endsWith(`-${arch}`) && arch === flag, `${name} ${platform}`)
})

test('Intel reuses a checked Bash only for the matching image, version and build script', { skip: process.platform === 'win32' }, (t) => {
  const mac = workflow('../scripts/intel-bash/action.yml')
  assert.match(workflow('rust-macos.yml'), /if: matrix.arch == 'x64'\n        uses: \.\/\.github\/scripts\/intel-bash/)
  const prepare = devTestBuild.split('  prepare-bash:\n')[1].split('\n\n')[0]
  assert.match(prepare, /if: needs.source.outputs.prepare == 'true'/)
  assert.match(prepare, /uses: \.\/\.github\/scripts\/intel-bash/)
  assert.match(mac, /key: bash-x64-\$\{\{ steps\.bash\.outputs\.image \}\}-\$\{\{ steps\.bash\.outputs\.version \}\}-\$\{\{ hashFiles\('\.github\/scripts\/intel-bash\.sh'\) \}\}/)
  assert.match(mac, /image=\$ImageOS-\$ImageVersion/)
  assert.match(mac, /run: \/bin\/bash \.github\/scripts\/intel-bash\.sh "\$BASH_RELEASE"/)
  const dir = mkdtempSync(join(tmpdir(), 'intel-shell-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const script = join(import.meta.dirname, '..', '.github/scripts/intel-bash.sh')
  // Only the source and build tools are fakes. The cache uses a real shell and checksum.
  writeFileSync(join(dir, 'brew'), `#!/bin/bash
set -eu
[[ "$1" == unpack && "$2" == --patch && "$3" == --destdir=* && "$4" == bash ]]
src="\${3#--destdir=}/bash-$EXPECTED"
mkdir -p "$src"
echo unpack >> "$RUNNER_TEMP/builds"
printf '#!/bin/sh\\nexit 0\\n' > "$src/configure"
chmod +x "$src/configure"
`, { mode: 0o755 })
  writeFileSync(join(dir, 'make'), '#!/bin/sh\ncp /bin/bash bash\n', { mode: 0o755 })
  const version = spawnSync('/bin/bash', ['-c', 'echo "${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}.${BASH_VERSINFO[2]}"'], { encoding: 'utf8' }).stdout.trim()
  const run = (wanted = version) => spawnSync('/bin/bash', [script, wanted], {
    cwd: dir, encoding: 'utf8', env: { ...process.env, RUNNER_TEMP: dir, TMPDIR: dir, EXPECTED: wanted,
      GITHUB_PATH: join(dir, 'path'), PATH: `${dir}:${process.env.PATH}` }
  })
  const builds = () => readFileSync(join(dir, 'builds'), 'utf8').trim().split('\n').length
  for (let i = 0; i < 2; i++) {
    const result = run()
    assert.equal(result.status, 0, result.stderr)
    assert.equal(builds(), 1)
  }
  assert.equal(readFileSync(join(dir, 'path'), 'utf8'), `${dir}/camframe-bash\n`.repeat(2))
  writeFileSync(join(dir, 'camframe-bash/bash'), '#!/bin/sh\ntouch "$RUNNER_TEMP/ran-corrupt"\n')
  assert.equal(run().status, 0)
  assert.equal(builds(), 2)
  assert.ok(!readdirSync(dir).includes('ran-corrupt'))
  assert.notEqual(run('0.0.0').status, 0, 'a rebuilt shell with the wrong version must fail too')
  assert.equal(builds(), 3)
  writeFileSync(join(dir, 'make'), "#!/bin/sh\nprintf '#!/bin/sh\\necho 5.3.0\\n' > bash\n", { mode: 0o755 })
  assert.equal(run('5.3').status, 0, 'a new Bash release has patch level zero')
  assert.equal(builds(), 4)
})

test('one PR builds each platform once after the release checks, while tags and manual runs build fresh', () => {
  const release = workflow('release-rust.yml')
  for (const path of ['rust/**', 'test/fixtures/preferences/**', 'src/settings.js', 'src/scenes.js', 'src/camera-session.js',
    '.github/workflows/dev-test-build.yml', '.github/workflows/rust-windows.yml', '.github/workflows/rust-macos.yml', '.github/scripts/**']) {
    assert.ok(release.split('  pull_request:\n')[1].split('  push:\n')[0].includes(`- '${path}'`), path)
  }
  assert.ok(release.includes("format('Test PR {0} at {1}', github.event.number, github.sha)"))
  assert.match(release, /  test-build:\n    if: github.event_name == 'pull_request'\n    needs: hold\n[\s\S]*?uses: \.\/\.github\/workflows\/dev-test-build\.yml/)
  for (const job of [release.split('  test-build:\n')[1], devTestBuild.split('  source:\n')[1]]) {
    const permissions = job.split('    permissions:\n')[1].match(/^(?:      [a-z-]+: \w+\n)+/)[0]
    assert.deepEqual(permissions.trim().split(/\n +/).sort(), ['actions: read', 'contents: read', 'pull-requests: read'])
  }
  assert.doesNotMatch(devTestBuild, /^  pull_request:/m)
  assert.match(devTestBuild, /^  workflow_call:$/m)
  assert.match(devTestBuild, /^    if: github.event_name == 'push' && github.ref == 'refs\/heads\/dev'$/m)
  for (const os of ['windows', 'macos']) {
    const platform = workflow(`rust-${os}.yml`)
    assert.doesNotMatch(platform, /^  (pull_request|push):/m)
    assert.match(platform, /^  workflow_dispatch:$/m)
    const releaseJob = release.split(`\n  ${os}:\n`)[1].split('\n\n')[0]
    assert.match(releaseJob, /^    if: github.event_name != 'pull_request'$/m)
    assert.match(releaseJob, /^    needs: hold$/m)
    const devJob = devTestBuild.split(`\n  rust-${os}:\n`)[1].split('\n\n')[0]
    assert.match(devJob, /needs: source\n    if: \$\{\{ !cancelled\(\) && needs.source.outputs.run == '' \}\}/)
    assert.equal(devTestBuild.split(`uses: ./.github/workflows/rust-${os}.yml`).length, 2)
  }
  assert.match(devTestBuild, /BUILD_RUN: \$\{\{ needs.source.outputs.run \|\| github.run_id \}\}/)
  assert.match(devTestBuild, /RUN_PAGE: .*\/actions\/runs\/\$\{\{ needs.source.outputs.run \|\| github.run_id \}\}/)
  assert.match(devTestBuild, /actions\/runs\/\$BUILD_RUN\/artifacts/)
})
