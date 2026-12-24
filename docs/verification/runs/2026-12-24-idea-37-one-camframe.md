# Verification run: feat/one-camframe-at-a-time — 2026-12-24

- **Commit:** cd3500f88a734b449730fdf9f5e7aa713c52a83a
- **Version:** 0.9.0 (unreleased change on top)
- **Observer:** Claude (agent)
- **Environment:** Ubuntu Linux x64, real desktop session, Node 24.22.2, npm 11.19.1, development run (not packaged)
- **Cameras:** Electron's fake camera
- **Related change/PR:** IDEA-37, ADR 0050

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm ci` | Pass | | Electron's own download step was run by hand after it |
| `npm test` | Pass | 552 tests | Includes `test/single-instance.test.js` |
| `npm run test:electron` | Pass | 10 tests | One test starts the real app twice in one folder: the second ends with code 0, the hidden camera shows, the saved size stays, and the second copy writes no Preferences file. Proven to fail when the second copy quits normally after it is ready |
| `git diff --check` | Pass | | |

## Build and artifact checks

Not run.

## Manual checks

Not run. Nobody has tried this on Windows or macOS yet. To try on Windows: start CamFrame, hide the camera, start CamFrame again from the Start menu. The camera should show, and only one tray icon should exist. On a Mac: the same from Finder and from Spotlight (W-38, M-13).

## Regressions and surprises

- CamFrame always opens with its camera visible, so the real-app test hides it first.
