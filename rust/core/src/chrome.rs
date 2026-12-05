//! Shared measurements from CamFrame 0.9.0's `src/overlay.css`.
use crate::geometry::Rect;
use crate::settings::OVERLAY_CHROME;

/// Six equally flexible buttons, 4 px padding and five 2 px gaps. The icons must never
/// make a small Portrait toolbar wider than its own hit area.
pub fn toolbar_button_width(toolbar_width: f64) -> f64 {
    ((toolbar_width - 8.0 - 10.0) / 6.0).clamp(0.0, 36.0)
}

/// The panel never enlarges the native window. Its content scrolls inside the available height.
pub fn settings_bounds(window_width: u32, window_height: u32, fullscreen: bool, reserve: u32) -> Rect {
    let camera_left = if fullscreen { 0 } else { i64::from(OVERLAY_CHROME.left) };
    let camera_width = i64::from(window_width) - 2 * camera_left;
    let width = 240.min((camera_width - 28).max(1));
    let top = 76 + i64::from(reserve);
    Rect::new(camera_left + (camera_width - width) / 2, top, width, (i64::from(window_height) - top).max(1))
}

/// Map a pointer on a range input to its value.
pub fn slider_value(panel: Rect, x: f64, min: u32, max: u32) -> u32 {
    let share = ((x - panel.x as f64 - 17.0) / (panel.width as f64 - 34.0)).clamp(0.0, 1.0);
    (f64::from(min) + share * f64::from(max - min)).round() as u32
}

/// What a left press on the settings scrollbar does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackPress {
    /// The press hit the thumb; holds the pointer's distance from the thumb's top edge.
    Grab(f32),
    /// The press hit an arrow or the empty track; holds the change to the scroll offset.
    ScrollBy(f32),
}

/// The Inline settings scrollbar: a track between optional arrow buttons, and a thumb.
///
/// Offsets follow GPUI: `0` is the top, `-max_scroll` the bottom. Positions are pixels
/// from the top of the scroll area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollTrack {
    height: f32,
    max_scroll: f32,
    arrows: f32,
}

impl ScrollTrack {
    const MIN_THUMB: f32 = 18.0;
    const ARROW_STEP: f32 = 20.0;

    /// `height` is the visible scroll area, `max_scroll` how far its content can move,
    /// and `arrows` the extent of each arrow button (0 when the platform draws none).
    pub fn new(height: f32, max_scroll: f32, arrows: f32) -> Self {
        Self { height: height.max(1.0), max_scroll: max_scroll.max(0.0), arrows }
    }

    /// Whether the content is taller than the area, so a thumb is drawn and can be grabbed.
    pub fn scrolls(&self) -> bool {
        self.max_scroll > 0.0
    }

    fn track(&self) -> f32 {
        (self.height - self.arrows * 2.0).max(1.0)
    }

    /// The thumb's length: proportional to the visible share, never below 18 px or past the track.
    pub fn thumb(&self) -> f32 {
        let track = self.track();
        (track * self.height / (self.height + self.max_scroll)).max(Self::MIN_THUMB).min(track)
    }

    /// The thumb's top edge for a scroll `offset`.
    pub fn thumb_top(&self, offset: f32) -> f32 {
        let travel = if self.scrolls() { -offset / self.max_scroll * (self.track() - self.thumb()) } else { 0.0 };
        self.arrows + travel
    }

    /// Classify a press at `local` while the thumb is drawn for `offset`.
    pub fn press(&self, local: f32, offset: f32) -> TrackPress {
        let top = self.thumb_top(offset);
        if self.scrolls() && local >= top && local <= top + self.thumb() {
            return TrackPress::Grab(local - top);
        }
        let delta = if local < self.arrows {
            Self::ARROW_STEP
        } else if local > self.height - self.arrows {
            -Self::ARROW_STEP
        } else if local < top {
            self.height
        } else {
            -self.height
        };
        TrackPress::ScrollBy(delta)
    }

