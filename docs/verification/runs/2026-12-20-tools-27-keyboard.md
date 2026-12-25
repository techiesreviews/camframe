# Verification run: keyboard control of the Overlay (TOOLS-27) — 2026-12-20

- **Commit:** `bcaa98e`, followed by the review fixes that carry this record
- **Version:** Rust app 0.1.1, development build
- **Observer:** Claude (agent)
- **Environment:** Ubuntu 26.04 x64 for the unit tests; GitHub-hosted Windows x64, macOS arm64 and macOS x64 runners
- **Cameras:** Test pattern only
- **Related change/PR:** https://github.com/techiesreviews/camframe/pull/92

## Automated checks

| Command | Result | Evidence/notes |
| --- | --- | --- |
| `scripts/agents/kit rust` (Linux) | Pass | Unit tests and Clippy, with the review fixes, including nine keyboard tests that open the Overlay in GPUI's test window |
| `checks` workflow | Pass | On `bcaa98e` |
| Rust app (Windows) on `bcaa98e` | Pass | `verify-windows.ps1` sent real arrow, `=` and `-` keys and measured the window: 10 px moves, 10 px growth, and back |
| Rust app (macOS), run 50559976928 on `6557373` | Fail | Four keyboard tests could not start: they built the tray menu, which macOS allows only on the main thread. Tests now use no tray and no global shortcuts |
| Rust app (macOS) on `bcaa98e` | Pass | Both arm64 and x64 |
| The same workflows on the review fixes | See the pull request | It cannot merge while one of them fails |

## Manual checks

| Check | Result | Observation/evidence |
| --- | --- | --- |
| NVDA on Windows | Not run | Needs a person. See KG-20 |
| VoiceOver on macOS | Not run | Needs a person. See KG-20 |
| Moving and resizing with real keys on macOS | Not run | The Mac check does not send these keys. See KG-20 |

## Regressions and surprises

- Tab did not reach any control before this change. GPUI ignores `.tab_stop()` on an element that also uses `.track_focus(handle)`. The tab stop now sits on the focus handle.

## Release decision

- **Decision:** Documentation baseline only
- **Reason:** No release is proposed. KG-20 lists what a person still has to check.
