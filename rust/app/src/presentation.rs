//! One native camera window moves between Compact and Full screen; capture is never restarted.
use super::*;

#[derive(Default)]
pub(super) struct Presentation {
    pub fullscreen: bool,
    pub applied_on_top: Option<bool>,
    pub compact: Option<Rect>,
    // A placed Scene changes the return target, but a later unplaced Scene still uses this origin.
    // A cue or shape that picks a new Compact place clears it.
    pub before_fullscreen: Option<Point>,
    pub transition: Option<(Rect, Rect, Instant)>,
    pub surface_transition: Option<(f64, Instant)>,
    pub toolbar: camframe_core::interaction::FullscreenToolbar,
    areas: Vec<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CameraLayout {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

impl Presentation {
    pub fn capture_bounds(&self, fallback: Rect) -> Option<Rect> {
        (self.fullscreen || self.surface_transition.is_some()).then(|| {
            self.transition.map_or(fallback, |(from, to, _)| Rect {
                width: from.width.max(to.width),
                height: from.height.max(to.height),
                ..to
            })
        })
    }

    pub fn change_mode(&mut self, fullscreen: bool, reduced_motion: bool, now: Instant) {
        if fullscreen == self.fullscreen {
            return;
        }
        let compact = self.compactness(now);
        self.fullscreen = fullscreen;
        self.surface_transition = (!reduced_motion).then_some((compact, now));
    }

    fn compactness(&self, now: Instant) -> f64 {
        let target = if self.fullscreen { 0.0 } else { 1.0 };
        let Some((from, start)) = self.surface_transition else { return target };
        let progress =
            now.saturating_duration_since(start).as_secs_f64() * 1000.0 / geometry::OVERLAY_BOUNDS_TRANSITION_MS as f64;
        from + (target - from) * surface_easing(progress)
    }

    pub fn camera_layout(
        &self,
        viewport: (f32, f32),
        shape: Shape,
        size: u32,
        reserve: u32,
        now: Instant,
    ) -> CameraLayout {
        let (width, height) = dimensions_for(shape, size);
        let compact = self.compactness(now) as f32;
        // CSS interpolates fixed Compact dimensions against 100% of the *current* viewport.
        // Using only the target window size makes exit snap small before the window shrinks.
        let width = width as f32 * compact + viewport.0 * (1.0 - compact);
        let height = height as f32 * compact + viewport.1 * (1.0 - compact);
        let (compact_width, compact_height) = dimensions_for(shape, size);
        let radius_share = geometry::corner_radius(shape, size) as f32 / compact_width.min(compact_height) as f32;
        CameraLayout {
            left: OVERLAY_CHROME.left as f32 * compact,
            top: (OVERLAY_CHROME.top + reserve) as f32 * compact,
            width,
            height,
            radius: width.min(height) * radius_share * compact,
        }
    }
}

/// 0.9.0's camera CSS uses cubic-bezier(0.65, 0, 0.35, 1), independently of the window curve.
fn surface_easing(progress: f64) -> f64 {
    let progress = progress.clamp(0.0, 1.0);
    if progress == 0.0 || progress == 1.0 {
        return progress;
    }
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..24 {
        let t = (low + high) / 2.0;
        let x = 3.0 * (1.0 - t).powi(2) * t * 0.65 + 3.0 * (1.0 - t) * t * t * 0.35 + t * t * t;
        if x < progress { low = t } else { high = t }
    }
    let t = (low + high) / 2.0;
    3.0 * (1.0 - t) * t * t + t * t * t
}

impl BubbleOverlay {
    pub(super) fn sync_window_level(&mut self, window: &Window) {
        let p = &mut self.presentation;
        let exiting = p.surface_transition.is_some() || (p.before_fullscreen.is_some() && p.transition.is_some());
        let on_top = p.fullscreen || exiting || self.settings.always_on_top;
        if p.applied_on_top != Some(on_top) {
            platform::set_always_on_top(window, on_top);
            p.applied_on_top = Some(on_top);
        }
        if !p.fullscreen && !exiting {
            p.before_fullscreen = None;
        }
    }

    pub(super) fn change_mode(&mut self, fullscreen: bool, window: &Window, cx: &App) {
        if fullscreen != self.presentation.fullscreen {
            self.presentation.applied_on_top = None;
        }
        self.presentation.change_mode(fullscreen, cx.reduce_motion(), Instant::now());
        if cx.reduce_motion() {
            self.presentation.transition = None;
        }
        self.sync_window_level(window);
    }

    pub(super) fn tick_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, start)) = self.presentation.surface_transition {
            if start.elapsed().as_millis() >= u128::from(geometry::OVERLAY_BOUNDS_TRANSITION_MS) {
                self.presentation.surface_transition = None;
                self.sync_capture_view(window, cx);
            }
            cx.notify();
        }
        if let Some((from, to, start)) = self.presentation.transition {
            let progress =
                (start.elapsed().as_secs_f64() * 1000.0 / geometry::OVERLAY_BOUNDS_TRANSITION_MS as f64).min(1.0);
            platform::set_bounds(window, geometry::interpolate_bounds(from, to, progress), cx);
            if progress >= 1.0 {
                self.presentation.transition = None;
                self.sync_capture_view(window, cx);
            }
            cx.notify();
        }
        self.sync_window_level(window);
        let (areas, primary) = work_areas(cx);
        if areas != self.presentation.areas && self.presentation.transition.is_none() {
            self.presentation.areas = areas.clone();
            if !self.presentation.fullscreen {
                let current = self.guide_base_bounds(window);
                let healed = geometry::restore_compact(current, &areas, primary, self.settings.prompter_margin);
                if healed != current {
                    platform::set_bounds(window, self.with_guide_bounds(healed), cx);
                    self.last_origin = Some(healed.origin());
                    self.settings.position = Some(healed.origin());
                    self.save_now();
                }
            } else if let Some(target) =
                fullscreen_target(&areas, window.display(cx).map(|display| rect_of(display.bounds())), primary)
            {
                platform::set_bounds(window, target, cx);
                self.sync_capture_view(window, cx);
            }
        }
    }

    pub(super) fn move_to(&mut self, target: Rect, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.presentation.transition = None;
            platform::set_bounds(window, target, cx);
        } else {
            self.presentation.transition = Some((self.current_bounds(window), target, Instant::now()));
        }
        self.last_origin = Some(target.origin());
        cx.notify();
    }

    pub(super) fn set_fullscreen(&mut self, fullscreen: bool, window: &mut Window, cx: &mut Context<Self>) {
        if fullscreen {
            self.finish_guide(window, cx);
        }
        if fullscreen == self.presentation.fullscreen {
            return;
        }
        if self.settings_tab.is_some() {
            self.toggle_settings(window, cx);
        }
        self.framing = false;
        let target = if fullscreen {
            let compact = self.presentation.transition.map_or_else(|| self.current_bounds(window), |(_, to, _)| to);
            self.presentation.before_fullscreen = Some(compact.origin());
            self.presentation.compact = Some(compact);
            window.display(cx).map(|display| rect_of(display.bounds())).unwrap_or(work_areas(cx).1)
        } else {
            let (areas, primary) = work_areas(cx);
            geometry::restore_compact(
                self.presentation
                    .compact
                    .take()
                    .unwrap_or_else(|| geometry::window_size(self.settings.shape, self.size())),
                &areas,
                primary,
                self.settings.prompter_margin,
            )
        };
        if !self.pinned_position {
            self.settings.position = Some(self.presentation.compact.unwrap_or(target).origin());
            self.save_now();
        }
        self.change_mode(fullscreen, window, cx);
        // The hover toolbar can disappear after activation. Keep Escape routed to the root.
        self.focus.focus(window, cx);
        if fullscreen {
            window.activate_window();
        }
        self.presentation.toolbar.show(self.now_ms());
        self.set_overlay_visible(true, window, cx);
        self.announcer.say(if fullscreen { "Full screen on" } else { "Full screen off" });
        self.move_to(target, window, cx);
        self.sync_capture_view(window, cx);
    }
}

