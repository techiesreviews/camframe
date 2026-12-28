import test from 'node:test'
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// The Rust app (rust/) is released with `rust-v<version>` tags (ADR 0046). These static
// checks keep its version the same everywhere it is written by hand, keep the retired Electron build from publishing
// or running on a tag (ADR 0053), and hold a Rust tag build until its dated Go record exists. release-rust.yml runs this file on its own
// before it builds anything; Electron's release-version.test.js refuses every tag that is not `v<package version>`, so
// the Rust release never runs `npm test`.

const root = join(import.meta.dirname, '..')
const read = (file) => readFileSync(join(root, file), 'utf8').replace(/\r\n/g, '\n')
const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

// The first `version = "..."` line of rust/Cargo.toml is the one under [workspace.package], which both crates inherit.
const cargoVersion = (cargo) => {
  const lines = cargo.split('\n')
  const section = lines.indexOf('[workspace.package]')
  const end = lines.findIndex((line, index) => index > section && line.startsWith('['))
  const line = lines.slice(section + 1, end < 0 ? undefined : end).find((entry) => entry.startsWith('version = '))
  return line?.match(/^version = "([^"]+)"$/)?.[1]
}
const version = cargoVersion(read('rust/Cargo.toml'))

// Every hand-written copy of the version, as [file, pattern whose first group is the version]. A pattern that finds
// nothing fails too, so a renamed file cannot silently drop out of the check.
const versionCopies = [
  ['rust/packaging/windows.nsi', /OutFile "\$\{OUT_DIR\}\\CamFrame-Rust-Setup-([^-]+)-Windows-x64\.exe"/g],
  ['rust/packaging/windows.nsi', /"DisplayVersion" "([^"]+)"/g],
  ['.github/workflows/rust-windows.yml', /CamFrame-Rust-Portable-([^-]+)-Windows-x64\.exe/g],
  ['.github/workflows/rust-windows.yml', /CamFrame-Rust-Setup-([^-]+)-Windows-x64\.exe/g],
  ['.github/workflows/rust-macos.yml', /<key>CFBundleShortVersionString<\/key><string>([^<]+)<\/string>/g],
  ['.github/workflows/rust-macos.yml', /CamFrame-Rust-([^-]+)-macOS-\$\{\{ matrix\.arch \}\}-beta\.(?:zip|dmg)/g],
  ['README.md', /releases\/tag\/rust-v([^)\s]+)\)/g],
  ['README.md', /^The (\S+) page is older/gm],
  ['rust/packaging/release-notes.md', /^# CamFrame Rust (\S+)$/gm],
  ['rust/packaging/release-notes.md', /CamFrame-Rust-(?:Setup-|Portable-)?([^-]+)-(?:Windows|macOS)-/g]
]

// The `on: push: tags:` list of a workflow, written as a block list (`- 'v*'` lines) as release-rust.yml does.
const tagFilters = (workflow) => {
  const lines = workflow.split('\n')
  const on = lines.indexOf('on:')
  const onEnd = lines.findIndex((line, index) => index > on && /^\S/.test(line))
  const trigger = lines.slice(on + 1, onEnd < 0 ? undefined : onEnd)
  const push = trigger.indexOf('  push:')
  const pushEnd = trigger.findIndex((line, index) => index > push && /^ {2}\S/.test(line))
  const pushLines = push < 0 ? [] : trigger.slice(push + 1, pushEnd < 0 ? undefined : pushEnd)
  const tags = pushLines.indexOf('    tags:')
  if (tags < 0) return []
  const filters = []
  for (const line of pushLines.slice(tags + 1)) {
    const entry = line.match(/^ {6}- '([^']*)'$/)
    if (!entry) break
    filters.push(entry[1])
  }
  return filters
}

// GitHub's tag filters: `*` matches any characters except `/`. Only a trailing plain `*` is used here; anything else is
// refused so the check never guesses at a pattern it does not understand.
const tagMatches = (filter, tag) => {
  assert.match(filter, /^[A-Za-z0-9._-]*\*?$/, `unsupported tag filter ${filter}`)
  return new RegExp(`^${escapeRegExp(filter.replace(/\*$/, ''))}${filter.endsWith('*') ? '[^/]*' : ''}$`).test(tag)
}

