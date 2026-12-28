//! Camera framing: the zoom and crop origin of the video inside the camera surface. Positions are
//! percentages of the video; zoom is a percentage from 100 to 250. Panning uses the same crop as drawing.
//!
//! 0.9.0 drew framing with CSS (`object-position` plus a scale around the same origin, and the
//! mirror flip around that origin too), so a mirrored, off-centre origin could uncover an edge of
//! the camera surface (known gap KG-10). Here the visible part of the video is cut out first and
//! the cut-out is mirrored as a whole, so the surface is always covered.

use crate::js;
use crate::settings::{CAMERA_ZOOM_MAX, CAMERA_ZOOM_MIN, CameraPosition};

const CAMERA_ZOOM_STEP: f64 = 5.0;

/// Double-click resets framing to this.
pub fn centered_framing() -> (CameraPosition, u32) {
    (CameraPosition { x: 50.0, y: 50.0 }, CAMERA_ZOOM_MIN)
}

/// The part of a `source` frame (pixels) shown on a `surface` of the given size: the video covers
/// the surface (cropped to its aspect at `position`), then zooms around the same point.
pub fn visible_source_rect(
    source: (u32, u32),
    surface: (f64, f64),
    position: CameraPosition,
    zoom: u32,
) -> (f64, f64, f64, f64) {
    let crop = Crop::new(source, surface, zoom);
    let left = crop.travel.0 * (position.x.clamp(0., 100.) / 100.);
    let top = crop.travel.1 * (position.y.clamp(0., 100.) / 100.);
    (left, top, crop.width, crop.height)
}

/// Visible size and available travel in source pixels.
struct Crop {
    width: f64,
    height: f64,
    travel: (f64, f64),
    scale: f64,
}

