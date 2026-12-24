//! What the screen reader says about changes the user did not read from the focused control. One
//! live region holds one short sentence. Held keys and repeated notices do not flood it.

use std::collections::HashMap;

/// A held arrow key is announced once, this long after the last step.
pub const SETTLE_MS: f64 = 600.0;

/// A no-break space: a plain one could be trimmed on its way to the screen reader.
const REPEAT_MARK: char = '\u{a0}';

#[derive(Debug, Default)]
pub struct Announcer {
    text: String,
    pending: Option<(String, f64)>,
    watched: HashMap<&'static str, String>,
}

impl Announcer {
    /// The sentence in the live region.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Says `text` now. It replaces a sentence that still waits. A screen reader speaks the live
    /// region only when it changes, so a sentence said twice in a row gets a space it does not read.
    pub fn say(&mut self, text: impl Into<String>) {
        self.pending = None;
        let mut text = text.into();
        if self.text == text {
            text.push(REPEAT_MARK);
        }
        self.text = text;
    }

    /// Says `text` once the steps stop. Each step starts the wait again.
    pub fn say_after_settling(&mut self, text: impl Into<String>, now: f64) {
        self.pending = Some((text.into(), now + SETTLE_MS));
    }

    /// Says a notice from `source` when it appears or changes, and stays quiet while it stands or
    /// clears. Returns true when the live region changed.
    pub fn watch(&mut self, source: &'static str, text: &str) -> bool {
        if self.watched.get(source).map_or("", String::as_str) == text {
            return false;
        }
        self.watched.insert(source, text.to_string());
        if text.is_empty() || self.text.trim_end_matches(REPEAT_MARK) == text {
            return false;
        }
        self.say(text);
        true
    }

    /// Moves a settled sentence into the live region. Returns true when it did.
    pub fn tick(&mut self, now: f64) -> bool {
        match self.pending.take() {
            Some((text, due)) if now >= due => {
                self.say(text);
                true
            }
            waiting => {
                self.pending = waiting;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_is_announced_once_after_the_last_step() {
        let mut announcer = Announcer::default();
        for step in 0..20 {
            announcer.say_after_settling(format!("Size {}", 300 + step * 10), f64::from(step) * 30.0);
            assert!(!announcer.tick(f64::from(step) * 30.0));
        }
        assert!(!announcer.tick(570.0 + SETTLE_MS - 1.0));
        assert!(announcer.tick(570.0 + SETTLE_MS));
        assert_eq!(announcer.text(), "Size 490");
        assert!(!announcer.tick(5000.0));
    }

    #[test]
    fn a_direct_sentence_replaces_one_that_waits() {
        let mut announcer = Announcer::default();
        announcer.say_after_settling("Size 300", 0.0);
        announcer.say("Full screen on");
        assert!(!announcer.tick(5000.0));
        assert_eq!(announcer.text(), "Full screen on");
    }

    #[test]
    fn the_same_sentence_said_again_changes_the_live_region_every_time() {
        let mut announcer = Announcer::default();
        let mut before = String::new();
        for _ in 0..3 {
            announcer.say("Camera shown");
            assert_eq!(announcer.text().trim_end(), "Camera shown");
            assert_ne!(announcer.text(), before);
            before = announcer.text().to_owned();
        }
    }

    #[test]
    fn a_settled_sentence_that_repeats_is_said_again() {
        let mut announcer = Announcer::default();
        announcer.say_after_settling("Camera framing reset", 0.0);
        assert!(announcer.tick(SETTLE_MS));
        let before = announcer.text().to_owned();
        announcer.say_after_settling("Camera framing reset", 1000.0);
        assert!(announcer.tick(1000.0 + SETTLE_MS));
        assert_eq!(announcer.text().trim_end(), "Camera framing reset");
        assert_ne!(announcer.text(), before);
    }

    #[test]
    fn a_notice_that_a_repeated_sentence_already_holds_is_not_said_again() {
        let mut announcer = Announcer::default();
        announcer.say("Wrong link");
        announcer.say("Wrong link");
        assert!(!announcer.watch("prompter", "Wrong link"));
        assert_eq!(announcer.text().trim_end(), "Wrong link");
    }

    #[test]
    fn a_standing_notice_is_said_once_and_again_when_it_comes_back() {
        let mut announcer = Announcer::default();
        assert!(!announcer.watch("camera", ""));
        assert!(announcer.watch("camera", "Camera disconnected"));
        assert!(!announcer.watch("camera", "Camera disconnected"));
        announcer.say("Settings saved");
        assert!(!announcer.watch("camera", "Camera disconnected"));
        assert!(!announcer.watch("camera", ""));
        assert!(announcer.watch("camera", "Camera disconnected"));
    }

    #[test]
    fn notices_from_two_places_do_not_hide_each_other() {
        let mut announcer = Announcer::default();
        assert!(announcer.watch("camera", "Camera disconnected"));
        assert!(announcer.watch("prompter", "Wrong link"));
        assert!(!announcer.watch("camera", "Camera disconnected"));
        assert_eq!(announcer.text(), "Wrong link");
    }
}
