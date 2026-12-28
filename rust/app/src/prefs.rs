//! Opens and saves Preferences in the app's own folder ("CamFrame Rust"). On the first start the
//! Preferences of CamFrame 0.9.0 are copied once; 0.9.0's own file is only read.

use std::path::{Path, PathBuf};

use camframe_core::settings::{Settings, preferences_from_document};
use camframe_core::store::{
    DocumentStatus, ELECTRON_FOLDER, FRAME_DEFAULTS_VERSION, PREFERENCES_FILE, PreferencesStore, config_root,
};

#[derive(serde::Serialize)]
struct RustPreferences<'a> {
    #[serde(flatten)]
    settings: &'a Settings,
    #[serde(rename = "rustFrameDefaultsVersion")]
    frame_defaults_version: u8,
}

const NO_FOLDER: &str = "Changes are not being saved. CamFrame cannot find its settings folder. Restart CamFrame.";
const COPY: &str = "Changes are not being saved. Your earlier CamFrame settings could not be copied. Check folder access, then restart CamFrame.";
const READ: &str =
    "Changes are not being saved. The settings file could not be read. Check file access, then restart CamFrame.";
const WRITE: &str = "Changes are not being saved. Check free space and file access. CamFrame keeps trying.";

/// How long after a failed write the next try follows.
pub const SAVE_RETRY_MS: u64 = 10_000;

pub struct Prefs {
    /// Why changes are not being saved now.
    warning: Option<&'static str>,
    store: Option<PreferencesStore>,
}

impl Prefs {
    /// Opens the store under `root` (the system app-data folder unless a test passes its own) and
    /// loads the Preferences to start with.
    pub fn open(root: Option<PathBuf>) -> (Prefs, Settings) {
        let root = root.or_else(|| config_root(|name| std::env::var(name).ok()));
        let Some(root) = root else {
            eprintln!("CamFrame: no app-data folder; Preferences will not be saved");
            return (Prefs { store: None, warning: Some(NO_FOLDER) }, preferences_from_document(None));
        };
        let store = PreferencesStore::in_folder(&root);
        let electron = electron_preferences(&root);
        if let Err(error) = store.adopt_from(&electron) {
            eprintln!("CamFrame: could not copy the CamFrame 0.9.0 Preferences: {error}");
            // Use them for this run and write nothing, so the next start can try the copy again.
            let text = std::fs::read_to_string(electron).ok();
            return (Prefs { store: None, warning: Some(COPY) }, preferences_from_document(text.as_deref()));
        }
        let text = store.read();
        eprintln!("CamFrame: Preferences load: {:?}", store.load_outcome());
        let mut settings = preferences_from_document(text.as_deref());
        let document = text.as_deref().and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
        let frame_version = document.as_ref().and_then(|value| value["rustFrameDefaultsVersion"].as_u64());
        let unreadable = matches!(store.load_outcome().map(|load| load.primary), Some(DocumentStatus::Unreadable(_)));
        let mut prefs = Prefs { store: Some(store), warning: unreadable.then_some(READ) };
        // Earlier, unreleased test builds inherited the old app's frame. Reset it once;
        // subsequent saves record the migration so a newly chosen frame survives restarts.
        if frame_version.unwrap_or(0) < u64::from(FRAME_DEFAULTS_VERSION) {
            settings.border_width = 0;
            settings.border_color = "#ffffff".into();
            let _ = prefs.save(&settings);
        }
        (prefs, settings)
    }

    pub fn warning(&self) -> Option<&'static str> {
        self.warning
    }

    /// A failed write may work later. The other reasons stay until a restart.
    pub fn can_retry(&self) -> bool {
        self.warning == Some(WRITE)
    }

    pub fn save(&mut self, settings: &Settings) -> Result<(), &'static str> {
        let Some(store) = &self.store else { return Err(self.warning.unwrap_or(NO_FOLDER)) };
        if matches!(store.load_outcome().map(|load| load.primary), Some(DocumentStatus::Unreadable(_))) {
            return Err(READ);
        }
        let result =
            serde_json::to_string_pretty(&RustPreferences { settings, frame_defaults_version: FRAME_DEFAULTS_VERSION })
                .map_err(std::io::Error::from)
                .and_then(|text| store.write(&text))
                .map_err(|error| {
                    // Settings shows a plain reason. The log keeps the exact one.
                    eprintln!("CamFrame: could not save Preferences to {}: {error}", store.path().display());
                    WRITE
                });
        self.warning = result.err();
        result
    }
}