impl Crop {
    fn new(source: (u32, u32), surface: (f64, f64), zoom: u32) -> Self {
        let (w, h) = (f64::from(source.0.max(1)), f64::from(source.1.max(1)));
        let (sw, sh) = (surface.0.max(1.), surface.1.max(1.));
        let scale = (sw / w).max(sh / h) * (f64::from(zoom.clamp(CAMERA_ZOOM_MIN, CAMERA_ZOOM_MAX)) / 100.);
        let width = (sw / scale).min(w);
        let height = (sh / scale).min(h);
        Self { width, height, travel: (w - width, h - height), scale }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct FramingView {
    pub source: (u32, u32),
    pub surface: (f64, f64),
    pub mirrored: bool,
    pub zoom: u32,
}

pub fn camera_position_after_drag(position: CameraPosition, delta: (f64, f64), view: FramingView) -> CameraPosition {
    let crop = Crop::new(view.source, view.surface, view.zoom);
    let pan = |start: f64, movement: f64, travel: f64| {
        let distance = travel * crop.scale;
        if distance < 1e-8 || movement == 0. { start } else { (start + movement * 100. / distance).clamp(0., 100.) }
    };
    CameraPosition {
        x: pan(position.x, if view.mirrored { delta.0 } else { -delta.0 }, crop.travel.0),
        y: pan(position.y, -delta.1, crop.travel.1),
    }
}

/// Keep the press point through edge clamps. Only a new view changes the anchor.
pub struct FramingDrag {
    start: (f64, f64),
    last: (f64, f64),
    position: CameraPosition,
    view: FramingView,
}

impl FramingDrag {
    pub fn new(start: (f64, f64), position: CameraPosition, view: FramingView) -> Self {
        Self { start, last: start, position, view }
    }

    pub fn update(&mut self, point: (f64, f64), position: CameraPosition, view: FramingView) -> CameraPosition {
        if self.view != view {
            *self = Self::new(self.last, position, view);
        }
        self.last = point;
        camera_position_after_drag(self.position, (point.0 - self.start.0, point.1 - self.start.1), view)
    }
}

/// `cameraZoomAfterWheel`: 5% per wheel step, in towards a negative delta.
pub fn camera_zoom_after_wheel(zoom: u32, delta_y: f64) -> u32 {
    if delta_y == 0.0 || !delta_y.is_finite() {
        return zoom;
    }
    let step = if delta_y < 0.0 { CAMERA_ZOOM_STEP } else { -CAMERA_ZOOM_STEP };
    js::round(js::clamp(f64::from(zoom) + step, f64::from(CAMERA_ZOOM_MIN), f64::from(CAMERA_ZOOM_MAX))) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const CENTRE: CameraPosition = CameraPosition { x: 50.0, y: 50.0 };

    #[test]
    fn a_square_surface_crops_the_middle_of_a_wide_frame() {
        let (left, top, width, height) = visible_source_rect((1280, 720), (288.0, 288.0), CENTRE, 100);
        assert_eq!((left, top, width, height), (280.0, 0.0, 720.0, 720.0));
    }

    #[test]
    fn the_visible_part_always_stays_inside_the_frame() {
        for x in [0.0, 13.7, 50.0, 100.0] {
            for zoom in [100, 180, 250] {
                let position = CameraPosition { x, y: 100.0 - x };
                let (left, top, width, height) = visible_source_rect((1280, 720), (216.0, 288.0), position, zoom);
                assert!(left >= 0.0 && top >= 0.0, "{x} {zoom}");
                assert!(left + width <= 1280.0 + 1e-9 && top + height <= 720.0 + 1e-9, "{x} {zoom}");
            }
        }
    }

    #[test]
    fn zoom_stays_on_the_framing_point() {
        let corner = CameraPosition { x: 0.0, y: 0.0 };
        let (left, top, width, _) = visible_source_rect((1000, 1000), (100.0, 100.0), corner, 200);
        assert_eq!((left, top, width), (0.0, 0.0, 500.0));
    }

    #[test]
    fn drag_tracks_the_picked_point_to_both_edges_and_back() {
        for source in [(1280, 720), (640, 480), (720, 1280)] {
            for size in [288., 4320.] {
                for surface in [(size, size), (size * 0.75, size), (size, size * 0.5625)] {
                    for zoom in [100, 110, 200, 250] {
                        for mirrored in [false, true] {
                            check_drag(FramingView { source, surface, mirrored, zoom });
                        }
                    }
                }
            }
        }
    }

    fn check_drag(view: FramingView) {
        let FramingView { source, surface, mirrored, zoom } = view;
        let (left, top, w, h) = visible_source_rect(source, surface, CENTRE, zoom);
        let sign = if mirrored { -1. } else { 1. };
        // Start away from the centre. Project the picked source point back onto the screen.
        let picked = (left + (0.5 - sign * 0.1) * w, top + 0.6 * h);

        let mut drag = FramingDrag::new((0., 0.), CENTRE, view);
        let mut position = CENTRE;
        for d in [1., 3., 10., 50., 500., 50000., 60000., 10., 0., -10., -50000., -60000., -3., 0.] {
            position = drag.update((d, d), position, view);
            let next = crate::settings::Settings::default()
                .with_patch(&serde_json::json!({"cameraPosition":position}))
                .camera_position;
            let (x, y, _, _) = visible_source_rect(source, surface, next, zoom);
            assert!(x >= 0. && y >= 0. && x + w <= source.0 as f64 + 1e-8 && y + h <= source.1 as f64 + 1e-8);
            let dx = ((picked.0 - x) / w - (0.5 - sign * 0.1)) * sign * surface.0;
            let dy = ((picked.1 - y) / h - 0.6) * surface.1;
            for (actual, limit, value) in [(dx, left * surface.0 / w, next.x), (dy, top * surface.1 / h, next.y)] {
                assert!(
                    (actual - d.clamp(-limit, limit)).abs() < 1.,
                    "{source:?} {surface:?} {zoom} {mirrored} {d} -> {actual}"
                );
                if limit < 1e-8 {
                    assert_eq!(value, 50.);
                } else if d.abs() >= limit {
                    assert!(value == 0. || value == 100.);
                }
            }
        }
    }

    #[test]
    fn wheel_and_source_changes_continue_from_the_last_pointer() {
        let mut view = FramingView { source: (1280, 720), surface: (288., 288.), zoom: 100, mirrored: false };
        let mut drag = FramingDrag::new((10., 20.), CENTRE, view);
        let mut position = drag.update((30., 20.), CENTRE, view);
        for (zoom, source, x) in [(110, (1280, 720), 35.), (110, (640, 480), 40.)] {
            view.zoom = zoom;
            view.source = source;
            let expected = camera_position_after_drag(position, (5., 0.), view);
            position = drag.update((x, 20.), position, view);
            assert_eq!(position, expected);
        }
    }

    #[test]
    fn square_pan_ratios() {
        for zoom in [100, 110, 200] {
            let surface = (288., 288.);
            let source = (1280, 720);
            let next =
                camera_position_after_drag(CENTRE, (10., 0.), FramingView { source, surface, mirrored: false, zoom });
            let (left, _, w, _) = visible_source_rect(source, surface, CENTRE, zoom);
            let (x, _, _, _) = visible_source_rect(source, surface, next, zoom);
            assert!(((left - x) * 288. / w - 10.).abs() < 0.001);
        }
    }

    #[test]
    fn precise_positions_survive_preferences_scenes_and_link_status() {
        use crate::settings::{Settings, preferences_from_document};
        use serde_json::json;
        for x in [33.3, 33.33333] {
            let settings = Settings::default().with_patch(&json!({"cameraPosition":{"x":x,"y":66.7}}));
            let (saved, _) = crate::scenes::save_look(&settings, "Desk", "desk").unwrap();
            let loaded = preferences_from_document(Some(&json!(saved).to_string()));
            assert_eq!(loaded.camera_position.x, x);
            assert_eq!(loaded.presets[0].settings, loaded.scene_settings());
            assert_eq!(crate::prompter::look(&loaded)["cameraPosition"]["x"], x);
            assert_eq!(crate::prompter::look(&loaded), crate::prompter::look(&settings));
        }
    }

    #[test]
    fn the_wheel_zooms_in_steps() {
        assert_eq!(camera_zoom_after_wheel(100, -1.0), 105);
        assert_eq!(camera_zoom_after_wheel(100, 3.0), 100);
        assert_eq!(camera_zoom_after_wheel(250, -1.0), 250);
    }
}
