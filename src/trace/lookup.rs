//! From what a user types to items and files. A name that fits nothing, or
//! several things, is an error with suggestions: nothing is chosen silently.

use std::path::Path;

use flashtrace::ids::{REF_RE, id_matches};

use super::requirements::Requirements;
use super::scope::{group_named, in_group};
use crate::error::{Error, Result};
use crate::files::normalize;
use crate::project::Project;

const SUGGESTIONS: usize = 3;
/// How similar a name has to be, from 0 to 1.
const SIMILAR: f64 = 0.7;

/// The kind of an ID, its path and its revision.
fn parts(text: &str) -> (Option<&str>, &str, Option<&str>) {
    let (kind, rest) = match text.split_once(':') {
        Some((kind, rest)) => (Some(kind), rest),
        None => (None, text),
    };
    match rest.split_once('#') {
        Some((path, revision)) => (kind, path, Some(revision)),
        None => (kind, rest, None),
    }
}

impl Requirements {
    /// The kind and the path of an item.
    fn split(&self, index: usize) -> (&str, &str) {
        let key = self.items[index].key.as_str();
        key.split_once(':').unwrap_or(("", key))
    }

    // [impl:query/fr-001#1]
    /// The definitions with this ID, as indexes of `items`. The kind and the
    /// revision can be left out. Without a kind, a requirement comes before a
    /// design item of the same name.
    pub fn named(&self, text: &str) -> Result<Vec<usize>> {
        let (kind, path, revision) = parts(text);
        let all = 0..self.items.len();
        let mut found: Vec<usize> = all
            .filter(|&index| self.split(index).1 == path)
            .filter(|&index| kind.is_none_or(|kind| self.split(index).0 == kind))
            .collect();
        if kind.is_none() && found.iter().any(|&index| self.split(index).0 == "req") {
            found.retain(|&index| self.split(index).0 == "req");
        }
        let Some(&first) = found.first() else {
            return Err(self.unknown(text));
        };
        let ids = found.iter().map(|&index| self.items[index].id.as_str());
        let ids = ids.collect::<Vec<_>>().join(", ");
        let kind = self.split(first).0;
        if found.iter().any(|&index| self.split(index).0 != kind) {
            return Err(Error::usage(format!(
                "\"{text}\" is ambiguous; name one of {ids}"
            )));
        }
        if let Some(revision) = revision {
            let reference = format!("{}#{revision}", self.items[first].key);
            let is_valid = REF_RE.is_match(&reference);
            found.retain(|&index| is_valid && id_matches(&reference, &self.items[index].id));
            if found.is_empty() {
                return Err(Error::usage(format!(
                    "\"{text}\" is not defined; the project has {ids}"
                )));
            }
        }
        Ok(found)
    }

    fn unknown(&self, text: &str) -> Error {
        let (kind, path, _) = parts(text);
        let names = self.items.iter().enumerate().map(|(index, item)| {
            let name = match kind {
                Some(_) => item.key.as_str(),
                None => self.split(index).1,
            };
            (name, item.id.as_str())
        });
        let wanted = kind.map_or(path.to_string(), |kind| format!("{kind}:{path}"));
        let hint = suggest(&wanted, names);
        Error::usage(format!("nothing is defined as \"{text}\"{hint}"))
    }

    /// The group and the items of a feature, which is named as for
    /// `specknit trace --feature`.
    pub fn of_feature(&self, project: &Project, feature: &str) -> Result<(String, Vec<usize>)> {
        let ids = self.items.iter().map(|item| item.id.as_str());
        let (group, _) = group_named(project, feature, ids)?;
        let is_own = |index: &usize| in_group(&self.items[*index].id, &group);
        let found = (0..self.items.len()).filter(is_own).collect();
        Ok((group, found))
    }

    /// The path of an existing file from the root of the project. It is looked
    /// for from `cwd`, and then from the root, where the paths in the output
    /// start.
    pub fn file(&self, project: &Project, cwd: &Path, file: &Path) -> Result<String> {
        let root = project.root();
        for start in [cwd, root] {
            let path = normalize(&start.join(file));
            if !path.is_file() {
                continue;
            }
            if path.starts_with(root) {
                return Ok(project.relative(&path));
            }
            return inside(root, &path).ok_or_else(|| {
                Error::usage(format!("{} is outside of the project", file.display()))
            });
        }
        let names = self.files.iter().map(|file| (file.as_str(), file.as_str()));
        let hint = suggest(&file.to_string_lossy(), names);
        Err(Error::usage(format!("no file {}{hint}", file.display())))
    }
}

/// `path` from `root` if a link leads to one of them, as with `/tmp` on macOS.
fn inside(root: &Path, path: &Path) -> Option<String> {
    let (root, path) = (root.canonicalize().ok()?, path.canonicalize().ok()?);
    let project = Project::at(root);
    path.starts_with(project.root())
        .then(|| project.relative(&path))
}

/// Names like `text`, as the end of a message. Each name comes with what to
/// show for it.
fn suggest<'a>(text: &str, names: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let text = text.to_lowercase();
    let close = names.map(|(name, shown)| {
        let similarity = strsim::normalized_damerau_levenshtein(&text, &name.to_lowercase());
        (similarity, shown)
    });
    let mut close: Vec<_> = close
        .filter(|(similarity, _)| *similarity >= SIMILAR)
        .collect();
    close.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
    close.dedup_by(|b, a| a.1 == b.1);
    let close = close.into_iter().take(SUGGESTIONS);
    let close: Vec<_> = close.map(|(_, shown)| shown).collect();
    if close.is_empty() {
        String::new()
    } else {
        format!("; did you mean {}?", close.join(", "))
    }
}
