//! The Scene library: naming, ids, the Scene limit, ordering, import and export, and which Scene is
//! active. Mirrors `src/scenes.js` of CamFrame 0.9.0. Each operation takes the current library and
//! returns the next one when something changed.

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::settings::{SCENE_LIMIT, Scene, Settings, sanitize_settings};

pub const SCENE_EXPORT_FORMAT: &str = "camframe-scenes";
pub const SCENE_EXPORT_VERSION: u32 = 1;
pub const SCENE_IMPORT_ERROR: &str = "That file is not a valid CamFrame scene export.";
pub const NO_VALID_SCENES: &str = "No valid scenes found.";

/// The Preferences plus the id of the Scene on camera ('' for none).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneLibrary {
    pub settings: Settings,
    pub active_scene_id: String,
}

pub struct ImportResult {
    pub library: SceneLibrary,
    /// Valid entries among the first six, as 0.9.0 counts them, including those without a free slot.
    pub imported_count: usize,
    pub applied_count: usize,
    pub skipped_count: usize,
}

/// Joiners, variation selectors and emoji tags: invisible, so two names with and without them look
/// the same.
fn invisible_when_matching(character: char) -> bool {
    matches!(character, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0020}'..='\u{e007f}' | '\u{e0100}'..='\u{e01ef}')
}

fn name_key(name: &str) -> String {
    name.nfc().filter(|character| !invisible_when_matching(*character)).collect::<String>().to_lowercase()
}

/// Scene names match without regard to case, composed versus decomposed accents, or invisible marks.
pub fn same_name(left: &str, right: &str) -> bool {
    name_key(left) == name_key(right)
}

fn with_scenes(settings: &Settings, scenes: &[Scene]) -> Settings {
    settings.with_patch(&json!({ "presets": scenes }))
}

fn merge_scenes(existing: &[Scene], imported: &[Scene]) -> (Vec<Scene>, usize) {
    let mut skipped = 0;
    let mut next = existing.to_vec();
    for scene in imported {
        if let Some(index) =
            next.iter().position(|candidate| candidate.id == scene.id || same_name(&candidate.name, &scene.name))
        {
            next[index] = Scene { id: next[index].id.clone(), ..scene.clone() };
        } else if next.len() < SCENE_LIMIT {
            next.push(scene.clone());
        } else {
            skipped += 1;
        }
    }
    (sanitize_settings(&json!({ "presets": next })).presets, skipped)
}

/// `importScenes`: accepts an export object (`scenes`, or the older `presets`) or a bare array. The
/// format and version fields are not checked (known gap KG-09).
pub fn import_scenes(library: &SceneLibrary, text: &str) -> Result<ImportResult, String> {
    let payload: Value = serde_json::from_str(text).map_err(|_| SCENE_IMPORT_ERROR.to_string())?;
    let source = match &payload {
        Value::Array(_) => payload.clone(),
        Value::Object(map) => match map.get("scenes") {
            Some(scenes) if !scenes.is_null() => scenes.clone(),
            _ => map.get("presets").cloned().unwrap_or(Value::Null),
        },
        // `null.scenes` throws in JavaScript; a number or string has no Scenes.
        Value::Null => return Err(SCENE_IMPORT_ERROR.into()),
        _ => Value::Null,
    };
    let imported = sanitize_settings(&json!({ "presets": source })).presets;
    if imported.is_empty() {
        return Err(NO_VALID_SCENES.into());
    }
    let (scenes, skipped) = merge_scenes(&library.settings.presets, &imported);
    // Like 0.9.0, only the first six entries are read. The person hears about every valid one after them.
    let unread =
        source.as_array().into_iter().flatten().skip(SCENE_LIMIT).filter_map(crate::settings::sanitize_scene).count();
    Ok(ImportResult {
        library: SceneLibrary {
            settings: with_scenes(&library.settings, &scenes),
            active_scene_id: library.active_scene_id.clone(),
        },
        imported_count: imported.len(),
        applied_count: imported.len() - skipped,
        skipped_count: skipped + unread,
    })
}

/// `sceneExport`: the file Export writes.
pub fn scene_export(settings: &Settings) -> Value {
    json!({ "format": SCENE_EXPORT_FORMAT, "version": SCENE_EXPORT_VERSION, "scenes": settings.presets })
}

