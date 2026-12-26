//! `specknit query`: requirements by ID, feature or file, and what they are
//! linked to. It only reads, and it gives no verdict.

mod mermaid;
mod report;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::lifecycle::{Records, key};
use crate::memory::{self, Decision, Register};
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::trace::{Direction, Requirements, can_be_traced, in_group};

pub use mermaid::diagram;
pub(crate) use mermaid::escape;
pub use report::{FileReport, QueryReport, Subject};

/// What to look up.
#[derive(Debug, Clone)]
pub enum Target {
    /// An ID or the name of a feature.
    Name(String),
    Feature(String),
    File(PathBuf),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub upstream: bool,
    pub downstream: bool,
    /// How many dependencies to follow. Without it, all of them.
    pub depth: Option<usize>,
}

pub fn query(
    snapshot: &Snapshot,
    cwd: &Path,
    target: &Target,
    options: Options,
) -> Result<QueryReport> {
    let (project, requirements) = (&snapshot.project, snapshot.requirements()?);
    let records = Records::load(project)?;
    let mut file = None;
    let mut decisions = Vec::new();
    let (subject, found) = match target {
        // [impl:project-memory/fr-012#1]
        Target::Name(name) if memory::is_number(name) => {
            let register = Register::load(project)?;
            let at = register.named(name)?;
            by_decision(requirements, &register, at, &mut decisions)
        }
        Target::Name(name) => match by_name(project, requirements, name) {
            Ok(found) => found,
            Err(error) => match gone(requirements, &records, name) {
                Some(key) => (Subject::Item(key), Vec::new()),
                None => return Err(error),
            },
        },
        Target::Feature(feature) => {
            let (group, found) = requirements.of_feature(project, feature)?;
            (Subject::Feature(group), found)
        }
        Target::File(path) => {
            let path = requirements.file(project, cwd, path)?;
            let register = Register::load(project)?;
            if let Some(at) = register.with_file(&path) {
                by_decision(requirements, &register, at, &mut decisions)
            } else {
                let found = served_by(requirements, &path);
                file = Some(file_report(requirements, &path));
                (Subject::File(path), found)
            }
        }
    };
    let walk = |wanted: bool, direction| {
        let graph = &requirements.graph;
        wanted.then(|| graph.traverse(&found, direction, options.depth))
    };
    if decisions.is_empty() {
        decisions = decisions_about(project, requirements, &found, &subject)?;
    }
    let mut keys: BTreeSet<String> = found
        .iter()
        .map(|&index| requirements.items[index].key.clone())
        .collect();
    match &subject {
        Subject::Item(key) => keys.extend([key.clone()]),
        // Also what it does not have any more.
        Subject::Feature(group) => {
            let own = records
                .keys()
                .into_iter()
                .filter(|key| in_group(key, group));
            keys.extend(own.map(str::to_string));
        }
        Subject::File(_) | Subject::Decision(_) => {}
    }
    Ok(QueryReport {
        history: records.history(&keys),
        subject,
        file,
        upstream: walk(options.upstream, Direction::Upstream),
        downstream: walk(options.downstream, Direction::Downstream),
        decisions,
        requirements: found
            .iter()
            .map(|&index| requirements.items[index].clone())
            .collect(),
    })
}

/// A requirement that only records know, as a user names it.
fn gone(requirements: &Requirements, records: &Records, name: &str) -> Option<String> {
    let name = key(name);
    let full = match name.contains(':') {
        true => name.to_string(),
        false => format!("req:{name}"),
    };
    let is_defined = requirements.find(&full).is_some();
    (!is_defined && records.keys().contains(full.as_str())).then_some(full)
}

/// The requirements that a decision names.
fn by_decision(
    requirements: &Requirements,
    register: &Register,
    at: usize,
    decisions: &mut Vec<Decision>,
) -> (Subject, Vec<usize>) {
    let record = &register.records[at];
    decisions.push(Decision::new(register, at, Vec::new(), false));
    let items = requirements.items.iter().enumerate();
    let found = items.filter(|(_, item)| record.requirements.contains(&item.key));
    let found = found.map(|(index, _)| index).collect();
    (Subject::Decision(record.id.clone()), found)
}

/// The decisions that name one of the items, and those that a feature links to.
fn decisions_about(
    project: &Project,
    requirements: &Requirements,
    found: &[usize],
    subject: &Subject,
) -> Result<Vec<Decision>> {
    let mut work = memory::Subject::default();
    for item in found.iter().map(|&index| &requirements.items[index]) {
        work.keys.insert(item.key.clone());
        if matches!(subject, Subject::Feature(_)) {
            work.add_feature_of(&item.file);
        }
    }
    Ok(memory::relevant(project, &work, false)?.decisions)
}

/// An ID, or else a feature. A name that is both is an error.
fn by_name(
    project: &Project,
    requirements: &Requirements,
    name: &str,
) -> Result<(Subject, Vec<usize>)> {
    let named = requirements.named(name);
    // The last part of a path would do for a feature, but `billing/auth` is a
    // misspelled ID and not the feature `auth`.
    let may_be_feature = !name.contains(['/', ':', '#']) || project.root().join(name).is_dir();
    let feature = may_be_feature.then(|| requirements.of_feature(project, name));
    match (named, feature) {
        (Ok(_), Some(Ok(_))) => Err(Error::usage(format!(
            "\"{name}\" is an ID and a feature; name the ID with its kind, or use --feature"
        ))),
        (Err(_), Some(Ok((group, found)))) => Ok((Subject::Feature(group), found)),
        (Ok(found), _) => {
            let id = requirements.items[found[0]].key.clone();
            Ok((Subject::Item(id), found))
        }
        (Err(error), _) => Err(error),
    }
}

// [impl:query/fr-003#1]
/// The items that a file defines or has a tag for, as indexes. A design item
/// is left out: the requirement that it belongs to has the same tags.
pub fn served_by(requirements: &Requirements, file: &str) -> Vec<usize> {
    let items = requirements.items.iter().enumerate();
    let items = items.filter(|(index, item)| {
        item.file == file
            || (!requirements.graph.is_design(*index)
                && item.links.iter().any(|link| link.file == file))
    });
    items.map(|(index, _)| index).collect()
}

fn file_report(requirements: &Requirements, file: &str) -> FileReport {
    let tags = requirements.tags.iter().filter(|tag| tag.file == file);
    let links = requirements.linked_tags();
    let (linked, unlinked): (Vec<_>, Vec<_>) = tags.partition(|tag| links.contains(&tag.place()));
    FileReport {
        file: file.to_string(),
        traced: requirements.files.contains(file),
        supported: can_be_traced(Path::new(file)),
        tags: linked.len() + unlinked.len(),
        unlinked_tags: unlinked.into_iter().cloned().collect(),
    }
}
