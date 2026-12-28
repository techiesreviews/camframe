//! Which camera may appear in a recording, independent of the capture driver.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub label: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeviceChoice {
    Open(usize),
    UseDefault,
    Wait,
}

/// A selection lasts across quality changes and retries. Choosing a camera starts a new one.
#[derive(Default)]
pub struct Selection {
    requested: Device,
    pinned: Option<Device>,
    pub opened: bool,
}

impl Selection {
    pub fn new(requested: Device) -> Self {
        Self { requested, ..Self::default() }
    }

    pub fn pin_choice(&mut self) {
        self.pinned = Some(self.requested.clone());
    }

    pub fn choose(&self, devices: &[Device]) -> DeviceChoice {
        choose_device(devices, &self.requested, self.pinned.as_ref())
    }

    /// An explicit choice stays pinned even when busy. A busy default has no
    /// identity until the first successful open.
    pub fn attempted(&mut self, device: &Device, success: bool) {
        if success || (!self.requested.id.is_empty() && self.pinned.is_none()) {
            self.pinned = Some(device.clone());
        }
        self.opened |= success;
    }
}

/// Only a missing saved choice on first use can fall back to the default.
/// Once a camera has opened, even the default has a specific identity.
fn choose_device(devices: &[Device], requested: &Device, pinned: Option<&Device>) -> DeviceChoice {
    if devices.is_empty() {
        return DeviceChoice::Wait;
    }
    let target = pinned.unwrap_or(requested);
    if !target.id.is_empty() {
        if let Some(index) = devices.iter().position(|device| device.id == target.id) {
            return DeviceChoice::Open(index);
        }
        let name = target.label.trim();
        if !name.is_empty() && name != "Default camera" {
            let mut matching = devices.iter().enumerate().filter(|(_, device)| device.label.trim() == name);
            if let Some((index, _)) = matching.next()
                && matching.next().is_none()
            {
                return DeviceChoice::Open(index);
            }
        }
        if pinned.is_none() {
            return DeviceChoice::UseDefault;
        }
    } else if pinned.is_none() {
        return DeviceChoice::Open(0);
    }
    DeviceChoice::Wait
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeviceChoice::*;

    fn desk(path: &str) -> Device {
        Device { id: path.into(), label: "Desk".into() }
    }

    fn other() -> Device {
        Device { id: "b".into(), label: "Other".into() }
    }

    #[test]
    fn busy_then_freed_and_a_new_choice_while_waiting() {
        let a = desk("a");
        let mut selection = Selection::new(a.clone());
        selection.attempted(&a, false);
        assert_eq!(selection.choose(&[other()]), Wait);
        assert_eq!(selection.choose(&[other(), a.clone()]), Open(1));
        selection.attempted(&a, true);
        assert!(selection.opened);
        assert_eq!(selection.choose(&[other()]), Wait);
        selection = Selection::new(other());
        selection.pin_choice();
        assert_eq!(selection.choose(std::slice::from_ref(&a)), Wait);
        assert_eq!(selection.choose(&[other()]), Open(0));
        let mut default = Selection::default();
        default.attempted(&a, false);
        assert_eq!(default.choose(&[other()]), Open(0));
        default.attempted(&a, true);
        assert_eq!(default.choose(&[other()]), Wait);
    }

    #[test]
    fn lost_or_busy_camera_never_uses_the_other_picture() {
        let a = desk("a");
        for requested in [&a, &Device::default()] {
            assert_eq!(choose_device(&[a.clone(), other()], requested, None), Open(0));
            let pinned = Some(&a);
            assert_eq!(choose_device(&[other()], requested, pinned), Wait);
            assert_eq!(choose_device(&[], requested, pinned), Wait);
            assert_eq!(choose_device(&[other(), a.clone()], requested, pinned), Open(1));
            assert_eq!(choose_device(&[other(), desk("new")], requested, pinned), Open(1));
            assert_eq!(choose_device(&[other(), desk("new"), desk("third")], requested, pinned), Wait);
        }
        assert_eq!(choose_device(&[other()], &other(), None), Open(0));
    }

    #[test]
    fn first_start_matches_a_saved_name_only_once_or_returns_to_default() {
        let saved = desk("imported");
        assert_eq!(choose_device(&[other(), desk("new")], &saved, None), Open(1));
        assert_eq!(choose_device(&[other(), desk("new"), desk("third")], &saved, None), UseDefault);
        assert_eq!(choose_device(&[other()], &saved, None), UseDefault);
        assert_eq!(choose_device(&[], &saved, None), Wait);
        let mut run = Selection::new(saved.clone());
        assert_eq!(run.choose(&[]), Wait);
        assert_eq!(run.choose(&[other(), saved.clone()]), Open(1));
        assert_eq!(run.choose(&[other()]), UseDefault);
        run.attempted(&other(), true);
        assert_eq!(run.choose(std::slice::from_ref(&saved)), Wait);
        assert_eq!(Selection::new(saved.clone()).choose(&[other(), saved]), Open(1));
        assert_eq!(choose_device(&[], &Device::default(), None), Wait);
        assert_eq!(choose_device(&[other()], &Device::default(), None), Open(0));
    }
}
