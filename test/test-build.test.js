import test from 'node:test'
import assert from 'node:assert/strict'
import { matchingBuild } from '../.github/scripts/test-build.mjs'

const repo = 'test/camera'
const pushed = 'a'.repeat(40)
const head = 'b'.repeat(40)
const tested = 'c'.repeat(40)
const pr = { number: 42, merge_commit_sha: pushed, merged_at: '2026-12-29', base: { ref: 'dev', repo: { full_name: repo } }, head: { sha: head, repo: { full_name: repo } } }
const run = { id: 21, event: 'pull_request', conclusion: 'success', head_repository: { full_name: repo }, head_sha: head, display_title: `Test PR 42 at ${tested}` }
const merge = { parents: [{ sha: 'base' }, { sha: head }], tree: { sha: 'same files' } }
const artifacts = ['camframe-rust-windows-x64', 'camframe-rust-macos-arm64-beta', 'camframe-rust-macos-x64-beta']
  .map(name => ({ name, expired: false, size_in_bytes: 100 }))

function lookup (changes = {}) {
  const replies = {
    [`commits/${pushed}/pulls`]: [changes.pr ?? pr],
    [`actions/workflows/release-rust.yml/runs?event=pull_request&status=success&head_sha=${head}`]: { workflow_runs: [changes.run ?? run] },
    [`git/commits/${tested}`]: changes.merge ?? merge,
    [`git/commits/${pushed}`]: { tree: { sha: 'same files' } },
    'actions/runs/21/artifacts?per_page=100': { artifacts: changes.artifacts ?? artifacts }
  }
  return matchingBuild(repo, pushed, path => {
    assert.ok(path in replies, path)
    return replies[path]
  })
}

test('reuse a complete set of downloads when the tested merge and dev have identical files', () => {
  assert.equal(lookup(), 21)
  assert.equal(lookup({ artifacts: [...artifacts, { name: 'verification' }] }), 21)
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
