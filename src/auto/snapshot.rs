//! The state of the working tree, and what is different from an earlier one.
//! The repository and its index stay as they are.

use std::collections::BTreeSet;

use serde::Serialize;
use similar::TextDiff;

use super::record::{Files, Store, Tree};
use crate::error::{Error, Result};
use crate::git::{self, Change};
use crate::project::Project;
use crate::scaffold::init::hash;

/// A file whose content differs from an earlier state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub path: String,
    pub change: Change,
    /// Of the content now.
    #[serde(skip)]
    pub hash: Option<String>,
}

// [impl:auto/fr-004#1]
/// Record the working tree, with a copy of each file that is not committed.
pub fn capture(project: &Project, store: &Store) -> Result<Tree> {
    let tree = read(project)?;
    for path in tree.files.keys() {
        keep(project, store, path)?;
    }
    Ok(tree)
}

/// The working tree without copies.
pub fn read(project: &Project) -> Result<Tree> {
    let commit = git::head(project)?;
    let mut files = Files::new();
    for path in git::changed_since(project, &commit)?.into_keys() {
        let hash = hash_of(project, &path)?;
        files.insert(path, hash);
    }
    Ok(Tree { commit, files })
}

/// The hash of a file, or `None` if there is no such file.
pub fn hash_of(project: &Project, path: &str) -> Result<Option<String>> {
    Ok(content(project, path)?.as_deref().map(hash))
}

/// Links count as what they say, and are not followed.
fn content(project: &Project, path: &str) -> Result<Option<Vec<u8>>> {
    let file = project.root().join(path);
    let Ok(found) = file.symlink_metadata() else {
        return Ok(None);
    };
    if found.is_symlink() {
        let target = std::fs::read_link(&file).map_err(Error::io("read", &file))?;
        return Ok(Some(target.to_string_lossy().into_owned().into_bytes()));
    }
    // a repository inside of this one
    if found.is_dir() {
        return Ok(Some(b"a directory".to_vec()));
    }
    std::fs::read(&file)
        .map(Some)
        .map_err(Error::io("read", &file))
}

fn content_then(
    project: &Project,
    store: &Store,
    tree: &Tree,
    path: &str,
) -> Result<Option<Vec<u8>>> {
    match tree.files.get(path) {
        Some(Some(hash)) => store.content(hash).map(Some),
        Some(None) => Ok(None),
        None => git::content_in(project, &tree.commit, path),
    }
}

/// The files that differ from the recorded state, whatever was committed since.
pub fn changes(project: &Project, tree: &Tree) -> Result<Vec<Changed>> {
    let mut paths: BTreeSet<String> = tree.files.keys().cloned().collect();
    paths.extend(git::changed_since(project, &tree.commit)?.into_keys());
    let mut changes = Vec::new();
    for path in paths {
        let then = match tree.files.get(&path) {
            Some(then) => then.clone(),
            None => git::content_in(project, &tree.commit, &path)?
                .as_deref()
                .map(hash),
        };
        let now = hash_of(project, &path)?;
        let change = match (&then, &now) {
            (then, now) if then == now => continue,
            (None, _) => Change::Added,
            (_, None) => Change::Deleted,
            _ => Change::Modified,
        };
        changes.push(Changed {
            path,
            change,
            hash: now,
        });
    }
    Ok(changes)
}

/// The difference of a file to the recorded state, in the unified format.
pub fn diff(project: &Project, store: &Store, tree: &Tree, path: &str) -> Result<String> {
    let then = content_then(project, store, tree, path)?.unwrap_or_default();
    let now = content(project, path)?.unwrap_or_default();
    let (Ok(then), Ok(now)) = (String::from_utf8(then), String::from_utf8(now)) else {
        return Ok(format!("{path} is not text"));
    };
    let diff = TextDiff::from_lines(then, now)
        .unified_diff()
        .header(&format!("before/{path}"), &format!("now/{path}"))
        .to_string();
    Ok(diff.trim_end().to_string())
}

/// Copy the current content of one file, and return its hash.
pub fn keep(project: &Project, store: &Store, path: &str) -> Result<Option<String>> {
    let Some(content) = content(project, path)? else {
        return Ok(None);
    };
    let hash = hash(&content);
    store.keep(&hash, &content)?;
    Ok(Some(hash))
}