// The Rust tag hold, the same rules as Electron's (ADR 0034) with its own names: a tag build for `rust-v...` must be for
// exactly rust-v<Cargo version>, and exactly one dated docs/verification/runs/<date>-rust-v<version>-go.md must exist
// with the lines `- **Decision:** Go` and `- **Version:** <version>`. Every other build (a branch, a manual run, an
// Electron `v*` tag running npm test) skips it. To take a Go back, rename its file.
const rustTagHold = (ref, forVersion, names, readRun) => {
  if (!ref.startsWith('refs/tags/rust-v')) return 'skip'
  if (ref !== `refs/tags/rust-v${forVersion}`) return `tag ${ref} is not rust-v${forVersion}`
  const goName = new RegExp(`^\\d{4}-\\d{2}-\\d{2}-rust-v${escapeRegExp(forVersion)}-go\\.md$`)
  const goFiles = names.filter((name) => goName.test(name))
  if (goFiles.length === 0) {
    const ignored = names.filter((name) => new RegExp(`rust-v${escapeRegExp(forVersion)}-go\\.md$`).test(name))
    return `no <date>-rust-v${forVersion}-go.md run in docs/verification/runs${ignored.length ? ` (ignored, the name is not exactly that: ${ignored.join(', ')})` : ''}`
  }
  if (goFiles.length > 1) return `more than one <date>-rust-v${forVersion}-go.md: ${goFiles.join(', ')}`
  const lines = readRun(goFiles[0]).split('\n').map((line) => line.replace(/\s+$/, ''))
  const only = (prefix, value) => lines.filter((line) => line.startsWith(prefix)).length === 1 && lines.includes(`${prefix} ${value}`)
  if (!only('- **Decision:**', 'Go')) return `${goFiles[0]} needs exactly one Decision line, "- **Decision:** Go"`
  if (!only('- **Version:**', forVersion)) return `${goFiles[0]} needs exactly one Version line, "- **Version:** ${forVersion}"`
  return 'ok'
}

// The first row of the "## Rust app releases" table in product-history.md (Electron's own timeline stays first).
function firstRustRow(history) {
  const lines = history.split('\n')
  const start = lines.indexOf('## Rust app releases')
  const next = lines.findIndex((line, index) => index > start && line.startsWith('## '))
  const end = next < 0 ? lines.length : next
  const separator = lines.findIndex((line, index) => index > start && index < end && line.startsWith('| ---'))
  return { found: start >= 0 && separator > start, row: lines[separator + 1] ?? '' }
}

const runs = readdirSync(join(root, 'docs', 'verification', 'runs'))
const releaseWorkflow = read('.github/workflows/release-rust.yml')

test('rust/Cargo.toml names one workspace version', () => {
  assert.match(version ?? '', /^\d+\.\d+\.\d+$/, 'rust/Cargo.toml [workspace.package] version')
})

test('every hand-written copy of the Rust version matches rust/Cargo.toml', () => {
  for (const [file, pattern] of versionCopies) {
    const found = [...read(file).matchAll(pattern)].map((match) => match[1])
    assert.ok(found.length > 0, `${file}: ${pattern} found nothing`)
    for (const value of found) assert.equal(value, version, `${file}: ${pattern}`)
  }
})

test('the Electron and Rust release workflows never fire on each other\'s tags', () => {
  const electron = tagFilters(read('.github/workflows/build-desktop.yml'))
  const rust = tagFilters(releaseWorkflow)
  const desktop = read('.github/workflows/build-desktop.yml')
  assert.match(desktop, /^on:\n  workflow_dispatch:\n\npermissions:\n  contents: read$/m)
  assert.doesNotMatch(desktop, /gh release|contents: write/, 'build-desktop.yml publishes nothing')
  assert.deepEqual(electron, [], 'manual Electron builds only')
  assert.deepEqual(rust, ['rust-v*'], 'release-rust.yml tag filters')
  const rustTag = `rust-v${version}`
  const electronTag = `v${JSON.parse(read('package.json')).version}`
  assert.ok(rust.some((filter) => tagMatches(filter, rustTag)), `release-rust.yml fires on ${rustTag}`)
  assert.ok(!electron.some((filter) => tagMatches(filter, rustTag)), `build-desktop.yml does not fire on ${rustTag}`)
  assert.ok(!electron.some((filter) => tagMatches(filter, electronTag)), `build-desktop.yml does not fire on ${electronTag}`)
  assert.ok(!rust.some((filter) => tagMatches(filter, electronTag)), `release-rust.yml does not fire on ${electronTag}`)
})