#[derive(Debug, PartialEq, Eq)]
pub enum SceneSaveError {
    NameExists,
    Full,
}

/// A checked save into a Scene list. Prepare before building the Scene, then save into the same
/// list without changing it in between.
pub struct SceneSave {
    replacement: Option<usize>,
}

impl SceneSave {
    pub fn prepare(scenes: &[Scene], name: &str, replace: bool) -> Result<Self, SceneSaveError> {
        let replacement = scenes.iter().position(|scene| same_name(&scene.name, name));
        if replacement.is_some() && !replace {
            return Err(SceneSaveError::NameExists);
        }
        if replacement.is_none() && scenes.len() >= SCENE_LIMIT {
            return Err(SceneSaveError::Full);
        }
        Ok(Self { replacement })
    }

    /// Returns the saved index and whether it replaced a Scene. Stores the Scene without sanitizing.
    pub fn save(self, scenes: &mut Vec<Scene>, mut scene: Scene) -> (usize, bool) {
        if let Some(index) = self.replacement {
            scene.id.clone_from(&scenes[index].id);
            scenes[index] = scene;
            (index, true)
        } else {
            let index = scenes.len();
            scenes.push(scene);
            (index, false)
        }
    }
}

pub fn save_look(settings: &Settings, name: &str, id: &str) -> Result<(Settings, String), String> {
    let name = crate::js::slice_utf16(crate::js::trim(name), 40);
    if name.is_empty() {
        return Err("A Scene needs a name.".into());
    }
    let mut save = SceneSave::prepare(&settings.presets, &name, true)
        .map_err(|_| "Full: delete a Scene to save a new one.".to_string())?;
    // Saving a look writes to the first Scene with the chosen id, even if names differ.
    let id = save.replacement.map_or(id, |index| settings.presets[index].id.as_str());
    save.replacement = settings.presets.iter().position(|scene| scene.id == id);
    let scene = Scene { id: id.into(), name, settings: settings.scene_settings(), layout: None };
    let mut scenes = settings.presets.clone();
    save.save(&mut scenes, scene);
    Ok((with_scenes(settings, &scenes), id.into()))
}

pub fn rename_scene(settings: &Settings, id: &str, name: &str) -> Result<Settings, String> {
    let name = crate::js::slice_utf16(crate::js::trim(name), 40);
    if name.is_empty() {
        return Err("A Scene needs a name.".into());
    }
    if settings.presets.iter().any(|s| s.id != id && same_name(&s.name, &name)) {
        return Err("That name is already used.".into());
    }
    let mut scenes = settings.presets.clone();
    if let Some(scene) = scenes.iter_mut().find(|s| s.id == id) {
        scene.name = name;
    }
    Ok(with_scenes(settings, &scenes))
}

pub fn reorder_scene(settings: &Settings, id: &str, target: usize) -> Settings {
    let mut scenes = settings.presets.clone();
    if let Some(index) = scenes.iter().position(|scene| scene.id == id) {
        let moved = scenes.remove(index);
        scenes.insert(target.min(scenes.len()), moved);
    }
    with_scenes(settings, &scenes)
}

/// The nearest usable display, including when the display at a saved point was unplugged.
pub fn work_area_at(
    point: crate::settings::Point,
    areas: &[crate::geometry::Rect],
    primary: crate::geometry::Rect,
) -> crate::geometry::Rect {
    areas
        .iter()
        .min_by_key(|area| {
            let dx = (area.x - point.x).max(0).max(point.x - area.x - area.width);
            let dy = (area.y - point.y).max(0).max(point.y - area.y - area.height);
            i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy)
        })
        .copied()
        .unwrap_or(primary)
}

