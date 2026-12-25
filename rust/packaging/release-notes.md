# CamFrame Rust 0.1.2

CamFrame rebuilt in Rust: the same floating camera bubble as CamFrame 0.9.0, as a smaller native
app. It installs beside CamFrame 0.9.0 and keeps its own settings, copying 0.9.0's settings once on
its first start. CamFrame 0.9.0 stays the main download.

## What is new

- CamFrame Rust runs once. If you start it again, the running camera shows, also when it was hidden.
  Two copies can no longer save over each other's settings.
- Every control works with the keyboard. Tab walks through the controls, Enter or Space presses one,
  and the arrow keys move the camera. Escape closes what is open.
- The control you are on has an orange mark.
- CamFrame gives screen readers a short message when the camera, the Scene, the position or the size
  changes. Nobody has tried this with a real screen reader yet.

Known issue: at the highest quality (2160p) or in Full screen, the picture can still be a few frames
behind the sound, more on a slower computer.

Close CamFrame Rust 0.1.1 before you start this version. The old version does not know the new rule
and can still run beside it.

## Which file to download

- **Windows:** `CamFrame-Rust-Setup-0.1.2-Windows-x64.exe` installs it for your user only, no
  administrator needed. `CamFrame-Rust-Portable-0.1.2-Windows-x64.exe` runs without installing.
- **Mac with Apple Silicon (M1 or newer):** `CamFrame-Rust-0.1.2-macOS-arm64-beta.dmg`.
- **Mac with Intel:** `CamFrame-Rust-0.1.2-macOS-x64-beta.dmg`.
- The `.zip` files hold the same Mac app. `SHA256SUMS.txt` lists each file's checksum.

## Before you start

- The downloads are not signed. Windows SmartScreen may say "Windows protected your PC": choose
  **More info**, then **Run anyway**. macOS blocks the first start: open System Settings → Privacy
  & Security and press **Open Anyway** next to "CamFrame Rust".
- The Mac app is a beta: it was checked on GitHub's Mac machines, not yet on a person's Mac.
- Only one CamFrame app at a time can use the Prompter link.
