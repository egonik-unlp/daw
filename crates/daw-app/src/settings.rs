//! The app's own settings, kept in the user's config folder next to the recent projects and never
//! in a project. For now that is only the language the interface speaks.

use std::path::{Path, PathBuf};

use daw_model::Language;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The language the user chose. `None` follows the system's.
    #[serde(default)]
    pub language: Option<Language>,
}

impl Settings {
    /// The language to speak, given the system's.
    pub fn language(&self, system: Language) -> Language {
        self.language.unwrap_or(system)
    }
}

fn config_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("daw").join("settings.json"))
}

/// The system's language, from `LC_ALL`, `LC_MESSAGES` and `LANG` on Linux and from the user's
/// interface languages on Windows. Any Spanish means Spanish, and anything else English.
pub fn system_language() -> Language {
    sys_locale::get_locale().map(|tag| Language::from_tag(&tag)).unwrap_or_default()
}

/// The settings as saved. A missing or broken file means the defaults, which follow the system: a
/// lost setting isn't worth a message, so it only goes to the log.
pub fn load() -> Settings {
    config_file().map(|f| load_from(&f)).unwrap_or_default()
}

pub fn load_from(file: &Path) -> Settings {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::default(),
        Err(e) => {
            log::warn!("could not read the settings at {}: {e}", file.display());
            return Settings::default();
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        log::warn!("the settings at {} are damaged, so the defaults apply: {e}", file.display());
        Settings::default()
    })
}

/// Failures only go to the log, like the recent projects list.
pub fn save(settings: &Settings) {
    let Some(file) = config_file() else {
        return;
    };
    if let Err(e) = save_to(&file, settings) {
        log::warn!("could not save the settings: {e}");
    }
}

/// Writes through a temporary file, so a crash can't leave half a settings file.
pub fn save_to(file: &Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(file.parent().expect("has a parent"))?;
    let temporary = file.with_extension("json.saving");
    std::fs::write(&temporary, serde_json::to_string_pretty(settings)?)?;
    daw_model::file::replace(&temporary, file)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Relaxed);
            let path = std::env::temp_dir().join(format!("daw-settings-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn with_no_choice_the_system_decides() {
        let settings = Settings::default();
        assert_eq!(settings.language(Language::Spanish), Language::Spanish);
        assert_eq!(settings.language(Language::English), Language::English);
    }

    #[test]
    fn a_choice_overrides_the_system() {
        let settings = Settings { language: Some(Language::English) };
        assert_eq!(settings.language(Language::Spanish), Language::English);
    }

    #[test]
    fn a_choice_is_remembered() {
        let folder = Folder::new();
        let file = folder.0.join("daw").join("settings.json");
        let chosen = Settings { language: Some(Language::Spanish) };
        save_to(&file, &chosen).unwrap();
        assert_eq!(load_from(&file), chosen);
        assert!(std::fs::read_to_string(&file).unwrap().contains("\"es\""));
        save_to(&file, &Settings::default()).unwrap();
        assert_eq!(load_from(&file), Settings::default(), "and following the system again too");
        assert!(!file.with_extension("json.saving").exists());
    }

    #[test]
    fn a_missing_or_broken_file_follows_the_system() {
        let folder = Folder::new();
        let file = folder.0.join("settings.json");
        assert_eq!(load_from(&file), Settings::default());
        std::fs::write(&file, "{\"language\": \"klingon\"").unwrap();
        assert_eq!(load_from(&file), Settings::default());
    }
}
