## Agent skills

CamFrame is the Rust app. Start with [rust/README.md](rust/README.md). Put features and fixes in `rust/`.
Leave the retired Electron source in `src/` unchanged. Keep shared Preferences cases in
`test/fixtures/preferences/` and maintain the tests and tools that check Rust against 0.9.0 (ADR 0053).

### Issue tracker

Issues are tracked in GitHub at `techiesreviews/camframe`. See `docs/agents/issue-tracker.md`.

### Triage labels

Use the standard five-role label vocabulary. See `docs/agents/triage-labels.md`.

### Domain docs

CamFrame uses a single-context documentation structure. See `docs/agents/domain.md`.

### Documentation maintenance

Read `docs/README.md` before changing product behavior. Keep the reconstruction documents synchronized with the source, add an ADR for durable decisions, record discarded or uncertain attempts under `docs/experiments/`, and add a dated verification run under `docs/verification/runs/` for every release candidate or material behavior change.

### State machines

`docs/state-machines.md` lists the camera's states and moves. Read the Rust section before changing camera behavior and update it in the same change.

### Agent Kit

Agent Kit is required for all coding here, for every model and provider, including delegated workers: read `docs/agents/agent-scripts.md`, run `scripts/agents/kit --help` and `scripts/agents/kit doctor` first, then `kit unit`, plus `kit rust` for Rust changes. `kit shots` only checks the retired Electron UI. Delegated work must carry this requirement.

Kitchen rulebook: `scripts/agents/kit rulebook` (stations, who decides, builder and reviewer pins).
Agent commands: `scripts/agents/kit --help`; `scripts/agents/kit <command> --help` for one.

## Messages to Lex
<!-- messages-to-lex:start v2 -->
- Only what matters to him. Start with the question, or what he must do (test, do or answer).
- Number the choices. Add a recommendation when it fits.
- Short, plain, full sentences (he is not technical), under 120 words. He asks if he wants more context.
- Leave out internal process (review rounds, waivers, SHAs, file paths) unless he must act on it.
- Example: "Shall I remove the old export button? Both buttons do the same. I recommend removing it."
<!-- messages-to-lex:end -->

Review loop: `scripts/agents/kit rulebook`, section "Review loop" (3 fix rounds, 5 only for risk; stop when only nits are left; one reviewer; a findings ledger in the PR).
