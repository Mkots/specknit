//! Locating the project and its fixed paths, which are Spec Kit's.

pub mod features;

use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

use features::FeatureGroup;

/// The settings, in the root of the project, see [`crate::config`].
pub const CONFIG_FILE: &str = "specknit.toml";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    root: PathBuf,
}

impl Project {
    /// A project rooted at `root`, whether or not it was initialized.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Project { root: root.into() }
    }

    // [impl:monorepo/fr-001#1]
    /// The nearest directory from `start` upwards that holds `.specify/`.
    pub fn find(start: &Path) -> Option<Self> {
        start
            .ancestors()
            .find(|dir| dir.join(".specify").is_dir())
            .map(Project::at)
    }

    /// Like [`Project::find`], for commands that need an initialized project.
    pub fn require(start: &Path) -> Result<Self> {
        Project::find(start).ok_or_else(|| {
            Error::usage(format!(
                "no .specify directory in {} or above; run `specknit init` first",
                start.display()
            ))
        })
    }

    // [impl:core/fr-002#1]
    // [impl:config/fr-001#1]
    /// Like [`Project::find`], for commands that also work on a tree
    /// `specknit init` never touched. There, the nearest `specknit.toml`
    /// marks the root, and without one it is `start` itself.
    pub fn find_or_at(start: &Path) -> Self {
        Project::find(start).unwrap_or_else(|| {
            start
                .ancestors()
                .map(Project::at)
                .find(|project| project.config_file().exists())
                .unwrap_or_else(|| Project::at(start))
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    // [impl:codeowners/fr-003#1]
    /// The nearest directory with `.git` from the project upwards. A worktree
    /// and a submodule have a file of that name. Without Git, it is the root
    /// of the project.
    pub fn repository_root(&self) -> &Path {
        self.root
            .ancestors()
            .find(|dir| dir.join(".git").exists())
            .unwrap_or(&self.root)
    }

    /// `specknit.toml`: the settings, see [`crate::config`].
    pub fn config_file(&self) -> PathBuf {
        self.root.join(CONFIG_FILE)
    }

    /// `.specify/`
    pub fn specify_dir(&self) -> PathBuf {
        self.root.join(".specify")
    }

    /// `.specify/feature.json`: the active feature.
    pub fn feature_json(&self) -> PathBuf {
        self.specify_dir().join("feature.json")
    }

    /// `specs/`
    pub fn specs_dir(&self) -> PathBuf {
        self.root.join("specs")
    }

    /// The features in `specs/`, sorted by name.
    pub fn features(&self) -> Result<Vec<FeatureGroup>> {
        let specs = self.specs_dir();
        features::feature_groups(&specs).map_err(Error::io("read", &specs))
    }

    /// `path` relative to the root, with `/` separators. A path outside of
    /// the project stays as it is.
    pub fn relative(&self, path: &Path) -> String {
        let parts: Vec<_> = match path.strip_prefix(&self.root) {
            Ok(inside) => inside
                .components()
                .filter(|part| matches!(part, Component::Normal(_)))
                .map(|part| part.as_os_str().to_string_lossy())
                .collect(),
            Err(_) => return path.to_string_lossy().replace('\\', "/"),
        };
        parts.join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_project_from_a_subdirectory() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a/b");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir(dir.path().join(".specify")).unwrap();
        assert_eq!(Project::find(&nested), Some(Project::at(dir.path())));
    }
}
