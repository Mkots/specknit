//! The feature directories of a project, and the ID group that each one owns.

use std::io;
use std::path::{Path, PathBuf};

use crate::ident::{GroupError, group_for_dir};

/// A directory below `specs/` and the group it owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureGroup {
    pub dir: PathBuf,
    pub group: Result<String, GroupError>,
}

/// All feature directories below `specs_dir`, sorted by name. A missing
/// `specs_dir` has no features. Hidden directories are not features.
pub fn feature_groups(specs_dir: &Path) -> io::Result<Vec<FeatureGroup>> {
    let entries = match std::fs::read_dir(specs_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut features = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        features.push(FeatureGroup {
            dir: entry.path(),
            group: group_for_dir(&name),
        });
    }
    features.sort_by(|a, b| a.dir.cmp(&b.dir));
    Ok(features)
}

/// The feature directory that already owns `group`, if any. Call this before
/// creating a feature: two features may not share a group.
pub fn group_owner(specs_dir: &Path, group: &str) -> io::Result<Option<PathBuf>> {
    let features = feature_groups(specs_dir)?;
    Ok(features
        .into_iter()
        .find(|feature| feature.group.as_deref() == Ok(group))
        .map(|feature| feature.dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_owner_of_a_group() {
        let root = tempfile::tempdir().unwrap();
        let specs = root.path().join("specs");
        assert_eq!(group_owner(&specs, "login").unwrap(), None);
        std::fs::create_dir_all(specs.join("001-login")).unwrap();
        std::fs::write(specs.join("002-notes"), "a file, not a feature").unwrap();
        let owner = group_owner(&specs, "login").unwrap();
        assert_eq!(owner, Some(specs.join("001-login")));
        assert_eq!(group_owner(&specs, "notes").unwrap(), None);
    }

    #[test]
    fn features_are_visible_directories_in_order() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(feature_groups(root.path()).unwrap(), []);
        for name in ["002-b", "001-a", ".hidden"] {
            std::fs::create_dir(root.path().join(name)).unwrap();
        }
        std::fs::write(root.path().join("notes.md"), "").unwrap();
        let features = feature_groups(root.path()).unwrap();
        let dirs: Vec<_> = features.into_iter().map(|feature| feature.dir).collect();
        assert_eq!(dirs, ["001-a", "002-b"].map(|name| root.path().join(name)));
    }
}