/// Where Full screen goes when the screens change. Without a reported screen it stays where it is.
fn fullscreen_target(areas: &[Rect], display: Option<Rect>, primary: Rect) -> Option<Rect> {
    (!areas.is_empty()).then(|| display.unwrap_or(primary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_screen_moves_only_to_a_reported_screen() {
        let left = Rect { x: 0, y: 0, width: 1920, height: 1080 };
        let right = Rect { x: 1920, ..left };
        assert_eq!(fullscreen_target(&[], Some(right), left), None);
        assert_eq!(fullscreen_target(&[left, right], Some(right), left), Some(right));
        assert_eq!(fullscreen_target(&[left], None, left), Some(left));
    }

    #[test]
    fn entering_fullscreen_keeps_the_starting_surface_then_morphs_it() {
        let start = Instant::now();
        let mut presentation = Presentation::default();
        presentation.change_mode(true, false, start);
        let surface = presentation.camera_layout((324.0, 390.0), Shape::Circle, 288, 0, start);
        assert!((surface.left - 18.0).abs() < 1.0, "camera must not jump to the window edge");
        assert!((surface.top - 84.0).abs() < 1.0);
        assert!((surface.radius - 144.0).abs() < 1.0, "circle must not snap square");
        // Samples from unchanged 0.9.0 CSS in Chromium, with the window on its cubic curve.
        for (ms, viewport, left, top, width, height) in [
            (70, (424.0, 433.0), 16.7257, 78.0531, 297.625, 298.25),
            (140, (1122.0, 735.0), 9.0, 42.0, 705.0, 511.5),
            (210, (1820.0, 1037.0), 1.27434, 5.94692, 1711.53, 983.969),
            (280, (1920.0, 1080.0), 0.0, 0.0, 1920.0, 1080.0),
        ] {
            let surface =
                presentation.camera_layout(viewport, Shape::Circle, 288, 0, start + Duration::from_millis(ms));
            for (actual, expected) in
                [(surface.left, left), (surface.top, top), (surface.width, width), (surface.height, height)]
            {
                assert!((actual - expected).abs() < 0.03, "{ms} ms: {surface:?}");
            }
        }
        let halfway = start + Duration::from_millis(140);
        let before = presentation.camera_layout((1122.0, 735.0), Shape::Circle, 288, 0, halfway);
        presentation.change_mode(false, false, halfway);
        assert_eq!(
            presentation.camera_layout((1122.0, 735.0), Shape::Circle, 288, 0, halfway),
            before,
            "reversal stays continuous"
        );
    }

    #[test]
    fn exiting_fullscreen_keeps_the_full_surface_at_the_start() {
        let start = Instant::now();
        let mut presentation = Presentation { fullscreen: true, ..Default::default() };
        presentation.change_mode(false, false, start);
        let full = Rect::new(0, 0, 1920, 1080);
        let compact = Rect::new(120, 140, 324, 390);
        presentation.transition = Some((full, compact, start));
        assert_eq!(
            presentation.capture_bounds(compact).map(|bounds| (bounds.width, bounds.height)),
            Some((1920, 1080)),
            "keep sharp Full screen frames during exit"
        );
        let surface = presentation.camera_layout((1920.0, 1080.0), Shape::Circle, 288, 0, start);
        assert!((surface.width - 1920.0).abs() < 1.0, "camera must shrink with the window, not snap to 288px");
        assert!(surface.radius < 1.0);
        let halfway =
            presentation.camera_layout((1122.0, 735.0), Shape::Circle, 288, 0, start + Duration::from_millis(140));
        assert!((halfway.width - 705.0).abs() < 0.03);
        assert!((halfway.top - 42.0).abs() < 0.03);
        presentation.change_mode(true, true, start);
        assert!(presentation.surface_transition.is_none(), "reduced motion skips geometry animation");
        assert_eq!(presentation.camera_layout((1920.0, 1080.0), Shape::Circle, 288, 0, start).radius, 0.0);
    }
}
