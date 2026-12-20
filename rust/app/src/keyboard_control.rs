//! Keyboard control of the Overlay: Tab, the geometry keys, Escape, where focus goes when a panel
//! opens or closes, and the sentences the live region says.
use camframe_core::keyboard::{GeometryAction, KeyboardMode, Layer, OpenLayers, geometry_action};
use gpui::{KeyDownEvent, StyleRefinement, Styled, canvas};

use super::*;

/// A ring for controls that have no border to colour.
pub(super) fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    let mut ring = gpui::BoxShadow::new(px(0.0), px(0.0), rgb(0xfb923c).into());
    ring.spread_radius = px(2.0);
    style.shadow(vec![ring])
}

impl BubbleOverlay {
    /// The focus handle of the control with this id. It outlives the control, so focus can return
    /// to a button that was hidden in between.
    pub(super) fn focus_for(&self, id: &str, cx: &App) -> FocusHandle {
        self.focus_handles.borrow_mut().entry(id.to_owned()).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// Whether the keyboard is on a control of the toolbar or a panel. The toolbar then stays
    /// visible without the pointer.
    pub(super) fn keyboard_in_chrome(&self, window: &Window, cx: &App) -> bool {
        window.is_window_active()
            && window.last_input_was_keyboard()
            && window.focused(cx).is_some_and(|focused| focused != self.focus)
    }

    /// Takes the keys back when the focused control leaves the screen. Without focus the Overlay
    /// would no longer hear Escape.
    pub(super) fn recover_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.guide_step.is_some() {
            self.focus_for("next-guide", cx).focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }

    /// Tab, Escape and the geometry keys. Controls that use a key themselves stop it before here.
    pub(super) fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if key == "escape" {
            self.close_innermost(window, cx);
            return;
        }
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        if key == "tab" {
            cx.stop_propagation();
            self.move_focus(modifiers.shift, window, cx);
            return;
        }
        let busy = self.settings_tab.is_some()
            || self.guide_step.is_some()
            || self.resize.is_some()
            || self.presentation.surface_transition.is_some();
        if busy {
            return;
        }
        let mode = match (self.framing, self.presentation.fullscreen) {
            (true, _) => KeyboardMode::Framing,
            (false, true) => KeyboardMode::FullScreen,
            (false, false) => KeyboardMode::Compact,
        };
        if let Some(action) = geometry_action(key, modifiers.shift, mode) {
            cx.stop_propagation();
            self.apply_geometry(action, window, cx);
        }
    }

    fn move_focus(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.chrome_visible(window, cx) {
            // The toolbar is not drawn yet, so it has no tab stops to walk.
            let id = if back { "controls-button" } else { "close-button" };
            self.focus_for(id, cx).focus(window, cx);
        } else if back {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        cx.notify();
    }

    fn apply_geometry(&mut self, action: GeometryAction, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.now_ms();
        let message = match action {
            GeometryAction::Move(x, y) => {
                let base = self.guide_base_bounds(window);
                let place = geometry::nudge(base, (x, y), &work_areas(cx).0);
                platform::set_bounds(window, self.with_guide_bounds(base.at(place)), cx);
                format!("Position {}, {}", place.x, place.y)
            }
            GeometryAction::Resize(change) => {
                let base = self.guide_base_bounds(window);
                let (areas, primary) = work_areas(cx);
                let area = areas.into_iter().find(|area| area.contains(base.center())).unwrap_or(primary);
                let shape = self.settings.shape;
                let (size, origin) = geometry::resize_by_key(shape, self.size(), base, change, area);
                let (width, height) = overlay_dimensions_for(shape, size);
                let bounds = Rect::new(origin.x, origin.y, i64::from(width), i64::from(height));
                platform::set_bounds(window, self.with_guide_bounds(bounds), cx);
                self.last_origin = Some(origin);
                self.keep_resize(size, origin);
                self.save_at = Some(now + POSITION_SAVE_DELAY_MS);
                self.sync_capture_view(window, cx);
                format!("Size {size}")
            }
            GeometryAction::Pan(x, y) => {
                let next = camframe_core::framing::camera_position_after_drag(
                    self.settings.camera_position,
                    (x as f64, y as f64),
                    self.framing_surface(window),
                    self.settings.mirror,
                    self.settings.camera_zoom,
                );
                self.patch_settings(serde_json::json!({"cameraPosition":next}), window, cx);
                format!("Camera position {:.0}, {:.0} percent", next.x, next.y)
            }
            GeometryAction::ZoomIn | GeometryAction::ZoomOut => {
                let direction = if action == GeometryAction::ZoomIn { -1.0 } else { 1.0 };
                let zoom = camframe_core::framing::camera_zoom_after_wheel(self.settings.camera_zoom, direction);
                self.patch_settings(serde_json::json!({"cameraZoom":zoom}), window, cx);
                format!("Zoom {zoom} percent")
            }
            GeometryAction::ResetFraming => {
                let (position, zoom) = camframe_core::framing::centered_framing();
                self.patch_settings(serde_json::json!({"cameraPosition":position,"cameraZoom":zoom}), window, cx);
                "Camera framing reset".to_owned()
            }
        };
        self.announcer.say_after_settling(message, now as f64);
        cx.notify();
    }

    /// The size of the picture that framing moves.
    pub(super) fn framing_surface(&self, window: &Window) -> (f64, f64) {
        if self.presentation.fullscreen {
            (f64::from(window.bounds().size.width), f64::from(window.bounds().size.height))
        } else {
            let (width, height) = dimensions_for(self.settings.shape, self.size());
            (f64::from(width), f64::from(height))
        }
    }

    /// Closes one layer per press and puts focus back on the control that opened it.
    fn close_innermost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = OpenLayers {
            guide: self.guide_step.is_some(),
            scene_save: self.scene_save_open,
            scene_rename: self.scene_rename.is_some(),
            select: self.open_select.is_some(),
            settings: self.settings_tab.is_some(),
            framing: self.framing,
            full_screen: self.presentation.fullscreen,
        };
        match open.innermost() {
            Some(Layer::Guide) => self.finish_guide(window, cx),
            Some(Layer::SceneSave) => {
                self.scene_save_open = false;
                self.focus_for("save-scene", cx).focus(window, cx);
            }
            Some(Layer::SceneRename) => {
                let id = self.scene_rename.take();
                self.scene_input.update(cx, |input, cx| input.set_text(String::new(), cx));
                if let Some(index) = self.settings.presets.iter().position(|scene| Some(&scene.id) == id.as_ref()) {
                    self.scene_focus[index].focus(window, cx);
                }
            }
            Some(Layer::Select) => self.close_select(window, cx),
            Some(Layer::Settings) => self.toggle_settings(window, cx),
            Some(Layer::Framing) => self.toggle_framing(window, cx),
            Some(Layer::FullScreen) => self.set_fullscreen(false, window, cx),
            None => {}
        }
        cx.notify();
    }

