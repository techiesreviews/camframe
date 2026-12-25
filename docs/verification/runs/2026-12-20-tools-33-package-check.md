# Verification run: package check (TOOLS-33), 2026-12-20

- **Commit:** 9e3092ab8d91cfa3721ee21c03464216a642287b. Later commits on this branch change only tests and documents.
- **Version:** 0.9.0
- **Observer:** Claude (agent)
- **Environment:** GitHub-hosted Windows x64, macOS arm64 and macOS x64 machines, packaged builds. `npm test` also ran on Ubuntu 26.04.
- **Cameras:** none, the packaged smoke test uses Chromium's fake camera
- **Related change/PR:** https://github.com/techiesreviews/camframe/pull/91

## Automated checks

The two test commands ran on 57ad116, the last commit of the pull request, which landed on `dev` as af9f366.

| Command | Result | Counts/duration | Evidence/notes |
| --- | --- | --- | --- |
| `npm test` | Pass | 550 tests, 548 passed, 2 skipped | Ubuntu |
| `node --test test/package-check.test.js` | Pass | 9 of 9 | Ubuntu |
| `checks` workflow | Pass | | On the pull request |

## Build and artifact checks

All builds come from [workflow run 50581093156](https://github.com/techiesreviews/camframe/actions/runs/50581093156). On each machine the check reported "The package holds exactly the source it was built from."

| Download | Result | Bytes | SHA-256 |
| --- | --- | --- | --- |
| CamFrame-Portable-0.9.0-Windows-x64.exe | Pass | 101386148 | `fb662fb223f190447e6bbfed399a91aa59861da423133fe663ef5a472eaf2e61` |
| CamFrame-Setup-0.9.0-Windows-x64.exe | Pass | 111805790 | `6159d489d6444768079d2aecd8cf0f0eefe12e343ec1fca5b7dd42e2bf34f1d1` |
| CamFrame-0.9.0-macOS-arm64.dmg | Pass | 107952038 | `4eb08ccc5b98357c4ad6f8063e0538d190b7d39b3ff31b64c147f0f87964cf8a` |
| CamFrame-0.9.0-macOS-arm64.zip | Pass | 114272636 | `79610af267d9a0693942c28ec52999c9ca70d080df87a96d73c567cd70c356c6` |
| CamFrame-0.9.0-macOS-x64.dmg | Pass | 110642303 | `d29f7dfc674932616077b446f4dc4d1be3b24b3468f99e31412d8a252c0ff58b` |
| CamFrame-0.9.0-macOS-x64.zip | Pass | 118075563 | `68e99308b7bb3fd7fbd8453101fc2871c83f5606f825586f351083fd793e51db` |

## Manual checks

Not run. Nobody installed these downloads on a real computer.

## Regressions and surprises

In an earlier run of this branch (50553927477) the Rust app's desktop check failed twice on macOS arm64, with two different messages: first the Full screen toolbar check, then the Escape check in its third round. This change touches no Rust code, and the same Rust code passed in run 50553557598. The cause is not known. The Full screen toolbar failure still happens now and then after PR #90 gave the check more time (KG-21).

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** these are test builds, not a release
