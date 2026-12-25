// Checks the finished Electron build in dist and fails when it does not match the source.
// Usage, after `npm run dist` or `npm run dist:mac`: node scripts/package-check.mjs <x64|arm64>
import { appendFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { checkBuild, report } from './package-check-lib.mjs'

const arch = process.argv[2]
if (!['x64', 'arm64'].includes(arch)) {
  console.error('Usage: node scripts/package-check.mjs <x64|arm64>')
  process.exit(2)
}
const result = await checkBuild({ root: dirname(import.meta.dirname), arch })
console.log(report(result))
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, report(result))
process.exitCode = result.problems.length ? 1 : 0
