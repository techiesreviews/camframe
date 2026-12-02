# CamFrame Rust 0.1.0

CamFrame rebuilt in Rust: the same floating camera bubble as CamFrame 0.9.0, as a smaller native
app. It installs beside CamFrame 0.9.0 and keeps its own settings, copying 0.9.0's settings once on
its first start. CamFrame 0.9.0 stays the main download.

## Which file to download

- **Windows:** `CamFrame-Rust-Setup-0.1.0-Windows-x64.exe` installs it for your user only, no
  administrator needed. `CamFrame-Rust-Portable-0.1.0-Windows-x64.exe` runs without installing.
- **Mac with Apple Silicon (M1 or newer):** `CamFrame-Rust-0.1.0-macOS-arm64-beta.dmg`.
- **Mac with Intel:** `CamFrame-Rust-0.1.0-macOS-x64-beta.dmg`.
- The `.zip` files hold the same Mac app. `SHA256SUMS.txt` lists each file's checksum.

## Before you start

- The downloads are not signed. Windows SmartScreen may say "Windows protected your PC": choose
  **More info**, then **Run anyway**. macOS blocks the first start: open System Settings → Privacy
  & Security and press **Open Anyway** next to "CamFrame Rust".
- The Mac app is a beta: it was checked on GitHub's Mac machines, not yet on a person's Mac.
- Only one CamFrame app at a time can use the Prompter link.
- Known issue: during a live stream or recording the sound can feel slightly behind the camera.
  This is being looked at for the next version.
