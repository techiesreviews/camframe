//! Keyboard control of the Overlay: Tab, the geometry keys, Escape, where focus goes when a panel
//! opens or closes, and the sentences the live region says.
use camframe_core::keyboard::{GeometryAction, KeyboardMode, Layer, OpenLayers, geometry_action};
use gpui::{KeyDownEvent, StyleRefinement, Styled, canvas};

use super::*;

/// The colour that marks the control with focus.
pub(crate) const FOCUS_COLOR: u32 = 0xfb923c;

/// A ring for controls that have no border to colour.
pub(super) fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    let mut ring = gpui::BoxShadow::new(px(0.0), px(0.0), rgb(FOCUS_COLOR).into());
    ring.spread_radius = px(2.0);
    style.shadow(vec![ring])
}

impl BubbleOverlay {
    /// The focus handle of the control with this id, a stop on the Tab walk. GPUI reads that from
    /// the handle: `.tab_index` does nothing on an element that tracks its own. It outlives the
    /// control, so focus can return to a button that was hidden in between.
    pub(super) fn focus_for(&self, id: &str, cx: &App) -> FocusHandle {
        self.focus_handles.borrow_mut().entry(id.to_owned()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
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
                if let Some(view) = self.framing_view(window) {
                    let next = camframe_core::framing::camera_position_after_drag(
                        self.settings.camera_position,
                        (x as f64, y as f64),
                        view,
                    );
                    self.patch_settings(serde_json::json!({"cameraPosition":next}), window, cx);
                    format!("Camera position {:.0}, {:.0} percent", next.x, next.y)
                } else {
                    "No camera picture to move".to_owned()
                }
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
    pub(super) fn framing_view(&self, window: &Window) -> Option<FramingView> {
        let (source, (width, height)) = self.frame_sizes?;
        let (sw, sh) = if self.presentation.fullscreen {
            (f64::from(window.bounds().size.width), f64::from(window.bounds().size.height))
        } else {
            let (width, height) = dimensions_for(self.settings.shape, self.size());
            (f64::from(width), f64::from(height))
        };
        // GPUI fits the device-pixel image with Cover. Use the same fit in pointer units,
        // including when fractional display scaling rounded one dimension.
        let (w, h) = (f64::from(width), f64::from(height));
        let scale = (sw / w).max(sh / h);
        Some(FramingView {
            source,
            surface: (w * scale, h * scale),
            mirrored: self.settings.mirror,
            zoom: self.settings.camera_zoom,
        })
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
        let warning = self.prefs.warning().unwrap_or_default();
        if self.announcer.watch("preferences", warning) {
            changed = true;
            // The warning would replace an import result that was said a moment ago.
            if self.scene_status_action.is_some() && now < self.scene_status_until {
                self.announcer.say(format!("{}. {warning}", self.scene_status.trim_end_matches('.')));
            }
        }
        // The live region holds one message. A notice during the guide would replace the tip before
        // it is read, so the two go together.
        if changed && let Some(step) = self.guide_step {
            let notice = self.announcer.text().trim_end_matches('.').to_owned();
            self.announcer.say(format!("{notice}. {}", guide::tip_message(step)));
        }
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
    use std::{
        cell::RefCell,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Instant,
    };

    use gpui::{Entity, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};

    use super::super::{BubbleOverlay, CameraStatus, LaunchConfig, SettingsTab, guide, scenes_panel::FileStatus};
    use super::scroll_shift;
    use crate::prefs::Prefs;

    #[test]
    fn a_focused_control_moves_just_inside_the_panel() {
        let view = (100.0, 400.0);
        assert_eq!(scroll_shift((200.0, 230.0), view), 0.0);
        assert_eq!(scroll_shift((90.0, 120.0), view), 22.0);
        assert_eq!(scroll_shift((390.0, 420.0), view), -32.0);
        assert_eq!(scroll_shift((300.0, 900.0), view), -188.0);
    }

    /// Stops a test picture when the test's own thread ends. GPUI never drops a test window and never
    /// runs `on_quit` here, so every picture would keep drawing until all tests end. Together they slow
    /// a small computer down until other tests time out.
    struct StopPicture(Arc<AtomicBool>);

    impl Drop for StopPicture {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }

    thread_local! {
        static PICTURES: RefCell<Vec<StopPicture>> = const { RefCell::new(Vec::new()) };
    }

    /// The real Overlay in a test window, with the test picture and the guide closed.
    fn overlay<'a>(name: &str, cx: &'a mut TestAppContext) -> (Entity<BubbleOverlay>, &'a mut VisualTestContext) {
        let dir = std::env::temp_dir().join(format!("camframe-keys-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let config = LaunchConfig {
                demo_pattern: true,
                position: None,
                metrics_file: None,
                launch_instant: Instant::now(),
                settings_dir: Some(dir.clone()),
                settings_panel: None,
                starts: async_channel::unbounded().1,
            };
            let (prefs, settings) = Prefs::open(config.settings_dir.clone());
            BubbleOverlay::new(config, prefs, settings, window, cx)
        });
        let stop = view.update_in(cx, |this, window, cx| {
            window.activate_window();
            // GitHub's Mac and Windows ask for less motion. Tests choose that themselves, so the
            // computer's own setting is not read again while they run. Contrast and scrollbar settings are
            // read in the same place, so a test that needs those sets `accessibility_scan` back.
            this.accessibility_scan = Instant::now() + std::time::Duration::from_secs(3600);
            cx.set_reduce_motion(false);
            if this.guide_step.is_some() {
                this.finish_guide(window, cx);
            }
            this._worker.stop_flag()
        });
        PICTURES.with_borrow_mut(|pictures| pictures.push(StopPicture(stop)));
        cx.run_until_parked();
        (view, cx)
    }

    #[gpui::test]
    fn full_level_follows_mode_until_exit_finishes(cx: &mut TestAppContext) {
        use serde_json::json;
        let (view, cx) = overlay("level", cx);
        view.update_in(cx, |this, window, cx| {
            this.patch_settings(json!({"alwaysOnTop":false}), window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(false));
            this.set_fullscreen(true, window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(true));
            this.set_overlay_visible(false, window, cx);
            this.set_overlay_visible(true, window, cx);
            this.patch_settings(json!({"alwaysOnTop":true}), window, cx);
            this.patch_settings(json!({"alwaysOnTop":false}), window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(true));
            assert!(!this.settings.always_on_top);
            this.run_link_command("cue", &json!({"size":200}), window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(true));
            let past = Instant::now() - std::time::Duration::from_secs(1);
            this.presentation.surface_transition.as_mut().unwrap().1 = past;
            this.presentation.transition.as_mut().unwrap().2 = past;
            this.tick_presentation(window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(false));
            cx.set_reduce_motion(true);
            this.set_fullscreen(true, window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(true));
            this.show_guide(window, cx);
            assert_eq!(this.presentation.applied_on_top, Some(false));
        });
    }

    #[gpui::test]
    fn a_failed_save_warns_in_every_tab_and_is_tried_again(cx: &mut TestAppContext) {
        let (view, cx) = overlay("save-warning", cx);
        let file = std::env::temp_dir()
            .join(format!("camframe-keys-{}-save-warning", std::process::id()))
            .join(camframe_core::store::APP_FOLDER)
            .join(camframe_core::store::PREFERENCES_FILE);
        view.update_in(cx, |this, window, cx| {
            this.toggle_settings(window, cx);
            let _ = std::fs::remove_file(&file);
            std::fs::create_dir_all(&file).unwrap();
            this.patch_settings(serde_json::json!({"borderWidth":4}), window, cx);
            this.save_now();
            // An import that could not be saved is said together with the warning.
            this.show_file_status("Import", FileStatus::imported(2, 0), cx);
            this.announce_changes(this.now_ms(), cx);
            let warning = this.prefs.warning().unwrap();
            assert_eq!(this.announcer.text(), format!("Imported 2. {warning}"));
            assert!(this.save_at.is_some(), "the save is tried again without a new change");
        });
        for tab in [SettingsTab::Camera, SettingsTab::Style, SettingsTab::Scenes] {
            view.update_in(cx, |this, _, cx| {
                this.settings_tab = Some(tab);
                cx.notify();
            });
            cx.run_until_parked();
            assert!(cx.debug_bounds("save-warning").is_some());
        }
        std::fs::remove_dir(&file).unwrap();
        view.update_in(cx, |this, _, cx| {
            this.save_now();
            assert_eq!((this.prefs.warning(), this.save_at), (None, None));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("save-warning").is_none());
        assert!(file.is_file());
    }

    #[gpui::test]
    fn full_level_restart_opens_compact_and_on_top(cx: &mut TestAppContext) {
        let (view, cx) = overlay("restart", cx);
        view.update_in(cx, |this, window, cx| {
            this.set_fullscreen(true, window, cx);
            let compact = this.presentation.compact.unwrap();
            this.patch_settings(serde_json::json!({"alwaysOnTop":false}), window, cx);
            this.save_now();
            let dir = std::env::temp_dir().join(format!("camframe-keys-{}-restart", std::process::id()));
            let (_, saved) = Prefs::open(Some(dir));
            assert!(saved.always_on_top, "every launch starts on top");
            assert_eq!(saved.position, Some(compact.origin()));
            assert_eq!(saved.size, this.size());
            assert!(saved.overlay_visible);
            // A placed Scene chosen in Full screen is where the next start opens.
            this.settings = this.settings.with_patch(&serde_json::json!({"presets":[
                {"id":"desk","name":"Desk","settings":{"size":210,"position":{"x":80,"y":90}}}
            ]}));
            this.apply_scene_at(0, window, cx);
            assert!(this.presentation.fullscreen);
            this.save_now();
            let dir = std::env::temp_dir().join(format!("camframe-keys-{}-restart", std::process::id()));
            let (_, saved) = Prefs::open(Some(dir));
            assert_eq!(saved.position, Some(camframe_core::settings::Point { x: 80, y: 90 }));
        });
    }

    #[gpui::test]
    fn a_scene_without_a_place_follows_a_cue_that_just_left_full_screen(cx: &mut TestAppContext) {
        let (view, cx) = overlay("cue-then-scene", cx);
        view.update_in(cx, |this, window, cx| {
            this.settings = this
                .settings
                .with_patch(&serde_json::json!({"presets":[{"id":"free","name":"Free","settings":{"size":230}}]}));
            this.set_fullscreen(true, window, cx);
            this.run_link_command("cue", &serde_json::json!({"size":200,"position":{"x":100,"y":150}}), window, cx);
            let cue = this.settings.position.unwrap();
            this.apply_scene_at(0, window, cx);
            assert_eq!(this.settings.position, Some(cue));
        });
    }

    fn full_scene_case(cx: &mut TestAppContext, name: &str, cue: Option<serde_json::Value>) {
        use camframe_core::{
            geometry,
            settings::{Point, Shape},
        };
        let (view, cx) = overlay(name, cx);
        view.update_in(cx, |this, window, cx| {
            this.settings = this.settings.with_patch(&serde_json::json!({"presets":[
                {"id":"desk","name":"Desk","settings":{"size":210,"position":{"x":80,"y":90},"mirror":false}},
                {"id":"free","name":"Free","settings":{"size":230,"shape":"portrait"}}
            ]}));
            this.set_fullscreen(true, window, cx);
            let original = this.presentation.compact.unwrap();
            let entry = this.presentation.transition;
            this.apply_scene_at(0, window, cx);
            assert!(this.presentation.fullscreen, "manual Scene must stay full before {name}");
            assert_eq!(this.presentation.transition, entry);
            assert!(!this.settings.mirror);
            assert_eq!(this.settings.position, Some(Point { x: 80, y: 90 }));
            if let Some(body) = cue {
                if name == "stored" {
                    this.settings.prompter_face_small = "scene:free".into();
                }
                let kind = if body["apply"] == true { "scenes" } else { "cue" };
                let (status, reply) = this.run_link_command(kind, &body, window, cx);
                assert_eq!(status, 200, "{reply}");
                assert_eq!(reply["view"]["mode"], "compact");
                assert!(!this.presentation.fullscreen);
                let scene = match name {
                    "placed" => "Desk",
                    "unplaced" | "stored" => "Free",
                    "save" => "Saved",
                    _ => "Size ",
                };
                let said = this.announcer.text().to_owned();
                assert!(said.starts_with("Full screen off. ") && said.contains(scene), "{name}: {said}");
                if name == "stored" || name == "unplaced" {
                    assert_eq!(this.settings.position, Some(original.origin()));
                    assert_eq!(this.settings.size, 230);
                }
                return;
            }
            this.set_fullscreen(false, window, cx);
            assert_eq!(
                this.presentation.transition.unwrap().1,
                geometry::window_size(Shape::Circle, 210).at(Point { x: 80, y: 90 })
            );
            this.apply_scene_at(1, window, cx);
            assert_eq!(this.presentation.transition.unwrap().1.origin(), original.origin());
            this.set_fullscreen(true, window, cx);
            this.apply_scene_at(0, window, cx);
            this.set_overlay_visible(false, window, cx);
            this.apply_scene_at(1, window, cx);
            assert!(!this.settings.overlay_visible);
            assert!(this.presentation.fullscreen);
            this.set_overlay_visible(true, window, cx);
            this.set_fullscreen(false, window, cx);
            let target = this.presentation.transition.unwrap().1;
            assert_eq!(target, geometry::window_size(Shape::Portrait, 230).at(original.origin()));
            this.apply_scene_at(0, window, cx);
            assert_eq!(this.presentation.transition.unwrap().1.origin(), Point { x: 80, y: 90 });
            this.set_fullscreen(true, window, cx);
            assert_eq!(this.presentation.compact.unwrap().origin(), Point { x: 80, y: 90 });
            // The return display disappeared while the camera filled another one.
            this.presentation.compact.as_mut().unwrap().x = -20000;
            this.set_fullscreen(false, window, cx);
            assert!(geometry::is_on_screen(this.presentation.transition.unwrap().1, &super::super::work_areas(cx).0));
        });
    }

    #[gpui::test]
    fn a_scene_cue_in_compact_says_only_the_scene(cx: &mut TestAppContext) {
        let (view, cx) = overlay("compact-cue", cx);
        view.update_in(cx, |this, window, cx| {
            this.settings = this
                .settings
                .with_patch(&serde_json::json!({"presets":[{"id":"free","name":"Free","settings":{"size":230}}]}));
            let (status, reply) = this.run_link_command("cue", &serde_json::json!({"scene":"Free"}), window, cx);
            assert_eq!(status, 200, "{reply}");
            assert_eq!(this.announcer.text(), "Free");
        });
    }

    #[gpui::test]
    fn full_scene_manual(cx: &mut TestAppContext) {
        full_scene_case(cx, "manual", None);
    }

    #[gpui::test]
    fn full_scene_small(cx: &mut TestAppContext) {
        full_scene_case(cx, "small", Some(serde_json::json!({"size":"small"})));
    }

    #[gpui::test]
    fn full_scene_corner(cx: &mut TestAppContext) {
        full_scene_case(cx, "corner", Some(serde_json::json!({"size":"small","position":"top-left"})));
    }

    #[gpui::test]
    fn full_scene_pixels(cx: &mut TestAppContext) {
        full_scene_case(cx, "pixels", Some(serde_json::json!({"size":200})));
    }

    #[gpui::test]
    fn full_scene_point(cx: &mut TestAppContext) {
        full_scene_case(cx, "point", Some(serde_json::json!({"size":210,"position":{"x":100,"y":150}})));
    }

    #[gpui::test]
    fn full_scene_placed(cx: &mut TestAppContext) {
        full_scene_case(cx, "placed", Some(serde_json::json!({"scene":"Desk"})));
    }

    #[gpui::test]
    fn full_scene_unplaced(cx: &mut TestAppContext) {
        full_scene_case(cx, "unplaced", Some(serde_json::json!({"scene":"Free"})));
    }

    #[gpui::test]
    fn full_scene_stored(cx: &mut TestAppContext) {
        full_scene_case(cx, "stored", Some(serde_json::json!({"size":"small"})));
    }

    #[gpui::test]
    fn full_scene_save(cx: &mut TestAppContext) {
        full_scene_case(
            cx,
            "save",
            Some(serde_json::json!({"name":"Saved","size":210,"position":"right","apply":true})),
        );
    }

    /// The name of the control that has focus; empty when the Overlay itself has it.
    fn focused(view: &Entity<BubbleOverlay>, cx: &mut VisualTestContext) -> String {
        view.update_in(cx, |this, window, cx| {
            let focused = window.focused(cx);
            let handles = this.focus_handles.borrow();
            handles.iter().find(|(_, handle)| Some(*handle) == focused.as_ref()).map(|(id, _)| id.clone())
        })
        .unwrap_or_default()
    }

    /// Presses and releases one key. A button acts on the release.
    fn press(key: &'static str, cx: &mut VisualTestContext) {
        cx.simulate_keystrokes(key);
        cx.simulate_event(KeyUpEvent { keystroke: Keystroke::parse(key).unwrap() });
    }

    /// The controls Tab reaches, in order, until it is back at the first.
    fn walk(key: &'static str, view: &Entity<BubbleOverlay>, cx: &mut VisualTestContext) -> Vec<String> {
        let mut order: Vec<String> = Vec::new();
        loop {
            press(key, cx);
            let id = focused(view, cx);
            if order.first() == Some(&id) {
                return order;
            }
            assert!(order.len() < 60, "Tab never came back: {order:?}");
            order.push(id);
        }
    }

    #[gpui::test]
    fn tab_walks_the_whole_toolbar_both_ways(cx: &mut TestAppContext) {
        let (view, cx) = overlay("toolbar", cx);
        let mut order = walk("tab", &view, cx);
        assert_eq!(
            order,
            [
                "close-button",
                "fullscreen-button",
                "shape-button",
                "position-button",
                "prompter-button",
                "controls-button"
            ]
        );
        order.reverse();
        assert_eq!(walk("shift-tab", &view, cx), order);
    }

    #[gpui::test]
    fn settings_take_focus_and_give_it_back(cx: &mut TestAppContext) {
        let (view, cx) = overlay("settings", cx);
        press("shift-tab", cx);
        press("enter", cx);
        assert!(view.read_with(cx, |this, _| this.settings_tab == Some(SettingsTab::Camera)));
        assert_eq!(focused(&view, cx), "camera-tab");
        assert_eq!(walk("tab", &view, cx)[..5], ["style-tab", "scenes-tab", "quality-select", "mirror", "alwaysOnTop"]);
        press("escape", cx);
        assert!(view.read_with(cx, |this, _| this.settings_tab.is_none()));
        assert_eq!(focused(&view, cx), "controls-button");
    }

    #[gpui::test]
    fn menu_and_snapshot_scene_send_their_camera_and_quality(cx: &mut TestAppContext) {
        use crate::camera::lock_unpoisoned;
        let (view, cx) = overlay("camera-choice", cx);
        view.update_in(cx, |this, window, cx| {
            let saved = this
                .settings
                .with_patch(&serde_json::json!({"cameraId":"old","cameraLabel":"Desk","overlayResolution":"720p"}));
            let (settings, _) = camframe_core::scenes::save_look(&saved, "Desk", "desk").unwrap();
            this.settings = settings;
            let index = this.settings.presets.iter().position(|scene| scene.id == "desk").unwrap();
            this.patch_settings(
                serde_json::json!({"cameraId":"new","cameraLabel":"Desk","overlayResolution":"1080p"}),
                window,
                cx,
            );
            let menu = lock_unpoisoned(&this.slot.request).clone();
            assert_eq!(menu.device, "new");
            assert_eq!(menu.resolution, camframe_core::settings::Resolution::R1080);
            assert_eq!(menu.choice, 1);
            this.apply_scene_at(index, window, cx);
            let scene = lock_unpoisoned(&this.slot.request).clone();
            assert_eq!(scene.device, "old");
            assert_eq!(scene.label, "Desk");
            assert_eq!(scene.choice, menu.choice);
            assert_eq!(scene.resolution, camframe_core::settings::Resolution::R720);
        });
    }

    #[gpui::test]
    fn framing_without_a_picture_answers_the_arrow_key(cx: &mut TestAppContext) {
        let (view, cx) = overlay("no-picture", cx);
        view.update_in(cx, |this, window, cx| this.toggle_framing(window, cx));
        cx.simulate_keystrokes("right");
        assert_eq!(said(&view, cx), "No camera picture to move");
    }

    #[gpui::test]
    fn unavailable_clears_the_picture_glow_and_drag(cx: &mut TestAppContext) {
        status_clears_the_picture(CameraStatus::Unavailable("Disconnected".into()), cx);
    }

    #[gpui::test]
    fn starting_another_camera_clears_the_picture_glow_and_drag(cx: &mut TestAppContext) {
        status_clears_the_picture(CameraStatus::Starting, cx);
    }

    fn status_clears_the_picture(status: CameraStatus, cx: &mut TestAppContext) {
        use crate::camera::{CameraSlot, lock_unpoisoned};
        let (view, cx) = overlay("lost-picture", cx);
        let before = view.update_in(cx, |this, window, cx| {
            this.toggle_framing(window, cx);
            this.slot = std::sync::Arc::new(CameraSlot::default());
            let image = std::sync::Arc::new(gpui::RenderImage::new(smallvec::SmallVec::from_elem(
                image::Frame::new(image::RgbaImage::new(1, 1)),
                1,
            )));
            this.frame = Some(image.clone());
            this.halo = Some(image);
            this.frame_sizes = Some(((1280, 720), (288, 288)));
            let position = this.settings.camera_position;
            this.framing_drag = Some(camframe_core::framing::FramingDrag::new(
                (130., 200.),
                position,
                this.framing_view(window).unwrap(),
            ));
            *lock_unpoisoned(&this.slot.status) = Some(status);
            this.pull_camera_update(window, cx);
            assert!(
                this.frame.is_none()
                    && this.halo.is_none()
                    && this.frame_sizes.is_none()
                    && this.framing_drag.is_none()
            );
            position
        });
        cx.simulate_event(gpui::MouseMoveEvent {
            position: gpui::point(gpui::px(160.), gpui::px(200.)),
            pressed_button: Some(gpui::MouseButton::Left),
            modifiers: Default::default(),
        });
        assert_eq!(view.read_with(cx, |this, _| this.settings.camera_position), before);
    }

    #[gpui::test]
    fn rounded_frame_moves_ten_points_with_one_arrow(cx: &mut TestAppContext) {
        let (view, cx) = overlay("rounded-frame", cx);
        view.update_in(cx, |this, window, cx| {
            this.toggle_framing(window, cx);
            this.settings.size = 278;
            this.settings.mirror = false;
            this.frame_sizes = Some(((1280, 720), (279, 278)));
        });
        let left = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                camframe_core::framing::visible_source_rect(
                    (1280, 720),
                    (279., 278.),
                    this.settings.camera_position,
                    100,
                )
                .0
            })
        };
        let start = left(cx);
        cx.simulate_keystrokes("right");
        assert!(((start - left(cx)) * 278. / 720. - 10.).abs() < 0.001);
    }

    #[gpui::test]
    fn framing_keys_pan_zoom_and_reset(cx: &mut TestAppContext) {
        let (view, cx) = overlay("framing", cx);
        cx.simulate_keystrokes("+");
        let size = view.read_with(cx, |this, _| this.size());
        cx.simulate_keystrokes("-");
        assert_eq!(view.read_with(cx, |this, _| this.size()), size - 10);

        view.update_in(cx, |this, window, cx| {
            this.toggle_framing(window, cx);
            // The test window can receive keys before its first demo frame.
            this.frame_sizes = Some(((640, 360), (278, 278)));
        });
        let start = view.read_with(cx, |this, _| this.settings.clone());
        cx.simulate_keystrokes("+ + right up");
        let moved = view.read_with(cx, |this, _| this.settings.clone());
        assert!(moved.camera_zoom > start.camera_zoom);
        assert_ne!(moved.camera_position.x, start.camera_position.x);
        assert_ne!(moved.camera_position.y, start.camera_position.y);
        assert_eq!(moved.size, size - 10, "framing keys leave the Overlay size alone");
        cx.simulate_keystrokes("0");
        let reset = view.read_with(cx, |this, _| this.settings.clone());
        assert_eq!((reset.camera_position.x, reset.camera_position.y, reset.camera_zoom), (50.0, 50.0, 100));
        cx.simulate_keystrokes("escape");
        assert!(!view.read_with(cx, |this, _| this.framing));
    }

    #[gpui::test]
    fn escape_closes_settings_before_full_screen(cx: &mut TestAppContext) {
        let (view, cx) = overlay("escape", cx);
        view.update_in(cx, |this, window, cx| {
            this.set_fullscreen(true, window, cx);
            this.toggle_settings(window, cx);
        });
        cx.simulate_keystrokes("escape");
        assert!(view.read_with(cx, |this, _| this.settings_tab.is_none() && this.presentation.fullscreen));
        cx.simulate_keystrokes("escape");
        assert!(!view.read_with(cx, |this, _| this.presentation.fullscreen));
    }

    /// What the live region holds once a held key is released.
    fn said(view: &Entity<BubbleOverlay>, cx: &mut VisualTestContext) -> String {
        view.update(cx, |this, _| {
            this.announcer.tick(f64::MAX);
            this.announcer.text().to_owned()
        })
    }

    #[gpui::test]
    fn a_camera_notice_keeps_the_guide_tip(cx: &mut TestAppContext) {
        let (view, cx) = overlay("notice", cx);
        view.update_in(cx, |this, window, cx| {
            this.show_guide(window, cx);
            this.status = CameraStatus::Live;
            this.announce_changes(0, cx);
        });
        assert_eq!(said(&view, cx), "Camera on. Camera. Tip 1 of 4.");
        view.update_in(cx, |this, _, cx| {
            this.back_guide(cx);
            this.status = CameraStatus::Unavailable("No camera found.".to_owned());
            this.announce_changes(0, cx);
        });
        assert_eq!(said(&view, cx), "No camera found. Camera. Tip 1 of 4.");
        view.update_in(cx, |this, window, cx| {
            this.advance_guide(window, cx);
            this.announce_changes(0, cx);
        });
        assert_eq!(said(&view, cx), guide::tip_message(1), "an old notice is not repeated");
        press("escape", cx);
        assert!(view.read_with(cx, |this, _| this.guide_step.is_none()));
    }

    #[gpui::test]
    fn changes_made_elsewhere_are_said(cx: &mut TestAppContext) {
        let (view, cx) = overlay("elsewhere", cx);
        view.update_in(cx, |this, window, cx| this.set_fullscreen(true, window, cx));
        assert_eq!(said(&view, cx), "Full screen on");
        view.update_in(cx, |this, window, cx| {
            this.set_overlay_visible(false, window, cx);
            this.set_overlay_visible(true, window, cx);
        });
        let first = said(&view, cx);
        assert_eq!(first, "Camera shown");
        view.update_in(cx, |this, window, cx| {
            this.set_overlay_visible(false, window, cx);
            this.set_overlay_visible(true, window, cx);
        });
        let second = said(&view, cx);
        assert_eq!(second.trim_end(), "Camera shown");
        assert_ne!(first, second, "a screen reader only speaks a live region that changed");
        view.update_in(cx, |this, window, cx| {
            this.run_link_command("cue", &serde_json::json!({"size":200,"position":"top-left"}), window, cx);
        });
        assert!(said(&view, cx).starts_with("Full screen off. Size 200. Position "), "{}", said(&view, cx));

        view.update_in(cx, |this, window, cx| {
            this.set_fullscreen(true, window, cx);
            this.set_shape(this.settings.shape, window, cx);
        });
        assert_eq!(said(&view, cx), "Full screen off");
        view.update_in(cx, |this, window, cx| {
            this.scene_save_open = true;
            this.save_scene_name("Desk", window, cx);
            this.set_fullscreen(true, window, cx);
            let saved = this.settings.presets.len() - 1;
            this.apply_scene_at(saved, window, cx);
        });
        assert_eq!(said(&view, cx), "Desk");

        // Turning the link on would open its real port.
        view.update(cx, |this, cx| {
            this.settings.prompter_link = true;
            this.toggle_link(cx);
        });
        assert_eq!(said(&view, cx), "Prompter link off");
    }

    #[gpui::test]
    fn a_held_key_is_said_once_after_it_settles(cx: &mut TestAppContext) {
        let (view, cx) = overlay("held", cx);
        let before = view.read_with(cx, |this, _| (this.announcer.text().to_owned(), this.size()));
        cx.simulate_keystrokes("+ + +");
        assert_eq!(view.read_with(cx, |this, _| this.announcer.text().to_owned()), before.0);
        assert_eq!(said(&view, cx), format!("Size {}", before.1 + 30));
        cx.simulate_keystrokes("shift-left");
        assert!(said(&view, cx).starts_with("Position "));
    }

    #[gpui::test]
    fn escape_closes_one_layer_at_a_time(cx: &mut TestAppContext) {
        let (view, cx) = overlay("layers", cx);
        view.update_in(cx, |this, window, cx| {
            this.toggle_settings(window, cx);
            this.open_select = Some("quality");
            this.scene_rename = Some("scene".to_owned());
            this.scene_save_open = true;
        });
        let open = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                (
                    this.scene_save_open,
                    this.scene_rename.is_some(),
                    this.open_select.is_some(),
                    this.settings_tab.is_some(),
                )
            })
        };
        let mut left = Vec::new();
        for _ in 0..4 {
            view.update_in(cx, |this, window, cx| this.close_innermost(window, cx));
            left.push(open(cx));
        }
        assert_eq!(
            left,
            [
                (false, true, true, true),
                (false, false, true, true),
                (false, false, false, true),
                (false, false, false, false)
            ]
        );
    }
}
