# Verification run: package check (TOOLS-33), 2026-12-20

- **Commit:** c4855fed43b9f0addac5164f9929fe1a98cf346f, the commit the workflow built. The branch was rebased afterwards, so this hash is not in its history.
- **Version:** 0.9.0
- **Observer:** Claude (agent)
- **Environment:** GitHub-hosted Windows x64, macOS arm64 and macOS x64 machines, packaged builds. `npm test` also ran on Ubuntu 26.04.
- **Cameras:** none, the packaged smoke test uses Chromium's fake camera
- **Related change/PR:** https://github.com/techiesreviews/camframe/pull/91

## Automated checks

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm test` | Pass | 531 tests, 529 passed, 2 skipped | Ubuntu |
| `node --test test/package-check.test.js` | Pass | 6 of 6 | Ubuntu |
| `checks` workflow | Pass | | On the pull request |

## Build and artifact checks

All builds come from [workflow run 50553927477](https://github.com/techiesreviews/camframe/actions/runs/50553927477). On each machine the check reported "The package holds exactly the source it was built from."

| Download | Result | Bytes | SHA-256 |
| --- | --- | --- | --- |
| CamFrame-Portable-0.9.0-Windows-x64.exe | Pass | 101386148 | `32a227bcb0510cff9e333c821cc7559447b77d00051259e0c1c44ac215f960fc` |
| CamFrame-Setup-0.9.0-Windows-x64.exe | Pass | 111805791 | `22a9ec49655b7823fa72281f835e1abd2d455b4b670d2cbd319784a8c88867ef` |
| CamFrame-0.9.0-macOS-arm64.dmg | Pass | 107952077 | `dd6880160a6098bc1c7d00a9aeda64d2d6f3cacff0d987d3a1dc890ba0e216c5` |
| CamFrame-0.9.0-macOS-arm64.zip | Pass | 114272636 | `6cebe731c357639d01dfdf2ff6a9f23ba9bf086e9296611a56a5d8acbd8eff35` |
| CamFrame-0.9.0-macOS-x64.dmg | Pass | 110642438 | `91ab53243e1d73f855d41e817a9e13bde77ae2fc38c237ddcffbbec832ea0f5f` |
| CamFrame-0.9.0-macOS-x64.zip | Pass | 118075563 | `ad6df497d920f71a18b0a8844e418ec95f1ca234907e84d157e350d8961bf261` |

## Manual checks

Not run. Nobody installed these downloads on a real computer.

## Regressions and surprises

In the same workflow run (50553927477) the Rust app's desktop check failed twice on macOS arm64, with two different messages: first the Full screen toolbar check, then the Escape check in its third round. This change touches no Rust code, and the same Rust code passed in run 50553557598. The cause is not known. The Full screen toolbar failure still happens now and then after PR #90 gave the check more time (KG-21).

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** these are test builds, not a release