    /// Closes the open list. Focus goes back to its field when it was on one of the options.
    pub(super) fn close_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.open_select.take() else { return };
        let option = format!("{key}-option-");
        let on_option = window.focused(cx).is_some_and(|focused| {
            self.focus_handles.borrow().iter().any(|(id, handle)| *handle == focused && id.starts_with(&option))
        });
        if on_option {
            self.focus_for(&format!("{key}-select"), cx).focus(window, cx);
        }
    }

    /// Says notices that appear without a key press, and steps that have settled.
    pub(super) fn announce_changes(&mut self, now: u64, cx: &mut Context<Self>) {
        let camera = match &self.status {
            CameraStatus::Unavailable(message) => message.as_str(),
            CameraStatus::Live => "Camera on",
            CameraStatus::Starting | CameraStatus::DemoPattern => "",
        };
        let color = if self.color_error { "Use #RRGGBB." } else { "" };
        let mut changed = self.announcer.watch("camera", camera);
        changed |= self.announcer.watch("camera-notice", &self.camera_notice);
        changed |= self.announcer.watch("prompter", &self.link_message);
        changed |= self.announcer.watch("scene", &self.scene_status);
        changed |= self.announcer.watch("color", color);
        changed |= self.announcer.tick(now as f64);
        if changed {
            cx.notify();
        }
    }

    /// An invisible child that scrolls its control into view when the keyboard reaches it.
    pub(super) fn reveal_on_focus(&self, handle: &FocusHandle) -> impl IntoElement + use<> {
        let handle = handle.clone();
        let scroll = self.settings_scroll.clone();
        let revealed = self.revealed_focus.clone();
        canvas(
            move |bounds, window, _| {
                if !handle.is_focused(window) || !window.last_input_was_keyboard() {
                    return;
                }
                if revealed.borrow().as_ref() == Some(&handle) {
                    return;
                }
                *revealed.borrow_mut() = Some(handle);
                let view = scroll.bounds();
                let mut offset = scroll.offset();
                let shift = scroll_shift(
                    (bounds.top().into(), bounds.bottom().into()),
                    (view.top().into(), view.bottom().into()),
                );
                if shift != 0.0 {
                    offset.y += px(shift);
                    scroll.set_offset(offset);
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }
}

/// How far to move the content so `control` (top, bottom) sits inside `view` with some air.
fn scroll_shift(control: (f32, f32), view: (f32, f32)) -> f32 {
    const AIR: f32 = 12.0;
    if control.0 < view.0 + AIR {
        view.0 + AIR - control.0
    } else if control.1 > view.1 - AIR {
        // A control taller than the view shows its top.
        (view.1 - AIR - control.1).max(view.0 + AIR - control.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::scroll_shift;

    #[test]
    fn a_focused_control_moves_just_inside_the_panel() {
        let view = (100.0, 400.0);
        assert_eq!(scroll_shift((200.0, 230.0), view), 0.0);
        assert_eq!(scroll_shift((90.0, 120.0), view), 22.0);
        assert_eq!(scroll_shift((390.0, 420.0), view), -32.0);
        assert_eq!(scroll_shift((300.0, 900.0), view), -188.0);
    }
}
