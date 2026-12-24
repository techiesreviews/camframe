# Verification run: feat/one-rust-camframe, 2026-12-24

- **Version:** CamFrame Rust 0.1.1 (unreleased change on top)
- **Observer:** Claude (agent)
- **Environment:** Ubuntu Linux x64, real desktop session, Rust 1.98.1, debug build
- **Cameras:** the moving test picture (`--demo-pattern`)
- **Related change/PR:** IDEA-37, ADR 0050

## Automated checks

| Command | Result | Notes |
| --- | --- | --- |
| `cargo test --workspace --locked` | Pass | Includes seven tests in `single_start.rs` |
| `cargo clippy --workspace --all-targets` | Pass | No warnings |
| `cargo check -p camframe-core --target x86_64-pc-windows-msvc` | Pass | Only the part without a window |

## The real app, started more than once on Linux

- The second and the third start each ended with code 0 in under 10 ms. The first copy kept running.
- After the first copy was killed, the next start ran normally.

## Not checked here

- That the hidden camera shows again: `rust/scripts/verify-windows.ps1` checks this on a real Windows
  desktop in the pull request's own checks.
- macOS, and a start from the Windows Start menu by a person (W-38, M-13).
