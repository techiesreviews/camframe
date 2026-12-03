# Verification run: build/xspawn-tools-511-cross-spawn-security-update — 2026-12-01

- **Commit:** 29f473a (lockfile change); this record is added in the commit after it
- **Version:** 0.9.0 (unreleased; branch `build/xspawn-tools-511-cross-spawn-security-update`, for `dev`)
- **Observer:** Claude Opus 5.5 (agent, builder)
- **Environment:** Linux 7.0.0-44-generic, Node 24.22.2, npm 11.19.1, dev (unpackaged) and Windows/Linux unpacked builds made on Linux; no wine
- **Cameras:** Chromium's synthetic camera (Electron smoke)
- **Related change/PR:** Orbit TOOLS-511, advisory GHSA-ghv9-86vm-4v8m (critical, transitive), ADR 0027 2026-12-01 update

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm audit --json --package-lock-only` before (origin/dev, fdcb4c4) | 1 critical, 6 moderate | | critical: cross-spawn 7.0.6 (range 7.0.0 - 7.0.6, GHSA-ghv9-86vm-4v8m, `fixAvailable: true`); moderate: the known `minimatch` tree under Electron Builder |
| `npm update cross-spawn --package-lock-only` | Pass | | only `package-lock.json` changes: `node_modules/cross-spawn` 7.0.6 → 7.1.2 (version, resolved, integrity); its dependencies are unchanged; no `package.json` change, no override, no direct-pin change |
| `npm ls cross-spawn --package-lock-only` | Pass | | one copy, 7.1.2, under `builder-util` 26.18.1 (asks `^7.0.6`) and deduped under `@malept/cross-spawn-promise` 2.0.0 (asks `^7.0.1`) |
| `npm audit --json --package-lock-only` after | 0 critical, 6 moderate | | the 6 moderate are the same `minimatch` findings as before; npm's only offer for them is now Electron Builder 25.1.0 (the 2026-11-16 run saw 24.13.3): a major downgrade from 26.18.1 that would bring back the Windows `EPERM` rename failure (ADR 0027), so out of scope |
| `npm ci` | Pass | | from an empty `node_modules` in the worktree (295 packages); `node_modules/cross-spawn` reports 7.1.2; the Electron binary was fetched with `node node_modules/electron/install.js` (npm 11 holds back its install script) |
| `npm test` (also `kit unit`) | Pass | 513 pass, 1 skipped, 0 fail | same count as dev before the change |
| `npm run test:electron` | Pass | 9/9 | Electron 44.11.3 |
| cross-spawn direct call | Pass | | `require('cross-spawn').sync('node', ['-e', …, 'a b', 'c"d'])` exits 0 and the child receives both arguments unchanged; on Linux cross-spawn skips its Windows-only command and argument handling, so this shows the module loads and spawns, not its Windows behaviour |
| Syntax checks | Not run | | no source change |
| `git diff --check` | Pass | | |

## Build and artifact checks

| Target/check | Result | Artifact/hash/notes |
| --- | --- | --- |
| Windows unpacked (`electron-builder --dir --win`, on Linux) | Pass | `win-unpacked/CamFrame.exe` written, asar integrity updated. This does not exercise cross-spawn's Windows path: on Linux it skips that handling, and `@electron/rebuild` had no native modules to build (no runtime `dependencies`). The Windows behaviour stays unverified until the NSIS and portable rows run |
| Windows NSIS | Blocked | needs wine on Linux; the Windows CI build (`build-desktop.yml`, manual or tag only) or Lex's laptop |
| Windows portable | Blocked | same |
| Linux unpacked (`electron-builder --dir --linux`) | Pass | packages on this machine |
| macOS arm64 DMG/ZIP | Not run | |
| macOS x64 DMG/ZIP | Not run | |

## Manual checks

| ID | Result | Observation/evidence |
| --- | --- | --- |
| Windows NSIS and portable packaging on Windows | Not run | Runs with the next Windows build (`build-desktop.yml`); cross-spawn is only used by the build tools, not by the shipped app |

## Regressions and surprises

None seen. cross-spawn is a development dependency of Electron Builder only; nothing in `src/` or the packaged `app.asar` changes.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** A security maintenance change on `dev`; release needs its own run, the Windows build and Lex's go.
- **Known exceptions accepted by:** —
- **Follow-ups:** the Windows NSIS and portable rows in the next release run; the 6 moderate `minimatch` advisories still wait for an Electron Builder release that moves `@electron/universal` off `minimatch` 9.
