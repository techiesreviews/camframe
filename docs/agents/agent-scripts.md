# Agent Kit (CamFrame)

Put new work in `rust/` and run `scripts/agents/kit rust` for Rust changes. Leave `src/` frozen.
Keep the shared Preferences fixtures, Node checks and comparison tools working. The `shots` command below exercises only Electron.

Agent Kit is required for all coding in this repo, for every model and provider, including delegated workers. CamFrame uses the shared, machine-wide kit (`~/.local/share/agent-kit/current`, set up with `kit init --light` on 2026-10-30); the repo holds only its launcher (`scripts/agents/kit`), hook launcher (`scripts/agents/hooks/run.sh`), settings (`scripts/agents/kit.json`), one project command (`scripts/agents/project.d/shots`) and `.gitattributes` (`* text=auto eol=lf` from `kit init`: LF line endings in every new checkout; an existing one keeps CRLF in a file until it is checked out again). The kit itself is never copied in.

Work in a git worktree, not the main checkout. Run `scripts/agents/kit --help`, each relevant command's `--help`, and `scripts/agents/kit doctor` before implementing. Every command ends with one `RESULT: ok|fail …` line.

| Command | What it does here | Evidence |
| --- | --- | --- |
| `kit doctor` | Worktree place and base, hook config, Node, conflict markers, every command's `--help`, the kit copy. | stdout |
| `kit unit [files…]` / `kit unit --affected` | `node --test` over `test/**/*.test.js` (the same suites as `npm test`), or only the files a change touches. | `.scratch/unit/*.log` |
| `kit shots` | Project command. Serves `src/` on a free `127.0.0.1` port, opens `overlay.html` in Chromium without Electron (the browser QA fake), opens Inline settings → Scenes and captures the Prompter link off, on, and with a busy port (`?prompter=busy`) at the default Overlay size (324x390) and a tall view (plus the Camera tab's switches and the link in high contrast), then the toolbar's Prompter link button off, on (from the keyboard) and busy, checking that the button and the settings switch agree both ways and that all six toolbar buttons fit the default Overlay at full size, and that a Corner margin update leaves the focused Face full choices in place (not rebuilt). Fails on page errors or missing controls. Playwright comes from `KIT_PLAYWRIGHT_MODULE`, else `playwright` in `kit.json`: the repo's own `playwright-core` devDependency (`node_modules/playwright-core/index.mjs`, so run `npm ci` first; its Chromium comes from `npx playwright-core install chromium` when it is not already cached). | `.scratch/shots/<time>/` |
| `kit review` | Read-only review of a commit or range, with the kit's pinned reviewer. | `.scratch/reviews/` |

The hook config, written by `kit init`, runs the kit's guards through the hook launcher: `.claude/settings.json` runs `bash-guard`, `agent-cap`, `session-env`, `context-card`, `brief-guard` and `stop-guard`; `.codex/hooks.json` runs the same but `brief-guard` (Codex's PreToolUse sees only Bash). `brief-guard` refuses a child agent's coding brief that `kit brief` did not write: CamFrame keeps its work in GitHub Issues, so a lead writes it with `scripts/agents/kit brief --task "<title>" --owner <id> --note "<the issue>"`, and a research, review-only or question task starts with `kit-brief: none (<reason>)`. `stop-guard` refuses to end a turn while a `kit go` job of the worktree, or a `kit-*` systemd user unit working in it, still runs, and names the command to wait with (`kit go <job>`, or `kit wait pid <pid> --timeout 9m` for a unit). It gives way past a job's time limit, after six refusals in a row, or with `KIT_ALLOW_STOP=1`.

`kit.json` holds no machine paths: there is no `mainRoot` (the kit then uses the main worktree git reports, or `KIT_MAIN_ROOT`), and `playwright` is relative to the repo.

Branches (`branches` in `kit.json`): work lands on `dev` through `scripts/agents/kit pr` (with the lead's authorisation, below), and `main` is the release branch, released from `dev` with `scripts/agents/kit pr --release --base main` (kitchen tickets 89 and 90 in the Native Site Editor's `docs/wayfinder/kitchen-everywhere/`). What enforces this: the kit's command guard refuses an agent's raw `git push` to `main`, and `kit pr --release` only cuts a release from exactly `origin/dev`, unless a lead waives that check with `--waive "<reason>"` (the result line records the waiver). Neither stops a person pushing from their own terminal or a GitHub pull request into `main` from another branch; there is no GitHub branch protection on `main`. Rust releases use `rust-v<version>` on `main` and the checks in ADR 0046.

The launcher `scripts/agents/kit` is the shared kit's own `launcher/kit`, copied unchanged by `kit init` (the same file every shared-kit project carries). It runs the machine copy, which `kit update` keeps at the shared kit's `main`; only where there is no machine copy (CI, a cloud session, a new laptop) does it shallow-clone `main` of `KIT_REPO`. It is deliberately not pinned here: the shared kit's rule is that every project runs the newest kit, and a kit change lands only after its own CI and the Native Site Editor's tests pass against it. Pinning only this repo's fallback would make CI run a different kit from every desktop. The rule and the launcher are the shared kit's (its `README.md`, "How a project uses it" and "Changing the kit"), so the decision is recorded there, not in a CamFrame ADR. To try or fix a kit version, set `KIT_HOME` to that kit's folder. Do not edit the launcher here; change it in the shared kit.

GitHub runs `checks.yml` on every pull request and push to `dev`. It runs `npm test` without the Electron binary. For a pull request that affects Rust, its fixtures or its build, `release-rust.yml` checks the release records and calls `dev-test-build.yml` once for Windows and both Macs. On a push to `dev`, the download list links to that successful build only when the repository, merged pull request, tested files and all three downloads match. Otherwise the workflow rebuilds. Manual runs and release tags always build fresh. Intel Macs cache Bash by runner image, Bash version and build script. They check its checksum and version before use. After a cache miss on a pull request, dev can prepare a shared shell alongside the download list (ADR 0056).

Only a manual run of `build-desktop.yml` packages Electron. It runs the Windows Electron smoke test and checks each package before upload. Only a Rust release tag can publish a release (ADR 0053).

The real-Electron smoke test (`npm run test:electron`, `scripts/electron-smoke.mjs`) needs `node_modules` (Electron and `playwright-core`, from `npm ci`) and a display; it is not wrapped by the kit. Its Prompter link test uses the real port `47833` and fails at once when that port is busy (quit a running CamFrame first). `.scratch/` is git-ignored. Do not use `kit pr`, `kit slice` or other publishing commands unless the lead authorises it.

## Rust parity captures

`kit parity <output-directory> <native-screenshot-directory>` runs the unchanged Electron 0.9.0
source through Electron/Playwright, then places its captures beside the real GPUI desktop captures.
It requires a Windows or Mac desktop, `npm ci`, the `v0.9.0` tag, and the release `compare-parity`
binary. It extracts `src/` and `package.json` from the resolved `v0.9.0` commit into a temporary
folder, captures that source and removes the folder, so the comparison always uses the released source. The manifest records the baseline commit.
Both Rust CI workflows run it; the artifacts
include the bubble, fullscreen, small/large menus, Camera, Style (None/Glow/Blur), and Scenes
(grid/list). The two synthetic video sources differ. This is visual evidence, not a pixel equality
assertion or a physical camera check. `kit shots` continues to check the Electron baseline only.