test('release-rust.yml checks first, builds with the test-build jobs and publishes only on a rust-v tag', () => {
  assert.match(releaseWorkflow, /^on:\n {2}workflow_dispatch:\n/m, 'a manual run builds the same files')
  // A manual run works only once the file is on the default branch, so a pull request that changes the release path runs it.
  assert.match(
    releaseWorkflow,
    /^ {2}pull_request:\n {4}paths:\n {6}- '\.github\/workflows\/release-rust\.yml'\n {6}- '\.github\/workflows\/rust-windows\.yml'\n {6}- '\.github\/workflows\/rust-macos\.yml'\n {6}- 'test\/rust-release\.test\.js'\n {6}- 'rust\/packaging\/release-notes\.md'\n/m,
    'a pull request that changes the release path runs it without publishing'
  )
  assert.match(releaseWorkflow, /^permissions:\n {2}contents: read$/m, 'read-only by default')
  assert.match(releaseWorkflow, /run: node --test test\/rust-release\.test\.js$/m, 'the hold runs this file')
  for (const file of ['rust-windows.yml', 'rust-macos.yml']) {
    assert.match(releaseWorkflow, new RegExp(`^ {4}uses: \\./\\.github/workflows/${escapeRegExp(file)}$`, 'm'), `uses ${file}`)
    assert.match(read(`.github/workflows/${file}`), /^on:\n {2}workflow_call:\n/m, `${file} can be called`)
  }
  const release = releaseWorkflow.slice(releaseWorkflow.indexOf('\n  release:\n'))
  // A manual run started on a tag has the tag as github.ref too; only the tag push may publish.
  assert.match(
    release,
    /^ {4}if: github\.event_name == 'push' && startsWith\(github\.ref, 'refs\/tags\/rust-v'\)$/m,
    'publishes only on a rust-v tag push'
  )
  assert.match(release, /^ {6}contents: write$/m, 'only the release job may write')
  assert.equal(releaseWorkflow.match(/contents: write/g).length, 1, 'no other job may write')
  assert.match(release, /gh release create "\$GITHUB_REF_NAME"/)
  assert.match(release, /--latest=false/, 'Changing Latest is a separate release step (ADR 0053)')
  assert.doesNotMatch(releaseWorkflow, /run: npm (test|run)/, 'Electron\'s tag hold refuses rust-v tags')
})

// The release job runs only on a tag, so a pull request never runs it: these names must be checked here, or a renamed
// download would first fail on the tag.
test('release-rust.yml publishes exactly the files the build jobs make and upload', () => {
  const loop = releaseWorkflow.match(/for name in \\\n([\s\S]*?); do\n/)
  assert.ok(loop, 'the "Pick the installers" loop')
  const picked = [...loop[1].matchAll(/"([^"]+)"/g)].map((match) => match[1].replaceAll('$version', version))
  assert.equal(picked.length, 6, 'Windows Setup and Portable, Mac arm64 and x64 DMG and ZIP')
  const macos = read('.github/workflows/rust-macos.yml')
  const arches = [...macos.matchAll(/^ {12}arch: (\S+)$/gm)].map((match) => match[1])
  assert.deepEqual([...arches].sort(), ['arm64', 'x64'], 'rust-macos.yml builds both Mac architectures')
  const made = new Set()
  for (const file of ['rust/packaging/windows.nsi', '.github/workflows/rust-windows.yml', '.github/workflows/rust-macos.yml']) {
    for (const [name] of read(file).matchAll(/CamFrame-Rust-[A-Za-z0-9.${}_ -]+?\.(?:exe|dmg|zip)/g)) {
      for (const arch of arches) made.add(name.replaceAll('${{ matrix.arch }}', arch))
    }
  }
  for (const name of picked) assert.ok(made.has(name), `a build job makes ${name}`)
  // Each build job uploads its dist/ folder under a name the release job downloads.
  for (const [file, uploaded, pattern] of [
    ['.github/workflows/rust-windows.yml', 'camframe-rust-windows-x64', 'camframe-rust-windows-*'],
    ['.github/workflows/rust-macos.yml', 'camframe-rust-macos-${{ matrix.arch }}-beta', 'camframe-rust-macos-*']
  ]) {
    assert.match(read(file), new RegExp(`name: ${escapeRegExp(uploaded)}\\n {10}path: dist/\\n`), `${file} uploads dist/ as ${uploaded}`)
    assert.match(releaseWorkflow, new RegExp(`pattern: ${escapeRegExp(pattern)}$`, 'm'), `the release job downloads ${pattern}`)
    assert.ok(tagMatches(pattern, uploaded.replace('${{ matrix.arch }}', 'x64')), `${pattern} matches ${uploaded}`)
  }
})

