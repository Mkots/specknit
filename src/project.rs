//! Locating the project and its fixed paths, which are Spec Kit's.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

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
        self.root.join("specknit.toml")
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

    /// Feature directories (`specs/<dir>/`) sorted by name; empty when there
    /// is no `specs/`.
    pub fn feature_dirs(&self) -> Result<Vec<PathBuf>> {
        let specs = self.specs_dir();
        if !specs.is_dir() {
            return Ok(Vec::new());
        }
        let mut dirs = Vec::new();
        for entry in std::fs::read_dir(&specs).map_err(Error::io("read", &specs))? {
            let path = entry.map_err(Error::io("read", &specs))?.path();
            if path.is_dir() {
                dirs.push(path);
            }
        }
        dirs.sort();
        Ok(dirs)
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

    #[test]
    fn lists_feature_directories_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::at(dir.path());
        assert!(project.feature_dirs().unwrap().is_empty());
        for name in ["002-b", "001-a"] {
            std::fs::create_dir_all(project.specs_dir().join(name)).unwrap();
        }
        std::fs::write(project.specs_dir().join("notes.md"), "").unwrap();
        let specs = project.specs_dir();
        assert_eq!(
            project.feature_dirs().unwrap(),
            [specs.join("001-a"), specs.join("002-b")]
        );
    }
}
