//! Which sources of tests can know a file, without asking each of them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::runners::TestSources;

// [impl:scale/fr-006#1]
/// Sources by the directory that all their files are in. They are named by
/// their place in a list.
#[derive(Default)]
pub struct Workspaces {
    by_directory: HashMap<PathBuf, Vec<usize>>,
    /// Those that can know any file.
    others: Vec<usize>,
}

impl Workspaces {
    pub fn of<'a>(sources: impl Iterator<Item = &'a dyn TestSources>) -> Self {
        let mut found = Self::default();
        for (index, source) in sources.enumerate() {
            let places = match source.workspace() {
                Some(root) => found.by_directory.entry(root.to_path_buf()).or_default(),
                None => &mut found.others,
            };
            places.push(index);
        }
        found
    }

    /// The sources that can know `file`, a path from [`crate::runners::real`],
    /// in the order of the list.
    pub fn around(&self, file: &Path) -> Vec<usize> {
        let directories = file.ancestors();
        let known = directories.filter_map(|dir| self.by_directory.get(dir));
        let mut found: Vec<usize> = known.flatten().chain(&self.others).copied().collect();
        found.sort_unstable();
        found
    }
}
