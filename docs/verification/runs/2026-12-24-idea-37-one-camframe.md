# Verification run: feat/one-camframe-at-a-time — 2026-12-24

- **Commit:** 094ed1e63fd3639dd1c9183ec63aa7785c936028
- **Version:** 0.9.0 (unreleased change on top)
- **Observer:** Claude (agent)
- **Environment:** Ubuntu Linux x64, real desktop session, Node 24.22.2, npm 11.19.1, development run (not packaged)
- **Cameras:** Electron's fake camera
- **Related change/PR:** IDEA-37, ADR 0050

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm ci` | Pass | | Electron's own download step was run by hand after it |
| `npm test` | Pass | 551 tests | Includes `test/single-instance.test.js` |
| `npm run test:electron` | Pass | 10 tests | One test starts the real app twice in one folder: the second ends with code 0, the hidden camera shows, and the saved size stays |
| `git diff --check` | Pass | | |

## Build and artifact checks

Not run.

## Manual checks

Not run. Nobody has tried this on Windows or macOS yet. To try on Windows: start CamFrame, hide the camera, start CamFrame again from the Start menu. The camera should show, and only one tray icon should exist.

## Regressions and surprises

- CamFrame always opens with its camera visible, so the real-app test hides it first.
