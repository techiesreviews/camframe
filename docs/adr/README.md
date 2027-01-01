# Architecture decision records

Record durable product and technical decisions here as numbered Markdown files.

Use the filename format `NNNN-short-decision-title.md` and include:

- Status
- Context
- Decision
- Consequences

Do not rewrite accepted decisions silently. Add a new ADR that supersedes the earlier one.

ADRs explain what CamFrame has committed to. They are not experiment diaries. Put attempted, rejected, failed, or inconclusive approaches in `docs/experiments/`, and put concrete test executions in `docs/verification/runs/`.

## Proposed roadmap decisions

- [`0012-add-versioned-overlay-onboarding.md`](0012-add-versioned-overlay-onboarding.md)
- [`0016-use-contextual-onboarding-coach-marks.md`](0016-use-contextual-onboarding-coach-marks.md)
- [`0017-reveal-onboarding-features-only-after-user-action.md`](0017-reveal-onboarding-features-only-after-user-action.md)
- [`0018-position-onboarding-above-the-toolbar.md`](0018-position-onboarding-above-the-toolbar.md)
- [`0019-reserve-native-space-above-onboarding.md`](0019-reserve-native-space-above-onboarding.md)
- [`0020-use-segmented-onboarding-progress.md`](0020-use-segmented-onboarding-progress.md)
- [`0021-exit-framing-before-dismissing-onboarding.md`](0021-exit-framing-before-dismissing-onboarding.md)
- [`0022-open-settings-after-coach-mark-paints.md`](0022-open-settings-after-coach-mark-paints.md)
- [`0023-use-live-handoff-demos-for-shape-and-framing.md`](0023-use-live-handoff-demos-for-shape-and-framing.md)
- [`0024-bridge-live-accessibility-preferences.md`](0024-bridge-live-accessibility-preferences.md)
- [`0025-remove-the-unreachable-controller.md`](0025-remove-the-unreachable-controller.md)
- [`0026-use-one-stable-camera-quality.md`](0026-use-one-stable-camera-quality.md)
- [`0027-pin-the-release-toolchain.md`](0027-pin-the-release-toolchain.md)
- [`0028-prefer-smooth-camera-modes-without-frame-rate-limits.md`](0028-prefer-smooth-camera-modes-without-frame-rate-limits.md)
- [`0029-remove-the-unapplied-compositor-mask.md`](0029-remove-the-unapplied-compositor-mask.md)
- [`0030-deep-modules-behind-injected-adapters.md`](0030-deep-modules-behind-injected-adapters.md)
- [`0031-add-an-opt-in-local-prompter-link.md`](0031-add-an-opt-in-local-prompter-link.md)
- [`0032-add-a-toolbar-shortcut-for-the-prompter-link.md`](0032-add-a-toolbar-shortcut-for-the-prompter-link.md)
- [`0033-trust-the-prompters-preview-origin.md`](0033-trust-the-prompters-preview-origin.md)
- [`0034-hold-a-version-tag-until-its-run-says-go.md`](0034-hold-a-version-tag-until-its-run-says-go.md)
- [`0035-prompter-link-exact-layouts-and-layout-scenes.md`](0035-prompter-link-exact-layouts-and-layout-scenes.md)
- [`0036-draw-no-scene-name-on-the-camera.md`](0036-draw-no-scene-name-on-the-camera.md)
- [`0037-scenes-tab-with-autosave-and-undo.md`](0037-scenes-tab-with-autosave-and-undo.md)
- [`0038-keep-absolute-positions-and-heal-a-lost-overlay.md`](0038-keep-absolute-positions-and-heal-a-lost-overlay.md)
- [`0039-save-preferences-in-one-step-and-keep-a-last-good-copy.md`](0039-save-preferences-in-one-step-and-keep-a-last-good-copy.md)
- [`0040-keep-the-prompter-link-open-as-a-public-interface.md`](0040-keep-the-prompter-link-open-as-a-public-interface.md)
- [`0041-rebuild-camframe-in-rust-beside-0-9-0.md`](0041-rebuild-camframe-in-rust-beside-0-9-0.md)
- [`0042-rust-test-downloads-and-native-controls.md`](0042-rust-test-downloads-and-native-controls.md)
- [`0043-reset-the-unreleased-rust-camera-frame-once.md`](0043-reset-the-unreleased-rust-camera-frame-once.md)
- [`0044-keep-unreadable-preferences-in-place.md`](0044-keep-unreadable-preferences-in-place.md)
- [`0045-retain-preferences-load-reasons.md`](0045-retain-preferences-load-reasons.md)
- [`0046-release-the-rust-app-by-its-own-tag.md`](0046-release-the-rust-app-by-its-own-tag.md)
- [`0047-make-a-test-build-of-dev-after-every-merge.md`](0047-make-a-test-build-of-dev-after-every-merge.md)
- [`0048-fail-an-electron-build-that-does-not-match-its-source.md`](0048-fail-an-electron-build-that-does-not-match-its-source.md)
- [`0049-let-the-keyboard-operate-the-rust-overlay.md`](0049-let-the-keyboard-operate-the-rust-overlay.md)
- [`0050-run-one-camframe-at-a-time.md`](0050-run-one-camframe-at-a-time.md)
- [`0051-wait-for-the-same-camera.md`](0051-wait-for-the-same-camera.md)
- [`0052-open-the-guide-only-from-help.md`](0052-open-the-guide-only-from-help.md)
- [`0053-retire-electron.md`](0053-retire-electron.md)
- [`0054-keep-the-frame-of-people-who-come-from-0-9-0.md`](0054-keep-the-frame-of-people-who-come-from-0-9-0.md)
- [`0055-say-when-preferences-are-not-saved.md`](0055-say-when-preferences-are-not-saved.md)
- [`0056-reuse-verified-test-builds.md`](0056-reuse-verified-test-builds.md)
- [`0013-establish-overlay-accessibility-contract.md`](0013-establish-overlay-accessibility-contract.md)
- [`0014-add-scoped-custom-frame-effects.md`](0014-add-scoped-custom-frame-effects.md)
- [`0015-sign-releases-before-enabling-updates.md`](0015-sign-releases-before-enabling-updates.md)
