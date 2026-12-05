# CamFrame Rust 0.1.1

CamFrame rebuilt in Rust: the same floating camera bubble as CamFrame 0.9.0, as a smaller native
app. It installs beside CamFrame 0.9.0 and keeps its own settings, copying 0.9.0's settings once on
its first start. CamFrame 0.9.0 stays the main download.

## What is new

- The picture falls behind the sound less. In 0.1.0, during a live stream or recording, the
  camera picture could fall behind the sound, mostly at high quality or in Full screen. CamFrame
  Rust now takes each camera frame as it arrives and prepares only the newest one, so old frames no
  longer pile up and make the picture late.
- At the highest quality (2160p) or in Full screen, the picture can still be a few frames behind
  the sound, more on a slower computer.

## Which file to download

- **Windows:** `CamFrame-Rust-Setup-0.1.1-Windows-x64.exe` installs it for your user only, no
  administrator needed. `CamFrame-Rust-Portable-0.1.1-Windows-x64.exe` runs without installing.
- **Mac with Apple Silicon (M1 or newer):** `CamFrame-Rust-0.1.1-macOS-arm64-beta.dmg`.
- **Mac with Intel:** `CamFrame-Rust-0.1.1-macOS-x64-beta.dmg`.
- The `.zip` files hold the same Mac app. `SHA256SUMS.txt` lists each file's checksum.

## Before you start

- The downloads are not signed. Windows SmartScreen may say "Windows protected your PC": choose
  **More info**, then **Run anyway**. macOS blocks the first start: open System Settings → Privacy
  & Security and press **Open Anyway** next to "CamFrame Rust".
- The Mac app is a beta: it was checked on GitHub's Mac machines, not yet on a person's Mac.
- Only one CamFrame app at a time can use the Prompter link.
