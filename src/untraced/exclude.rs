//! `.specknitignore`: files that this report leaves out. Nothing else reads it.

use std::path::{Component, Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

pub const IGNORE_FILE: &str = ".specknitignore";

#[derive(Debug)]
pub struct Exclusions {
    rules: Gitignore,
}

impl Exclusions {
    // [impl:untraced/fr-002#1]
    /// Read the file in the root of the project, if there is one.
    pub fn load(project: &Project) -> Result<Self> {
        let path = project.root().join(IGNORE_FILE);
        let text = files::read_text_optional(&path)?.unwrap_or_default();
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        // An empty root: the paths to match are relative to it.
        let mut builder = GitignoreBuilder::new("");
        for (index, line) in text.lines().enumerate() {
            builder.add_line(None, line).map_err(|error| {
                let line = index + 1;
                Error::usage(format!("{}:{line}: {error}", path.display()))
            })?;
        }
        let rules = builder
            .build()
            .map_err(|error| Error::usage(format!("{}: {error}", path.display())))?;
        Ok(Self { rules })
    }

    /// The pattern that excludes `path`, a path from the root of the project.
    /// As in Git, nothing below an excluded directory can be restored.
    pub fn pattern(&self, path: &str, is_dir: bool) -> Option<&str> {
        let parts = Path::new(path).components();
        let mut parts = parts
            .filter(|part| matches!(part, Component::Normal(_)))
            .peekable();
        let mut path = PathBuf::new();
        while let Some(part) = parts.next() {
            path.push(part);
            let found = self.rules.matched(&path, is_dir || parts.peek().is_some());
            if let ignore::Match::Ignore(rule) = found {
                return Some(rule.original());
            }
        }
        None
    }
}