fn electron_preferences(root: &Path) -> PathBuf {
    root.join(ELECTRON_FOLDER).join(PREFERENCES_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use camframe_core::settings::Shape;
    use camframe_core::store::APP_FOLDER;

    #[test]
    fn startup_keeps_the_load_outcome_after_automatic_migration_and_saves() {
        use camframe_core::store::{DocumentStatus, LoadOutcome, LoadSource};
        use std::fs;

        for primary in ["missing", "damaged", "unreadable"] {
            for backup in [false, true] {
                let root = std::env::temp_dir()
                    .join(format!("camframe-startup-outcome-{primary}-{backup}-{}", std::process::id()));
                let _ = fs::remove_dir_all(&root);
                let file = root.join(APP_FOLDER).join(PREFERENCES_FILE);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                match primary {
                    "damaged" => fs::write(&file, "{private-primary").unwrap(),
                    "unreadable" => fs::create_dir(&file).unwrap(),
                    _ => {}
                }
                if backup {
                    fs::write(file.with_file_name("preferences.last-good.json"), r#"{"schemaVersion":15,"size":350}"#)
                        .unwrap();
                }
                let primary_status = match primary {
                    "missing" => DocumentStatus::Missing,
                    "damaged" => DocumentStatus::Damaged,
                    _ => DocumentStatus::Unreadable(fs::read(&file).unwrap_err().kind()),
                };
                let (mut prefs, settings) = Prefs::open(Some(root.clone()));
                let recovered = primary != "missing" && backup;
                let expected = LoadOutcome {
                    source: if recovered { LoadSource::Backup } else { LoadSource::Defaults },
                    primary: primary_status,
                    backup: (primary != "missing").then_some(if backup {
                        DocumentStatus::Valid
                    } else {
                        DocumentStatus::Missing
                    }),
                };
                assert_eq!(settings.size, if recovered { 350 } else { 288 });
                assert_eq!(prefs.save(&settings), if primary == "unreadable" { Err(READ) } else { Ok(()) });
                assert_eq!(prefs.store.as_ref().unwrap().load_outcome(), Some(expected));
                fs::remove_dir_all(root).unwrap();
            }
        }
    }

    #[test]
    fn save_notice_lasts_until_success() {
        let root = std::env::temp_dir().join(format!("camframe-save-notice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (mut prefs, settings) = Prefs::open(Some(root.clone()));
        let file = root.join(APP_FOLDER).join(PREFERENCES_FILE);
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        let mut voice = camframe_core::announcer::Announcer::default();
        for first in [true, false] {
            assert_eq!(prefs.save(&settings), Err(WRITE));
            assert_eq!(prefs.warning(), Some(WRITE));
            assert_eq!(voice.watch("preferences", prefs.warning().unwrap()), first);
        }
        std::fs::remove_dir(&file).unwrap();
        prefs.save(&settings).unwrap();
        assert_eq!(prefs.warning(), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn border_reset_case(label: &str, folder: &str) {
        let root = std::env::temp_dir().join(format!("camframe-border-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = root.join(folder).join(PREFERENCES_FILE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let old = r##"{"schemaVersion":15,"size":320,"borderWidth":6,"borderColor":"#ff8800"}"##;
        std::fs::write(&file, old).unwrap();

        let expected = if folder == ELECTRON_FOLDER {
            (6, "#ff8800")
        } else {
            // Even an identical Electron file cannot make an earlier Rust file a new import.
            let electron = electron_preferences(&root);
            std::fs::create_dir_all(electron.parent().unwrap()).unwrap();
            std::fs::write(electron, old).unwrap();
            (0, "#ffffff")
        };
        let (_, settings) = Prefs::open(Some(root.clone()));
        assert_eq!((settings.border_width, settings.border_color.as_str()), expected, "{label}");
        assert_eq!(settings.size, 320, "other preferences stay unchanged");
        let (_, reopened) = Prefs::open(Some(root.clone()));
        assert_eq!((reopened.border_width, reopened.border_color.as_str()), expected);
        if folder == ELECTRON_FOLDER {
            assert_eq!(std::fs::read_to_string(file).unwrap(), old, "0.9.0 is read-only");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imported_preferences_keep_the_camera_border() {
        border_reset_case("import", ELECTRON_FOLDER);
    }

    #[test]
    fn a_failed_first_copy_shows_the_old_settings_and_is_tried_again() {
        let root = std::env::temp_dir().join(format!("camframe-copy-blocked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let electron = electron_preferences(&root);
        std::fs::create_dir_all(electron.parent().unwrap()).unwrap();
        let old = r##"{"schemaVersion":15,"size":320,"borderWidth":6,"borderColor":"#ff8800"}"##;
        std::fs::write(&electron, old).unwrap();
        // A plain file where the app's own folder should be stops the copy.
        std::fs::write(root.join(APP_FOLDER), "").unwrap();
        let (mut prefs, settings) = Prefs::open(Some(root.clone()));
        assert_eq!((settings.size, settings.border_width), (320, 6));
        assert_eq!(prefs.warning(), Some(COPY));
        assert!(!prefs.can_retry());
        assert_eq!(prefs.save(&settings), Err(COPY));
        assert!(root.join(APP_FOLDER).is_file(), "nothing is written over it");
        assert_eq!(std::fs::read_to_string(&electron).unwrap(), old, "0.9.0 is read-only");
        std::fs::remove_file(root.join(APP_FOLDER)).unwrap();
        let (_, settings) = Prefs::open(Some(root.clone()));
        assert_eq!((settings.size, settings.border_width, settings.border_color.as_str()), (320, 6, "#ff8800"));
        let copy = std::fs::read_to_string(root.join(APP_FOLDER).join(PREFERENCES_FILE)).unwrap();
        assert!(copy.contains("rustFrameDefaultsVersion"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn earlier_test_preferences_start_without_a_camera_border() {
        border_reset_case("earlier-test", APP_FOLDER);
    }

    #[test]
    fn a_border_chosen_after_the_reset_survives_a_restart() {
        let root = std::env::temp_dir().join(format!("camframe-border-choice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (mut prefs, mut settings) = Prefs::open(Some(root.clone()));
        assert_eq!((settings.border_width, settings.border_color.as_str()), (0, "#ffffff"));
        settings.border_width = 4;
        settings.border_color = "#123456".into();
        prefs.save(&settings).unwrap();
        let (_, reopened) = Prefs::open(Some(root.clone()));
        assert_eq!((reopened.border_width, reopened.border_color.as_str()), (4, "#123456"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn startup_migration_and_later_saves_keep_unreadable_preferences() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        for version in [0, 1] {
            for spare in [None, Some("{broken"), Some(r#"{"schemaVersion":15,"size":350}"#)] {
                let root = std::env::temp_dir().join(format!(
                    "camframe-unreadable-{version}-{}-{}",
                    spare.unwrap_or("missing").len(),
                    std::process::id()
                ));
                let _ = fs::remove_dir_all(&root);
                let file = root.join(APP_FOLDER).join(PREFERENCES_FILE);
                let last_good = file.with_file_name("preferences.last-good.json");
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                let original = format!(
                    r#"{{"schemaVersion":15,"size":412,"rustFrameDefaultsVersion":{version},"presets":[{{"id":"saved","name":"Saved Interview","settings":{{"size":412}}}}]}}"#
                );
                fs::write(&file, &original).unwrap();
                if let Some(text) = spare {
                    fs::write(&last_good, text).unwrap();
                }
                let permissions = fs::metadata(&file).unwrap().permissions();
                fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
                assert_eq!(fs::read(&file).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);

                let (mut prefs, settings) = Prefs::open(Some(root.clone()));
                assert_eq!(prefs.save(&settings), Err(READ));
                fs::set_permissions(&file, permissions).unwrap();
                assert_eq!(prefs.save(&settings), Err(READ));

                assert_eq!(fs::read_to_string(&file).unwrap(), original, "version {version}, spare {spare:?}");
                assert_eq!(fs::read_to_string(&last_good).ok().as_deref(), spare);
                let (_, restored) = Prefs::open(Some(root.clone()));
                assert_eq!(restored.size, 412);
                assert_eq!(restored.presets[0].name, "Saved Interview");
                fs::remove_dir_all(root).unwrap();
            }
        }
    }

    #[test]
    fn the_first_start_opens_with_the_090_look_and_saves_to_its_own_folder() {
        let root = std::env::temp_dir().join(format!("camframe-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let electron = electron_preferences(&root);
        std::fs::create_dir_all(electron.parent().unwrap()).unwrap();
        std::fs::write(&electron, r#"{"schemaVersion":15,"shape":"portrait","size":320}"#).unwrap();

        let (mut prefs, settings) = Prefs::open(Some(root.clone()));
        assert_eq!((settings.shape, settings.size), (Shape::Portrait, 320));
        prefs.save(&Settings { size: 400, ..settings }).unwrap();

        let (_, reopened) = Prefs::open(Some(root.clone()));
        assert_eq!(reopened.size, 400);
        let own = std::fs::read_to_string(root.join(APP_FOLDER).join(PREFERENCES_FILE)).unwrap();
        assert!(own.starts_with("{\n  \"schemaVersion\": 15,"), "same layout as 0.9.0's file");
        assert!(std::fs::read_to_string(&electron).unwrap().contains("320"), "0.9.0's file is untouched");
        std::fs::remove_dir_all(root).unwrap();
    }
}
