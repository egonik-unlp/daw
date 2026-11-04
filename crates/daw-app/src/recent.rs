//! Recent projects, kept in the user's config folder and not with any project.

use std::path::{Path, PathBuf};

const KEPT: usize = 10;

fn config_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("daw").join("recent.json"))
}

/// Puts `folder` first, without duplicates, up to the number kept.
pub fn updated(list: Vec<String>, folder: &str) -> Vec<String> {
    let others = list.into_iter().filter(|p| p != folder);
    std::iter::once(folder.to_string()).chain(others).take(KEPT).collect()
}

/// The list as it stands, leaving out folders that no longer hold a project.
pub fn load() -> Vec<String> {
    let Some(text) = config_file().and_then(|f| std::fs::read_to_string(f).ok()) else {
        return Vec::new();
    };
    let list: Vec<String> = serde_json::from_str(&text).unwrap_or_default();
    list.into_iter()
        .filter(|p| Path::new(p).join(daw_model::file::FILE_NAME).exists())
        .collect()
}

/// A lost list isn't worth bothering the user about, so failures only go to the log.
pub fn remember(folder: &Path) {
    let Some(file) = config_file() else {
        return;
    };
    let list = updated(load(), &folder.display().to_string());
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(file.parent().expect("has a parent"))?;
        std::fs::write(&file, serde_json::to_string_pretty(&list)?)
    };
    if let Err(e) = write() {
        log::warn!("could not update the recent projects list: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_comes_first_without_duplicates() {
        let list = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(updated(list, "b"), ["b", "a", "c"]);
    }

    #[test]
    fn the_list_stays_short() {
        let list: Vec<String> = (0..KEPT).map(|i| i.to_string()).collect();
        let result = updated(list, "new");
        assert_eq!(result.len(), KEPT);
        assert_eq!(result[0], "new");
    }
}
