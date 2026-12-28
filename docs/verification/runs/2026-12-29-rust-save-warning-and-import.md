# CamFrame Rust checks on 29 December 2026

Linux tests use GPUI test windows and real files in a temporary folder. No Windows or macOS
desktop and no physical camera was part of these checks. GitHub builds and tests both systems on the pull request.

## Changes that are not saved

- `a_failed_save_warns_in_every_tab_and_is_tried_again` puts a folder where the settings file belongs.
  The warning shows in Camera, Style and Scenes, the app plans the next try, and the warning goes
  after a save that works. An import result and the warning are said together.
- `save_notice_lasts_until_success` checks that a screen reader hears the warning once.
- `blocked_rename_requires_a_fresh_spare` simulates the blocked rename of Windows and a write that
  stops halfway. The old settings stay readable. A real program that holds the file was not tried.

## Importing Scenes

`import_result_names_the_limit_and_what_to_do` and `import_counts_additions_replacements_and_skips`
check a full import, a partial one, one without any room, and a file with more than six Scenes.
The shared 0.9.0 cases in `scene_import_contract` pass unchanged.

## Full screen without a reported screen

`full_screen_moves_only_to_a_reported_screen` checks that the camera stays in place, and that it
fills a screen that comes back.

## Result

Rust formatting and Clippy passed. Rust passed 178 tests and ignored the manual timing probe.
Not seen by a person: how the warning looks in Settings at the smallest camera size.
