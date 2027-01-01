import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { matchingBuild, needsShell } from '../.github/scripts/find-build.mjs'

const repo = 'test/camera'
const pushed = 'a'.repeat(40)
const head = 'b'.repeat(40)
const tested = 'c'.repeat(40)
const pr = { number: 42, merge_commit_sha: pushed, merged_at: '2026-12-29', base: { ref: 'dev', repo: { full_name: repo } }, head: { sha: head, repo: { full_name: repo } } }
const run = { id: 21, event: 'pull_request', conclusion: 'success', head_repository: { full_name: repo }, head_sha: head, display_title: `Test PR 42 at ${tested}` }
const merge = { parents: [{ sha: 'base' }, { sha: head }], tree: { sha: 'same files' } }
const artifacts = ['camframe-rust-windows-x64', 'camframe-rust-macos-arm64-beta', 'camframe-rust-macos-x64-beta']
  .map(name => ({ name, expired: false, size_in_bytes: 100 }))

function responses (changes = {}) {
  return {
    [`commits/${pushed}/pulls`]: changes.pulls ?? [changes.pr ?? pr],
    [`actions/workflows/release-rust.yml/runs?event=pull_request&status=success&head_sha=${head}`]: { workflow_runs: [changes.run ?? run] },
    [`git/commits/${tested}`]: changes.merge ?? merge,
    [`git/commits/${pushed}`]: { tree: { sha: 'same files' } },
    'actions/runs/21/artifacts?per_page=100': { artifacts: changes.artifacts ?? artifacts }
  }
}

function lookup (changes) {
  const replies = responses(changes)
  return matchingBuild(repo, pushed, path => {
    assert.ok(path in replies, path)
    return replies[path]
  })
}

test('reuse a complete set of downloads when the tested merge and dev have identical files', () => {
  assert.deepEqual(lookup(), { run: 21, number: 42 })
  assert.equal(lookup({ artifacts: [...artifacts, { name: 'verification' }] })?.run, 21)
})

test('rebuild on a different commit, different files, wrong PR or untrusted source', () => {
  for (const change of [{ merged_at: null }, { merge_commit_sha: head }, { base: { ...pr.base, ref: 'main' } },
    { head: { sha: head, repo: { full_name: 'fork/camera' } } }, { head: { repo: null } }]) {
    assert.equal(lookup({ pr: { ...pr, ...change } }), undefined)
  }
  for (const change of [{ event: 'push' }, { conclusion: 'failure' }, { head_repository: { full_name: 'fork/camera' } },
    { head_sha: pushed }, { display_title: `Test PR 41 at ${tested}` }, { display_title: 'Test PR 42 at invalid' }]) {
    assert.equal(lookup({ run: { ...run, ...change } }), undefined)
  }
  assert.equal(lookup({ merge: { ...merge, tree: { sha: 'other files' } } }), undefined)
  assert.equal(lookup({ merge: { ...merge, parents: [{ sha: head }] } }), undefined)
})

test('rebuild if a download is missing, ambiguous, expired or empty', () => {
  for (const build of artifacts) {
    const rest = artifacts.filter(a => a !== build)
    for (const set of [rest, [...artifacts, build], [...rest, { ...build, expired: true }], [...rest, { ...build, size_in_bytes: 0 }]]) {
      assert.equal(lookup({ artifacts: set }), undefined)
    }
  }
})

test('find the merged pull request even when GitHub lists a closed one first', () => {
  assert.equal(lookup({ pulls: [{ ...pr, merged_at: null }, pr] })?.run, 21)
  assert.equal(lookup({ pulls: [] }), undefined)
})

test('send verified links to the workflow and rebuild if the GitHub API fails', { skip: process.platform === 'win32' }, (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'lookup-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const output = join(dir, 'output')
  writeFileSync(output, '')
  writeFileSync(join(dir, 'gh'), `#!${process.execPath}
const path = process.argv[3].slice('repos/${repo}/'.length)
const reply = JSON.parse(process.env.REPLIES)[path]
if (!reply) process.exit(1)
console.log(JSON.stringify(reply))
`, { mode: 0o755 })
  const script = join(import.meta.dirname, '..', '.github/scripts/find-build.mjs')
  const call = (replies) => spawnSync(process.execPath, [script], {
    encoding: 'utf8',
    env: { PATH: dir, GITHUB_REPOSITORY: repo, GITHUB_SHA: pushed, GITHUB_OUTPUT: output, REPLIES: JSON.stringify(replies) }
  })
  const success = call(responses())
  assert.equal(success.status, 0, success.stderr)
  assert.equal(readFileSync(output, 'utf8'), 'run=21\nprepare=false\n', 'missing cache data must not lose the downloads')
  writeFileSync(output, '')
  const result = call({})
  assert.equal(result.status, 0, result.stderr)
  assert.match(result.stdout, /Could not confirm/)
  assert.equal(readFileSync(output, 'utf8'), '')
})

test('prepare a shared shell only after a PR filled its own Intel cache', () => {
  const calls = []
  assert.equal(needsShell(42, path => { calls.push(path); return { actions_caches: [{}] } }), true)
  assert.deepEqual(calls, ['actions/caches?ref=refs/pull/42/merge&key=bash-x64-'])
  assert.equal(needsShell(42, () => ({ actions_caches: [] })), false)
  assert.equal(needsShell(42, () => { throw new Error('unavailable') }), false)
})
