# Verification run: test build of dev (TOOLS-142) — 2026-12-20

- **Commit:** GitHub builds on `d7d50fdf61c46dfe24863f16008b1892d1c64cd0` and the commits before it on this branch; local tests on the commit that adds this file
- **Version:** Electron 0.9.0, Rust 0.1.1
- **Observer:** GM agent (Claude Opus 5.5)
- **Environment:** Ubuntu 26.04.1 x64, Node 24.22.2; GitHub runners for Windows x64, macOS arm64 and macOS x64
- **Cameras:** none, fake cameras only
- **Related change/PR:** [#90](https://github.com/techiesreviews/camframe/pull/90)

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm test` | Pass | 538 passed, 0 failed | Includes both retry scripts, the two button clicks and the download list, each with stand-ins |
| `git diff --check` | Pass | | |
| Test build workflow | Pass | 20 minutes | [Run 50567432303](https://github.com/techiesreviews/camframe/actions/runs/50567432303), started by this pull request |

## Build and artifact checks

| Target/check | Result | Artifact/hash/notes |
| --- | --- | --- |
| Electron: Windows x64, macOS arm64, macOS x64 | Pass | Uploaded and linked on the run page |
| Rust: Windows x64, macOS arm64, macOS x64 | Pass | Uploaded and linked on the run page |
| Opening the six links and starting the apps | Not run | The job log shows the links; nobody has downloaded the files yet |
| A run started by a merge to `dev` | Not run | Only possible after this pull request lands |

## Manual checks

None.

## Regressions and surprises

- The late Full screen toolbar (KG-21) appeared once in run 50567432303,
  [job 156031380715](https://github.com/techiesreviews/camframe/actions/runs/50567432303/job/156031380715).
  `verify-macos-retry.sh` put a warning on the run, tried again, and the second try passed. The cause is still unknown.
- A click was lost on a slow Windows runner twice: on the settings button in an earlier run, and on the
  full screen button in [run 50572823548](https://github.com/techiesreviews/camframe/actions/runs/50572823548).
  `overlay-clicks.mjs` now clicks again, only while the result is not there yet.
- The same run failed on macOS arm64 with `hdiutil: create failed - Resource busy`. `make-dmg.sh` now
  tries that one failure again, at most three times, with a warning on the run.
- An Intel Mac build without a cache ran into the old 30 minute limit. The limit is now 60 minutes.