test('product-history.md has a Rust release row for the current Rust version, linking its release run', () => {
  const { found, row } = firstRustRow(read('docs/product-history.md'))
  assert.ok(found, 'a "## Rust app releases" table')
  assert.ok(row.startsWith(`| ${version} |`), `first Rust row starts with | ${version} |`)
  const linked = runs.filter((name) => new RegExp(`^\\d{4}-\\d{2}-\\d{2}-rust-v${escapeRegExp(version)}-.*\\.md$`).test(name))
    .find((name) => row.includes(`verification/runs/${name}`))
  assert.ok(linked, `the row links a dated rust-v${version} run`)
  assert.match(read(`docs/verification/runs/${linked}`), new RegExp(`^- \\*\\*Version:\\*\\* ${escapeRegExp(version)}$`, 'm'))
})

test('a rust-v tag build has exactly one matching Go record', (t) => {
  const result = rustTagHold(process.env.GITHUB_REF ?? '', version, runs, (name) => read(`docs/verification/runs/${name}`))
  if (result === 'skip') return t.skip('not a rust-v tag build')
  assert.equal(result, 'ok')
})

test('the Rust tag hold rules', () => {
  const go = '- **Version:** 9.9.9\n- **Decision:** Go'
  const hold = (ref, files) => rustTagHold(ref, '9.9.9', Object.keys(files), (name) => files[name])
  const tag = 'refs/tags/rust-v9.9.9'
  assert.equal(hold('refs/heads/dev', {}), 'skip', 'a branch build')
  assert.equal(hold('refs/tags/v0.9.0', {}), 'skip', 'an Electron tag')
  assert.equal(hold(tag, { '2026-12-02-rust-v9.9.9-go.md': go }), 'ok', 'one valid Go file')
  assert.match(hold(tag, {}), /no <date>-rust-v9\.9\.9-go\.md/, 'no Go file')
  assert.match(hold(tag, { '2026-12-02-v9.9.9-go.md': go }), /no <date>-rust-v9\.9\.9-go\.md/, 'an Electron Go file does not count')
  assert.match(hold(tag, { '2026-12-02-rust-v9.9.9-no-go.md': go }), /no <date>-rust-v9\.9\.9-go\.md/, 'a No-go file does not count')
  assert.match(hold(tag, { 'draft-rust-v9.9.9-go.md': go }), /ignored, the name is not exactly that: draft-rust-v9\.9\.9-go\.md/, 'an undated Go file')
  assert.match(hold(tag, { '2026-12-02-rust-v9.9.9-go.md': go, '2026-12-03-rust-v9.9.9-go.md': go }), /more than one/, 'two Go files')
  assert.match(hold(tag, { '2026-12-02-rust-v9.9.9-go.md': '- **Version:** 9.9.9\n- **Decision:** No-go' }), /Decision line/, 'a No-go decision')
  assert.match(hold(tag, { '2026-12-02-rust-v9.9.9-go.md': '- **Version:** 9.9.90\n- **Decision:** Go' }), /Version line/, 'another version')
  assert.match(hold('refs/tags/rust-v9.9.90', { '2026-12-02-rust-v9.9.9-go.md': go }), /is not rust-v9\.9\.9/, 'a longer tag')
  assert.match(hold('refs/tags/rust-v9.9.9-rc.1', { '2026-12-02-rust-v9.9.9-go.md': go }), /is not rust-v9\.9\.9/, 'a release candidate tag')
  assert.equal(hold(tag, { '2026-12-02-rust-v9.9.9-go.md': '- **Version:** 9.9.9  \r\n- **Decision:** Go\r' }), 'ok', 'trailing spaces and CRLF')
})
