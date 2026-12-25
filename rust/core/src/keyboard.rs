//! What the keyboard does on the Overlay: move and resize it, frame the picture inside it, and
//! close one layer at a time with Escape. The window itself lives in the app; these are the rules.

/// Points an arrow key moves the Overlay or the picture. Shift takes the larger step.
pub const STEP: i64 = 10;
pub const LARGE_STEP: i64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardMode {
    Compact,
    /// Position & zoom is on, in Compact or in Full screen.
    Framing,
    /// Full screen without framing: the Overlay has no place or size to change.
    FullScreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryAction {
    Move(i64, i64),
    Resize(i64),
    Pan(i64, i64),
    ZoomIn,
    ZoomOut,
    ResetFraming,
}

/// The action for a key. The caller has ruled out Ctrl, Alt and the platform key.
pub fn geometry_action(key: &str, shift: bool, mode: KeyboardMode) -> Option<GeometryAction> {
    if mode == KeyboardMode::FullScreen {
        return None;
    }
    let framing = mode == KeyboardMode::Framing;
    let step = if shift { LARGE_STEP } else { STEP };
    let arrow = match key {
        "left" => Some((-step, 0)),
        "right" => Some((step, 0)),
        "up" => Some((0, -step)),
        "down" => Some((0, step)),
        _ => None,
    };
    if let Some((x, y)) = arrow {
        return Some(if framing { GeometryAction::Pan(x, y) } else { GeometryAction::Move(x, y) });
    }
    match key {
        "+" | "=" | "add" => Some(if framing { GeometryAction::ZoomIn } else { GeometryAction::Resize(STEP) }),
        "-" | "_" | "subtract" => Some(if framing { GeometryAction::ZoomOut } else { GeometryAction::Resize(-STEP) }),
        "0" if framing => Some(GeometryAction::ResetFraming),
        _ => None,
    }
}

/// What is open over the camera.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpenLayers {
    pub guide: bool,
    pub scene_save: bool,
    pub scene_rename: bool,
    pub select: bool,
    pub settings: bool,
    pub framing: bool,
    pub full_screen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Guide,
    SceneSave,
    SceneRename,
    Select,
    Settings,
    Framing,
    FullScreen,
}

impl OpenLayers {
    /// The layer one press of Escape closes. Full screen goes last.
    pub fn innermost(self) -> Option<Layer> {
        [
            (self.guide, Layer::Guide),
            (self.scene_save, Layer::SceneSave),
            (self.scene_rename, Layer::SceneRename),
            (self.select, Layer::Select),
            (self.settings, Layer::Settings),
            (self.framing, Layer::Framing),
            (self.full_screen, Layer::FullScreen),
        ]
        .into_iter()
        .find_map(|(open, layer)| open.then_some(layer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_the_overlay_and_pan_the_picture_while_framing() {
        assert_eq!(geometry_action("left", false, KeyboardMode::Compact), Some(GeometryAction::Move(-10, 0)));
        assert_eq!(geometry_action("down", true, KeyboardMode::Compact), Some(GeometryAction::Move(0, 50)));
        assert_eq!(geometry_action("right", false, KeyboardMode::Framing), Some(GeometryAction::Pan(10, 0)));
        assert_eq!(geometry_action("up", true, KeyboardMode::Framing), Some(GeometryAction::Pan(0, -50)));
    }

    #[test]
    fn plus_and_minus_resize_or_zoom_however_the_keyboard_names_them() {
        for key in ["+", "=", "add"] {
            assert_eq!(geometry_action(key, key == "+", KeyboardMode::Compact), Some(GeometryAction::Resize(10)));
            assert_eq!(geometry_action(key, false, KeyboardMode::Framing), Some(GeometryAction::ZoomIn));
        }
        for key in ["-", "_", "subtract"] {
            assert_eq!(geometry_action(key, key == "_", KeyboardMode::Compact), Some(GeometryAction::Resize(-10)));
            assert_eq!(geometry_action(key, false, KeyboardMode::Framing), Some(GeometryAction::ZoomOut));
        }
    }

    #[test]
    fn zero_resets_only_while_framing_and_full_screen_has_nothing_to_move() {
        assert_eq!(geometry_action("0", false, KeyboardMode::Framing), Some(GeometryAction::ResetFraming));
        assert_eq!(geometry_action("0", false, KeyboardMode::Compact), None);
        assert_eq!(geometry_action("1", false, KeyboardMode::Compact), None);
        for key in ["left", "+", "-", "0"] {
            assert_eq!(geometry_action(key, false, KeyboardMode::FullScreen), None);
        }
    }

    #[test]
    fn escape_closes_one_layer_at_a_time_and_full_screen_last() {
        let mut open = OpenLayers {
            guide: true,
            scene_save: true,
            scene_rename: true,
            select: true,
            settings: true,
            framing: true,
            full_screen: true,
        };
        let mut closed = Vec::new();
        while let Some(layer) = open.innermost() {
            closed.push(layer);
            match layer {
                Layer::Guide => open.guide = false,
                Layer::SceneSave => open.scene_save = false,
                Layer::SceneRename => open.scene_rename = false,
                Layer::Select => open.select = false,
                Layer::Settings => open.settings = false,
                Layer::Framing => open.framing = false,
                Layer::FullScreen => open.full_screen = false,
            }
        }
        assert_eq!(
            closed,
            [
                Layer::Guide,
                Layer::SceneSave,
                Layer::SceneRename,
                Layer::Select,
                Layer::Settings,
                Layer::Framing,
                Layer::FullScreen
            ]
        );
    }
}