    /// Apply a `ScrollBy` delta to the current offset, kept inside the content.
    pub fn scroll_by(&self, offset: f32, delta: f32) -> f32 {
        (offset + delta).clamp(-self.max_scroll, 0.0)
    }

    /// The offset that puts the grabbed thumb under a pointer at `local`.
    pub fn drag(&self, local: f32, grab: f32) -> f32 {
        let share = ((local - self.arrows - grab) / (self.track() - self.thumb()).max(1.0)).clamp(0.0, 1.0);
        -share * self.max_scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_shows_the_visible_share() {
        let track = ScrollTrack::new(300.0, 300.0, 0.0);
        assert_eq!(track.thumb(), 150.0);
        assert_eq!(track.thumb_top(0.0), 0.0);
        assert_eq!(track.thumb_top(-300.0), 150.0);
    }

    #[test]
    fn thumb_stays_grabbable_on_long_content() {
        assert_eq!(ScrollTrack::new(300.0, 100_000.0, 0.0).thumb(), 18.0);
    }

    #[test]
    fn thumb_never_outgrows_a_tiny_track() {
        let track = ScrollTrack::new(40.0, 500.0, 17.0);
        assert_eq!(track.thumb(), 6.0);
    }

    #[test]
    fn no_overflow_means_no_thumb_and_no_scrolling() {
        let track = ScrollTrack::new(300.0, -5.0, 0.0);
        assert!(!track.scrolls());
        assert_eq!(track.thumb(), 300.0);
        assert_eq!(track.thumb_top(-50.0), 0.0);
        assert_eq!(track.press(10.0, 0.0), TrackPress::ScrollBy(-300.0));
        assert_eq!(track.scroll_by(0.0, -300.0), 0.0);
        assert_eq!(track.drag(200.0, 0.0), 0.0);
    }

    #[test]
    fn windows_arrows_step_twenty_pixels() {
        let track = ScrollTrack::new(300.0, 300.0, 17.0);
        assert_eq!(track.thumb_top(0.0), 17.0);
        assert_eq!(track.press(5.0, -100.0), TrackPress::ScrollBy(20.0));
        assert_eq!(track.press(295.0, -100.0), TrackPress::ScrollBy(-20.0));
    }

    #[test]
    fn empty_track_pages_by_one_height() {
        let track = ScrollTrack::new(300.0, 600.0, 0.0);
        let offset = -300.0;
        let top = track.thumb_top(offset);
        assert_eq!(track.press(top - 1.0, offset), TrackPress::ScrollBy(300.0));
        assert_eq!(track.press(top + track.thumb() + 1.0, offset), TrackPress::ScrollBy(-300.0));
        assert_eq!(track.scroll_by(-100.0, 300.0), 0.0);
        assert_eq!(track.scroll_by(-500.0, -300.0), -600.0);
    }

    #[test]
    fn pressing_the_thumb_grabs_it_where_it_was_hit() {
        let track = ScrollTrack::new(300.0, 300.0, 0.0);
        assert_eq!(track.press(160.0, -300.0), TrackPress::Grab(10.0));
    }

    #[test]
    fn drag_stops_at_both_ends() {
        let track = ScrollTrack::new(300.0, 300.0, 17.0);
        assert_eq!(track.drag(-50.0, 0.0), 0.0);
        assert_eq!(track.drag(1_000.0, 0.0), -300.0);
    }

    #[test]
    fn dragging_a_grabbed_thumb_keeps_the_offset() {
        let track = ScrollTrack::new(300.0, 900.0, 17.0);
        for offset in [0.0, -120.0, -450.0, -900.0] {
            let top = track.thumb_top(offset);
            let TrackPress::Grab(grab) = track.press(top + 4.0, offset) else { panic!("thumb not hit") };
            assert!((track.drag(top + 4.0, grab) - offset).abs() < 0.001, "offset {offset}");
        }
    }
}