/// Applying a Scene and drawing its miniature use this same opening.
pub fn apply_scene(
    settings: &Settings,
    scene: &Scene,
    current: crate::geometry::Rect,
    areas: &[crate::geometry::Rect],
    primary: crate::geometry::Rect,
) -> Settings {
    use crate::geometry::{self, LayoutRequest};
    use crate::settings::{LayoutSize, OVERLAY_CHROME, Point};
    if let Some(layout) = scene.layout {
        let point = if layout.position.is_none() {
            scene
                .settings
                .position
                .map(|p| Point { x: p.x + i64::from(OVERLAY_CHROME.left), y: p.y + i64::from(OVERLAY_CHROME.top) })
        } else {
            None
        };
        let area = work_area_at(point.unwrap_or(current.origin()), areas, primary);
        let size = match layout.size {
            LayoutSize::Small => settings.prompter_small_size,
            LayoutSize::Pixels(size) => size,
        };
        let request = LayoutRequest {
            shape: settings.shape,
            size,
            spot: layout.position,
            point,
            margin: layout.margin.unwrap_or(if layout.position.is_some() { settings.prompter_margin } else { 0 }),
            within_right: layout.within_right,
        };
        if (request.spot.is_some() || point.is_some())
            && let Ok(plan) = geometry::plan_compact_layout(request, area, None)
        {
            return settings.with_patch(&json!({"size":plan.size,"position":plan.position}));
        }
        let position = scene
            .settings
            .position
            .map(|p| geometry::keep_on_work_area(p, geometry::window_size(settings.shape, scene.settings.size), area));
        settings.with_patch(&json!({"size":scene.settings.size,"position":position}))
    } else {
        let mut next = settings.with_patch(&serde_json::to_value(&scene.settings).expect("Scene settings serialize"));
        if let Some(saved) = scene.settings.position {
            let bounds = geometry::window_size(next.shape, next.size).at(saved);
            if !geometry::is_on_screen(bounds, areas) {
                let area = work_area_at(saved, areas, primary);
                next.position = Some(geometry::keep_on_work_area(saved, bounds, area));
            }
        } else {
            next.position = Some(current.origin());
        }
        next
    }
}

/// How long "Undo changes" stays offered after the last edit that followed into a Scene.
const CHANGE_UNDO_MS: u64 = 10_000;
/// How long "Undo delete" stays offered after a Scene is deleted.
const DELETE_UNDO_MS: u64 = 6_000;
/// How long a Scene shows its "saved" flash after an edit followed into it.
const SAVED_FLASH_MS: u64 = 1_800;

