//! What the trace does not see: files that flashtrace cannot read, and those
//! that ignore rules hide from it.

use std::collections::BTreeSet;
use std::path::Path;

use ignore::WalkBuilder;

use super::report::LeftOut;
use crate::error::{Error, Result};
use crate::project::Project;
use crate::trace::can_be_traced;

/// flashtrace never enters these.
const SKIPPED: [&str; 2] = [".git", "node_modules"];

/// The tree of a project after the rules of flashtrace. Paths start at the
/// root.
#[derive(Debug, Default)]
pub struct Tree {
    pub files: BTreeSet<String>,
    dirs: BTreeSet<String>,
}

impl Tree {
    /// Walk like `collect_files` of flashtrace, which does not say what it left
    /// out or could not read.
    pub fn walk(project: &Project) -> Result<Self> {
        let root = project.root();
        let walker = WalkBuilder::new(root)
            .hidden(false)
            .require_git(false)
            .follow_links(false)
            .filter_entry(|entry| !SKIPPED.iter().any(|name| entry.file_name() == *name))
            .build();
        let mut tree = Self::default();
        for entry in walker {
            let entry = entry.map_err(|error| Error::usage(format!("cannot scan: {error}")))?;
            let path = project.relative(entry.path());
            match entry.file_type() {
                Some(kind) if kind.is_file() => tree.files.insert(path),
                Some(kind) if kind.is_dir() => tree.dirs.insert(path),
                _ => false,
            };
        }
        Ok(tree)
    }

    // [impl:untraced/fr-003#1]
    /// Files that are not hidden, but that flashtrace cannot read.
    pub fn unsupported(&self) -> impl Iterator<Item = LeftOut> {
        let files = self.files.iter().map(|file| (file, Path::new(file)));
        let files = files.filter(|(_, path)| !can_be_traced(path));
        files.map(|(file, path)| LeftOut {
            path: file.clone(),
            reason: match path.extension() {
                Some(extension) => format!("flashtrace reads no .{} files", extension.display()),
                None => "flashtrace reads no files without an extension".to_string(),
            },
        })
    }

    /// Paths that are hidden from flashtrace. Of a hidden directory only the
    /// directory itself, with a `/` at the end.
    pub fn hidden(&self, project: &Project) -> Result<Vec<LeftOut>> {
        let mut hidden = Vec::new();
        for dir in &self.dirs {
            let dir = project.root().join(dir);
            for entry in std::fs::read_dir(&dir).map_err(Error::io("read", &dir))? {
                let entry = entry.map_err(Error::io("read", &dir))?;
                let kind = entry.file_type().map_err(Error::io("read", &dir))?;
                let path = project.relative(&entry.path());
                let name = entry.file_name();
                if name == ".git" || self.files.contains(&path) || self.dirs.contains(&path) {
                    continue;
                }
                let reason = if kind.is_symlink() {
                    "flashtrace does not follow links"
                } else if name == "node_modules" {
                    "flashtrace never reads node_modules"
                } else {
                    "hidden by .gitignore, .ignore or an exclude file of Git"
                };
                hidden.push(LeftOut {
                    path: if kind.is_dir() { path + "/" } else { path },
                    reason: reason.to_string(),
                });
            }
        }
        Ok(hidden)
    }
}
