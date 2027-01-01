// Look up links only. Never download or run code from a pull request in a push job.
import { execFileSync } from 'node:child_process'
import { appendFileSync } from 'node:fs'

const downloads = ['camframe-rust-windows-x64', 'camframe-rust-macos-arm64-beta', 'camframe-rust-macos-x64-beta']

export function matchingBuild (repo, sha, api) {
  const pulls = api(`commits/${sha}/pulls`)
  const pr = pulls.find(p => p.merged_at && p.merge_commit_sha === sha && p.base.ref === 'dev' &&
    p.base.repo.full_name === repo && p.head.repo?.full_name === repo)
  if (!pr) return
  const path = 'actions/workflows/release-rust.yml/runs'
  const { workflow_runs: runs } = api(`${path}?event=pull_request&status=success&head_sha=${pr.head.sha}`)
  const prefix = `Test PR ${pr.number} at `
  const run = runs.find(r => r.event === 'pull_request' && r.conclusion === 'success' &&
    r.head_repository?.full_name === repo && r.head_sha === pr.head.sha && r.display_title.startsWith(prefix))
  if (!run || !Number.isSafeInteger(run.id)) return

  // GitHub checks out a temporary merge commit for a PR. A rebase changes the commit ID,
  // so compare the entire tested Git tree with the one that actually landed.
  const tested = run.display_title.slice(prefix.length)
  if (!/^[0-9a-f]{40}$/.test(tested)) return
  const merge = api(`git/commits/${tested}`)
  if (merge.parents[1]?.sha !== pr.head.sha || !merge.tree.sha || merge.tree.sha !== api(`git/commits/${sha}`).tree.sha) return
  const { artifacts } = api(`actions/runs/${run.id}/artifacts?per_page=100`)
  if (downloads.every(name => {
    const matches = artifacts.filter(a => a.name === name)
    return matches.length === 1 && matches[0].expired === false && matches[0].size_in_bytes > 0
  })) return { run: run.id, number: pr.number }
}

// A PR-local entry means the runner had to fill its own cache. Use only its
// presence as a hint. Never copy a PR's binary into the shared dev cache.
export function needsShell (number, api) {
  try {
    const { actions_caches: caches } = api(`actions/caches?ref=refs/pull/${number}/merge&key=bash-x64-`)
    return caches.length > 0
  } catch {
    return false
  }
}

if (import.meta.main) {
  const { GITHUB_REPOSITORY: repo, GITHUB_SHA: sha, GITHUB_OUTPUT: output } = process.env
  try {
    const api = path => JSON.parse(execFileSync('gh', ['api', `repos/${repo}/${path}`],
      { encoding: 'utf8', timeout: 20000, maxBuffer: 8 * 1024 * 1024 }))
    const build = matchingBuild(repo, sha, api)
    if (build) {
      const { run, number } = build
      appendFileSync(output, `run=${run}\nprepare=${needsShell(number, api)}\n`)
      console.log(`Linking the verified downloads from run ${run}`)
    } else console.log('No matching pull request build. Building all three downloads.')
  } catch {
    console.log('Could not confirm the pull request downloads. Building all three again.')
  }
}