struct Change {
    scene: Scene,
    look: crate::settings::SceneSettings,
    until: u64,
}
struct Removal {
    scene: Scene,
    index: usize,
    active: bool,
    until: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoKind {
    Delete,
    Change,
}

#[derive(Default)]
pub struct SceneEdits {
    change: Option<Change>,
    removal: Option<Removal>,
}

impl SceneEdits {
    pub fn clear_change(&mut self) {
        self.change = None;
    }
    pub fn clear_delete(&mut self) {
        self.removal = None;
    }
    pub fn undo_target(&self, active_id: &str, now: u64) -> Option<UndoKind> {
        if self.can_undo_delete(now) {
            Some(UndoKind::Delete)
        } else if self.can_undo_change(active_id, now) {
            Some(UndoKind::Change)
        } else {
            None
        }
    }
    /// The deleted Scene, where it stood, and the share (1.0 down to 0.0) of its undo time left.
    pub fn removal_preview(&self, now: u64) -> Option<(&Scene, usize, f32)> {
        self.removal
            .as_ref()
            .filter(|r| now < r.until)
            .map(|r| (&r.scene, r.index, (r.until - now) as f32 / DELETE_UNDO_MS as f32))
    }
    /// The share (1.0 down to 0.0) of the Scene's "Undo changes" time left, if it is offered.
    pub fn change_share(&self, id: &str, now: u64) -> Option<f32> {
        self.change_remaining(id, now).map(|remaining| remaining as f32 / CHANGE_UNDO_MS as f32)
    }
    /// True for a short moment after an edit followed into the Scene.
    pub fn just_saved(&self, id: &str, now: u64) -> bool {
        self.change_remaining(id, now).is_some_and(|remaining| remaining > CHANGE_UNDO_MS - SAVED_FLASH_MS)
    }
    fn change_remaining(&self, id: &str, now: u64) -> Option<u64> {
        self.change.as_ref().filter(|c| c.scene.id == id && now < c.until).map(|c| c.until - now)
    }
    pub fn can_undo_change(&self, id: &str, now: u64) -> bool {
        self.change.as_ref().is_some_and(|c| c.scene.id == id && now < c.until)
    }
    pub fn can_undo_delete(&self, now: u64) -> bool {
        self.removal.as_ref().is_some_and(|r| now < r.until)
    }
    pub fn follow(&mut self, before: &Settings, next: Settings, id: &str, patch: &Value, now: u64) -> Settings {
        let Some(scene) = before.presets.iter().find(|s| s.id == id) else { return next };
        let keys = patch.as_object().map(|m| m.keys().map(String::as_str).collect::<Vec<_>>()).unwrap_or_default();
        let reference =
            if scene.layout.is_some() { before.scene_settings().to_json() } else { scene.settings.to_json() };
        let live = next.scene_settings().to_json();
        let changed: serde_json::Map<String, Value> = live
            .into_iter()
            .filter(|(key, value)| {
                !["cameraId", "cameraLabel", "overlayResolution"].contains(&key.as_str())
                    && keys.contains(&key.as_str())
                    && reference.get(key) != Some(value)
            })
            .collect();
        if changed.is_empty() {
            return next;
        }
        if let Some(change) = &mut self.change
            && change.scene.id == id
        {
            change.until = now + CHANGE_UNDO_MS;
        } else {
            self.change =
                Some(Change { scene: scene.clone(), look: before.scene_settings(), until: now + CHANGE_UNDO_MS });
        }
        let settings = if scene.layout.is_some() {
            next.scene_settings()
        } else {
            let mut saved = scene.settings.to_json();
            saved.extend(changed);
            crate::settings::scene_settings_from(&Value::Object(saved))
        };
        let mut scenes = next.presets.clone();
        if let Some(target) = scenes.iter_mut().find(|s| s.id == id) {
            target.settings = settings;
            target.layout = None;
        }
        with_scenes(&next, &scenes)
    }
    pub fn undo_change(&mut self, settings: &Settings, id: &str, now: u64) -> Option<Settings> {
        if !self.can_undo_change(id, now) {
            return None;
        }
        let change = self.change.take()?;
        let current = settings.presets.iter().find(|s| s.id == id)?;
        let mut scene = change.scene;
        scene.name = current.name.clone();
        let mut next = settings.clone();
        if scene.layout.is_some() {
            let mut look = change.look.to_json();
            for key in ["cameraId", "cameraLabel", "overlayResolution", "size", "position"] {
                look.remove(key);
            }
            next = next.with_patch(&Value::Object(look));
        }
        let scenes =
            next.presets.iter().map(|s| if s.id == id { scene.clone() } else { s.clone() }).collect::<Vec<_>>();
        Some(with_scenes(&next, &scenes))
    }
    pub fn delete(&mut self, settings: &Settings, id: &str, active: bool, now: u64) -> Option<Settings> {
        let index = settings.presets.iter().position(|s| s.id == id)?;
        self.removal =
            Some(Removal { scene: settings.presets[index].clone(), index, active, until: now + DELETE_UNDO_MS });
        let scenes = settings.presets.iter().filter(|s| s.id != id).cloned().collect::<Vec<_>>();
        Some(with_scenes(settings, &scenes))
    }
    pub fn restore_delete(&mut self, settings: &Settings, now: u64) -> Option<(Settings, Option<String>)> {
        if !self.can_undo_delete(now) {
            self.removal = None;
            return None;
        }
        let removed = self.removal.take()?;
        if settings.presets.len() >= SCENE_LIMIT
            || settings.presets.iter().any(|s| s.id == removed.scene.id || same_name(&s.name, &removed.scene.name))
        {
            return None;
        }
        let mut scenes = settings.presets.clone();
        let id = removed.scene.id.clone();
        scenes.insert(removed.index.min(scenes.len()), removed.scene);
        Some((with_scenes(settings, &scenes), removed.active.then_some(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{LayoutSize, SceneLayout, Spot};

    #[test]
    fn import_counts_additions_replacements_and_skips() {
        let scene = |i: usize| json!({"id":format!("id-{i}"), "name":format!("Scene {i}"), "settings":{}});
        let existing: Vec<_> = (0..SCENE_LIMIT - 1).map(scene).collect();
        let library =
            SceneLibrary { settings: sanitize_settings(&json!({"presets":existing})), active_scene_id: String::new() };
        let four = json!([scene(10), scene(11), scene(12), scene(13)]);
        let result = import_scenes(&library, &four.to_string()).unwrap();
        assert_eq!((result.imported_count, result.applied_count, result.skipped_count), (4, 1, 3));
        assert_eq!(result.library.settings.presets.len(), SCENE_LIMIT);
        let full = import_scenes(&result.library, &json!([scene(11), scene(0)]).to_string()).unwrap();
        assert_eq!((full.applied_count, full.skipped_count), (1, 1));
        let extra: Vec<_> = (0..=SCENE_LIMIT).map(scene).collect();
        let larger = import_scenes(&library, &json!(extra).to_string()).unwrap();
        assert_eq!((larger.applied_count, larger.skipped_count), (SCENE_LIMIT, 1));
        // A seventh entry is not read, also when it matches a Scene that is already there.
        let mut seventh: Vec<_> = (10..10 + SCENE_LIMIT).map(scene).collect();
        seventh.push(json!({"id":"id-0", "name":"Renamed", "settings":{}}));
        let unread = import_scenes(&library, &json!(seventh).to_string()).unwrap();
        assert_eq!((unread.applied_count, unread.skipped_count), (1, SCENE_LIMIT));
        assert_eq!(unread.library.settings.presets[0].name, "Scene 0");
    }

    #[test]
    fn link_save_checks_duplicate_names_before_the_limit() {
        let mut presets = Vec::new();
        let settings = Settings::default().scene_settings();
        for i in 0..SCENE_LIMIT {
            let name = format!("Scene {i}");
            SceneSave::prepare(&presets, &name, false)
                .unwrap()
                .save(&mut presets, Scene { id: format!("id-{i}"), name, settings: settings.clone(), layout: None });
        }

        assert_eq!(SceneSave::prepare(&presets, "SCENE 1", false).err(), Some(SceneSaveError::NameExists));
        assert_eq!(SceneSave::prepare(&presets, "New", true).err(), Some(SceneSaveError::Full));

        let (index, replaced) = SceneSave::prepare(&presets, "SCENE 1", true)
            .unwrap()
            .save(&mut presets, Scene { id: "unused".into(), name: "SCENE 1".into(), settings, layout: None });
        assert_eq!((index, replaced), (1, true));
        assert_eq!(presets.len(), SCENE_LIMIT);
        assert_eq!(presets[1].id, "id-1");
        assert_eq!(presets[1].name, "SCENE 1");
        assert_eq!(presets[2].id, "id-2");
    }

    #[test]
    fn link_save_keeps_the_layout_and_serialized_scene() {
        let mut presets = Vec::new();
        let scene = Scene {
            id: "preset-1-2".into(),
            name: "Corner".into(),
            settings: Settings::default().scene_settings(),
            layout: Some(SceneLayout {
                size: LayoutSize::Small,
                position: Some(Spot::Right),
                margin: Some(12),
                within_right: Some(0.5),
            }),
        };
        let serialized = serde_json::to_vec(&scene).unwrap();
        let (index, replaced) = SceneSave::prepare(&presets, &scene.name, false).unwrap().save(&mut presets, scene);
        assert_eq!((index, replaced), (0, false));
        assert_eq!(serde_json::to_vec(&presets[0]).unwrap(), serialized);
    }

    #[test]
    fn save_look_still_replaces_by_id_after_checking_the_name() {
        let (settings, id) = save_look(&Settings::default(), "Old", "desk").unwrap();
        let (settings, saved_id) = save_look(&settings, "  New  ", &id).unwrap();
        assert_eq!(saved_id, id);
        assert_eq!(settings.presets.len(), 1);
        assert_eq!(settings.presets[0].name, "New");
    }

    #[test]
    fn keyboard_undo_restores_a_delete_before_an_active_scene_change() {
        let (settings, id) = save_look(&Settings::default(), "Desk", "desk").unwrap();
        let (settings, other) = save_look(&settings, "Other", "other").unwrap();
        let mut edits = SceneEdits::default();
        let next = settings.with_patch(&json!({"shape":"portrait"}));
        let changed = edits.follow(&settings, next, &id, &json!({"shape":"portrait"}), 10);
        let _deleted = edits.delete(&changed, &other, false, 20).unwrap();
        assert_eq!(edits.removal_preview(20).map(|(_, i, share)| (i, share)), Some((1, 1.0)));
        assert_eq!(edits.undo_target(&id, 30), Some(UndoKind::Delete));
        assert_eq!(edits.removal_preview(30).map(|(_, i, share)| (i, share)), Some((1, 5990.0 / 6000.0)));
        assert_eq!(edits.change_share(&id, 30), Some(9980.0 / 10000.0));
        assert!(edits.removal_preview(6020).is_none());
        assert_eq!(edits.undo_target(&id, 6020), Some(UndoKind::Change));
        assert_eq!(edits.undo_target("another", 6020), None);
        assert_eq!(edits.change_share("another", 30), None);
        assert_eq!(edits.undo_target(&id, 10010), None);
        assert_eq!(edits.change_share(&id, 10010), None);
    }

    #[test]
    fn a_followed_edit_flashes_saved_for_its_first_moment_and_restarts_on_the_next_edit() {
        let (settings, id) = save_look(&Settings::default(), "Desk", "desk").unwrap();
        let mut edits = SceneEdits::default();
        assert!(!edits.just_saved(&id, 0));
        let next = settings.with_patch(&json!({"shape":"portrait"}));
        let changed = edits.follow(&settings, next, &id, &json!({"shape":"portrait"}), 1000);
        assert!(edits.just_saved(&id, 1000));
        assert!(edits.just_saved(&id, 2799));
        assert!(!edits.just_saved(&id, 2800));
        assert!(!edits.just_saved("another", 1000));
        assert_eq!(edits.change_share(&id, 6000), Some(0.5));
        let again = changed.with_patch(&json!({"shape":"landscape"}));
        edits.follow(&changed, again, &id, &json!({"shape":"landscape"}), 5000);
        assert!(edits.just_saved(&id, 5000));
        assert_eq!(edits.change_share(&id, 5000), Some(1.0));
    }

    #[test]
    fn saving_a_seventh_scene_refuses_without_eviction() {
        let mut settings = Settings::default();
        for i in 0..6 {
            settings = save_look(&settings, &format!("Scene {i}"), &format!("id-{i}")).unwrap().0;
        }
        assert!(save_look(&settings, "Seventh", "seventh").is_err());
        assert_eq!(settings.presets.len(), 6);
        let (replaced, id) = save_look(&settings, "SCENE 0", "other-id").unwrap();
        assert_eq!(id, "id-0");
        assert_eq!(replaced.presets.len(), 6);
    }

    #[test]
    fn autosave_excludes_camera_quality_and_undo_keeps_a_later_rename() {
        let (settings, id) = save_look(&Settings::default(), "Desk", "desk").unwrap();
        let mut edits = SceneEdits::default();
        let next =
            settings.with_patch(&json!({"shape":"portrait","cameraId":"new-camera","overlayResolution":"2160p"}));
        let next = edits.follow(
            &settings,
            next,
            &id,
            &json!({"shape":"portrait","cameraId":"new-camera","overlayResolution":"2160p"}),
            10,
        );
        assert_eq!(next.presets[0].settings.shape, crate::settings::Shape::Portrait);
        assert_eq!(next.presets[0].settings.camera_id, "");
        let next = rename_scene(&next, &id, "Studio").unwrap();
        let restored = edits.undo_change(&next, &id, 20).unwrap();
        assert_eq!(restored.presets[0].name, "Studio");
        assert_eq!(restored.presets[0].settings.shape, crate::settings::Shape::Circle);
        assert!(edits.undo_change(&restored, &id, 21).is_none());
    }

    #[test]
    fn deletion_undo_expires_and_never_overwrites_a_new_namesake() {
        let (settings, id) = save_look(&Settings::default(), "Desk", "desk").unwrap();
        let mut edits = SceneEdits::default();
        let deleted = edits.delete(&settings, &id, true, 100).unwrap();
        assert!(edits.restore_delete(&deleted, 6100).is_none());
        let deleted = edits.delete(&settings, &id, true, 100).unwrap();
        let (namesake, _) = save_look(&deleted, "Desk", "new").unwrap();
        assert!(edits.restore_delete(&namesake, 101).is_none());
    }

    #[test]
    fn names_match_across_case_accents_and_joiners() {
        assert!(same_name("Desk", "DESK"));
        assert!(same_name("Caf\u{e9}", "Cafe\u{301}"));
        assert!(same_name("👍\u{fe0f}", "👍"));
        assert!(!same_name("Desk", "Desk 2"));
    }
}
