//! `specknit untraced`: source and test files that lead to no requirement.
//!
//! The trace starts at the requirements, so it is clean although nobody asked
//! for a file. Such a file can be fine. The report is advice, unless the
//! project wants to fail on it.

mod exclude;
mod report;
mod walk;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::artifacts::is_html_report;
use crate::error::{Error, Result};
use crate::files::normalize;
use crate::git::{Change, Comparison};
use crate::impact::has_form_of_document;
use crate::project::{CONFIG_FILE, Project};
use crate::snapshot::Snapshot;
use crate::trace::{Link, Requirements, can_be_traced};

use exclude::Exclusions;
pub use exclude::IGNORE_FILE;
pub use report::{Cause, Gap, Kind, LeftOut, Tag, UntracedReport};
use walk::Tree;

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Files and directories to look at. Without any, the whole project.
    pub paths: Vec<PathBuf>,
    /// Report only what the working tree adds to the merge base with this
    /// revision.
    pub base: Option<String>,
    pub strict: bool,
    pub include_unsupported: bool,
    pub show_ignored: bool,
}

pub fn untraced(snapshot: &Snapshot, cwd: &Path, options: &Options) -> Result<UntracedReport> {
    let project = &snapshot.project;
    let exclusions = Exclusions::load(project)?;
    let scope = Scope::new(project, cwd, &options.paths)?;
    let tree = Tree::walk(project)?;
    let requirements = snapshot.requirements()?;
    let is_generated = |file: &str| is_html_report(&project.root().join(file));

    let files = requirements.files.iter().map(String::as_str);
    let files = files.filter(|file| scope.has(file) && !has_form_of_document(file));
    let files = files.filter(|file| *file != CONFIG_FILE);
    let files = files.filter(|file| exclusions.pattern(file, false).is_none());
    let files: BTreeSet<&str> = files.filter(|file| !is_generated(file)).collect();
    let mut gaps = gaps(requirements, &files);
    let linked = files.len() - gaps.len();

    let mut comparison = None;
    let mut already_untraced = None;
    if let Some(base) = &options.base {
        let compared = Comparison::new(project, base)?;
        let all = gaps.len();
        keep_added(snapshot, &compared, &mut gaps)?;
        already_untraced = Some(all - gaps.len());
        comparison = Some(compared);
    }

    let in_scope =
        |left_out: &LeftOut| scope.has(&left_out.path) && !has_form_of_document(&left_out.path);
    let pattern = |path: &str| exclusions.pattern(path.trim_end_matches('/'), path.ends_with('/'));
    let unsupported = options.include_unsupported.then(|| {
        let files = tree.unsupported().filter(in_scope);
        files.filter(|file| pattern(&file.path).is_none()).collect()
    });
    let ignored = if options.show_ignored {
        let mut ignored = tree.hidden(project)?;
        for file in &tree.files {
            let reason = if let Some(pattern) = pattern(file) {
                format!("{IGNORE_FILE} has {pattern}")
            } else if is_generated(file) {
                "a report of specknit".to_string()
            } else {
                continue;
            };
            let path = file.clone();
            ignored.push(LeftOut { path, reason });
        }
        ignored.retain(in_scope);
        ignored.sort();
        Some(ignored)
    } else {
        None
    };
    Ok(UntracedReport {
        ok: !options.strict || gaps.is_empty(),
        strict: options.strict,
        comparison,
        paths: scope.paths,
        inspected: files.len(),
        linked,
        gaps,
        already_untraced,
        unsupported,
        ignored,
    })
}

// [impl:untraced/fr-001#2]
/// Those of the `files` that no requirement leads to.
fn gaps(requirements: &Requirements, files: &BTreeSet<&str>) -> Vec<Gap> {
    let linked = requirements.linked_tags();
    let mut tags: BTreeMap<&str, Vec<&Link>> = BTreeMap::new();
    for tag in &requirements.tags {
        tags.entry(&tag.file).or_default().push(tag);
    }
    let mut gaps = Vec::new();
    for &file in files {
        let tags = tags.get(file).map_or(&[][..], Vec::as_slice);
        if tags.iter().any(|tag| linked.contains(&tag.place())) {
            continue;
        }
        let tags = tags.iter().map(|tag| Tag {
            id: tag.id.clone(),
            line: tag.line,
        });
        let tags: Vec<Tag> = tags.collect();
        gaps.push(Gap {
            file: file.to_string(),
            kind: if tags.is_empty() {
                Kind::Untagged
            } else {
                Kind::Unlinked
            },
            cause: None,
            tags,
        });
    }
    gaps
}

// [impl:untraced/fr-004#1]
/// Drop the gaps that the merge base has as well, and say how the others came
/// to be.
fn keep_added(snapshot: &Snapshot, comparison: &Comparison, gaps: &mut Vec<Gap>) -> Result<()> {
    let tree = comparison.base_tree(&snapshot.project, can_be_traced)?;
    let before = snapshot.beside(&Rc::new(tree));
    let before = before.requirements()?;
    let linked = before.linked_tags();
    let linked: BTreeSet<&str> = linked.into_iter().map(|(_, file, _)| file).collect();
    gaps.retain_mut(|gap| {
        gap.cause = if linked.contains(gap.file.as_str()) {
            Some(Cause::LostLink)
        } else if comparison.changed_files.get(&gap.file) == Some(&Change::Added) {
            Some(Cause::New)
        } else {
            None
        };
        gap.cause.is_some()
    });
    Ok(())
}

/// The part of the project to look at, as paths from its root.
struct Scope {
    paths: Vec<String>,
}

impl Scope {
    /// Each path is looked for from `cwd`, and then from the root, like the
    /// files of `specknit query`.
    fn new(project: &Project, cwd: &Path, paths: &[PathBuf]) -> Result<Self> {
        let root = project.root();
        let mut found = BTreeSet::new();
        for path in paths {
            let mut places = [cwd, root]
                .map(|start| normalize(&start.join(path)))
                .into_iter();
            let shown = path.display();
            let place = places.find(|place| place.exists());
            let place = place.ok_or_else(|| Error::usage(format!("{shown} does not exist")))?;
            let real = |path: &Path| path.canonicalize().map_err(Error::io("resolve", path));
            // A link can lead to one of them, as with `/tmp` on macOS.
            let (root, place) = if place.starts_with(root) {
                (root.to_path_buf(), place)
            } else {
                (real(root)?, real(&place)?)
            };
            if !place.starts_with(&root) {
                return Err(Error::usage(format!("{shown} is outside of the project")));
            }
            found.insert(Project::at(root).relative(&place));
        }
        Ok(Self {
            paths: found.into_iter().collect(),
        })
    }

    fn has(&self, file: &str) -> bool {
        let is_below = |path: &String| {
            let rest = file.strip_prefix(path.as_str());
            path.is_empty() || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        self.paths.is_empty() || self.paths.iter().any(is_below)
    }
}
