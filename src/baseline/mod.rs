//! `specknit baseline`: freeze reviewed requirements, and tell later what
//! became of each of them.
//!
//! `snapshot` is the file with the documents, `decisions` the private table for
//! what is gone, and `report` holds the result of a comparison.

mod decisions;
mod report;
pub(crate) mod snapshot;

use std::collections::{BTreeMap, BTreeSet};

use crate::documents;
use crate::error::{Error, Result};
use crate::extract::{self, Coverage, State};
use crate::files;
use crate::git;
use crate::lifecycle::Kind;
use crate::project::Project;
use crate::review::{kind, same_text};
use crate::scenarios::{NamedRequirement, requirement};
use crate::trace::{Requirement, Requirements};

use decisions::Decision;
pub use report::{BaselineDiff, Class, Compared, Created, LostScenario};
use snapshot::Snapshot;
pub(crate) use snapshot::names;

/// The documents of a feature that belong to a snapshot, by name.
const DOCUMENTS: [&str; 3] = ["spec.md", "scenarios.md", "edges.md"];

/// Store the documents of all features under a name.
pub fn create(project: &Project, name: &str) -> Result<Created> {
    snapshot::check_name(name)?;
    let mut notes = Vec::new();
    // [impl:baseline/fr-002#1]
    if extract::candidates(project)?.is_some() {
        let report = extract::extract(project)?;
        let open = report.requirements.iter();
        let open = open.filter(|item| item.state != State::Approved);
        let mut open: Vec<String> = open
            .map(|item| format!("{} is {}", item.requirement.id, item.state.as_str()))
            .collect();
        open.extend(report.problems);
        if !open.is_empty() {
            return Err(Error::usage(format!(
                "a baseline has only approved requirements, see `specknit extract`:\n  {}",
                open.join("\n  ")
            )));
        }
        let unsettled = [Coverage::Unresolved, Coverage::Unexamined];
        let unsettled = unsettled
            .iter()
            .filter_map(|state| report.coverage.get(state));
        let unsettled: usize = unsettled.sum();
        if unsettled > 0 {
            notes.push(format!(
                "{unsettled} entries of the inventory are unresolved or unexamined, so the baseline does not have them"
            ));
        }
    } else {
        notes.push(format!(
            "there is no {}, so nothing shows that the requirements were reviewed",
            extract::EVIDENCE
        ));
    }
    let snapshot = crate::snapshot::Snapshot::of(project);
    let requirements = snapshot.requirements()?;
    let count = extract::of_features(requirements).count();
    if count == 0 {
        return Err(Error::usage("specs/ has no requirements to store"));
    }
    let documents = documents(project)?;
    let snapshot = Snapshot::new(name, git::head(project).ok(), documents)?;
    snapshot.create(project)?;
    let decisions = decisions::file(name);
    let text = decisions::TEXT.replace("[NAME]", name);
    files::create(project.root(), &project.root().join(&decisions), &text)?;
    Ok(Created {
        name: name.to_string(),
        file: snapshot::file(name),
        decisions,
        requirements: count,
        documents: snapshot.documents.into_keys().collect(),
        notes,
    })
}

/// The documents that a baseline has, by path.
pub(crate) fn documents(project: &Project) -> Result<BTreeMap<String, String>> {
    let mut documents = BTreeMap::new();
    for feature in project.features()? {
        let mut found: Vec<_> = DOCUMENTS
            .iter()
            .map(|name| feature.dir.join(name))
            .collect();
        let mut open = vec![feature.dir.join("contracts")];
        while let Some(dir) = open.pop() {
            let entries = match std::fs::read_dir(&dir) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                entries => entries.map_err(Error::io("read", &dir))?,
            };
            for entry in entries {
                let entry = entry.map_err(Error::io("read", &dir))?;
                let kind = entry.file_type().map_err(Error::io("read", &dir))?;
                if kind.is_dir() {
                    open.push(entry.path());
                } else if entry.path().extension().is_some_and(|e| e == "md") {
                    found.push(entry.path());
                }
            }
        }
        for path in found {
            if let Some(text) = files::read_text_optional(&path)? {
                documents.insert(project.relative(&path), text);
            }
        }
    }
    Ok(documents)
}

/// Compare the working tree with a baseline.
pub fn diff(project: &Project, name: &str) -> Result<BaselineDiff> {
    let snapshot = Snapshot::load(project, name)?;
    let restored = snapshot.restore()?;
    let before = crate::snapshot::Snapshot::of(&restored.project);
    let before = before.requirements()?;
    let after = crate::snapshot::Snapshot::of(project);
    let after = after.requirements()?;
    let (decisions, mut problems) = decisions::load(project, name)?;
    let mut compared = Vec::new();
    let mut reached: BTreeSet<&str> = BTreeSet::new();
    let target = |key: &str| extract::of_features(after).find(|item| item.key == key);
    let whole = |key: &str| {
        let mut decisions = decisions.iter();
        decisions.find(|d| d.requirement() == key && d.scenario.is_empty())
    };
    for old in extract::of_features(before) {
        let item = classify(old, whole(&old.key), &target, &mut problems);
        reached.extend(item.1.iter().map(|new| new.key.as_str()));
        compared.push(item.0);
    }
    for new in extract::of_features(after) {
        if !reached.contains(new.key.as_str()) {
            compared.push(Compared::added(new));
        }
    }
    for decision in &decisions {
        if !extract::of_features(before).any(|item| item.key == decision.requirement()) {
            let (file, line, id) = (decisions::file(name), decision.line, decision.requirement());
            problems.push(format!("{file}:{line}: the baseline has no {id}"));
        }
    }
    let lost = lost_scenarios(
        &restored.project,
        project,
        (before, after),
        &compared,
        &decisions,
    )?;
    let decisions = decisions::file(name);
    Ok(BaselineDiff::new(name, decisions, compared, lost, problems))
}

// [impl:baseline/fr-004#1]
/// What became of a requirement, and the ones that it became.
fn classify<'a>(
    old: &Requirement,
    decision: Option<&Decision>,
    target: &impl Fn(&str) -> Option<&'a Requirement>,
    problems: &mut Vec<String>,
) -> (Compared, Vec<&'a Requirement>) {
    let same = target(&old.key);
    let result = |class, new: Vec<&'a Requirement>| {
        let mut compared = Compared::new(class, old, &new);
        if let Some(decision) = decision {
            compared.reason.clone_from(&decision.change.reason);
            compared.decided_by.clone_from(&decision.change.decided_by);
            compared.absence.clone_from(&decision.absence);
        }
        (compared, new)
    };
    match (decision, same) {
        (None, None) => result(Class::Missing, Vec::new()),
        (Some(decision), None) if decision.change.kind == Kind::Withdrawn => {
            result(Class::Removed, Vec::new())
        }
        (Some(decision), _) if decision.change.kind != Kind::Withdrawn => {
            let found: Vec<_> = decision
                .change
                .to
                .iter()
                .filter_map(|id| target(id))
                .collect();
            if let Some(gone) = decision.change.to.iter().find(|id| target(id).is_none()) {
                let (line, old) = (decision.line, &old.key);
                problems.push(format!(
                    "line {line} of the decisions: {old} became {gone}, which does not exist"
                ));
                return result(Class::Missing, found);
            }
            let is_same = decision.change.kind == Kind::Moved && same_behavior(old, found[0]);
            let class = if is_same {
                Class::Preserved
            } else {
                Class::Modified
            };
            result(class, found)
        }
        (decision, Some(new)) => {
            if let Some(decision) = decision {
                let (line, id) = (decision.line, &old.key);
                problems.push(format!(
                    "line {line} of the decisions: {id} was removed, but is still in {}:{}",
                    new.file, new.line
                ));
            }
            use crate::review::Kind::{Edited, Revised};
            let kind = kind(old, new);
            let is_changed = matches!(kind, Some(Edited | Revised));
            let class = if is_changed {
                Class::Modified
            } else {
                Class::Preserved
            };
            let mut result = result(class, vec![new]);
            result.0.same_revision = matches!(kind, Some(Edited));
            result
        }
        // the arm above has all other decisions
        (Some(_), None) => result(Class::Missing, Vec::new()),
    }
}

// [impl:baseline/fr-006#1]
/// Scenarios of preserved requirements that nobody decided to remove.
fn lost_scenarios(
    old: &Project,
    new: &Project,
    (before, after): (&Requirements, &Requirements),
    compared: &[Compared],
    decisions: &[Decision],
) -> Result<Vec<LostScenario>> {
    let (before, after) = (scenarios(old, before)?, scenarios(new, after)?);
    let mut lost = Vec::new();
    for (key, name) in &before {
        let mut compared = compared.iter();
        let is_preserved = |c: &&Compared| {
            let old = c.before.as_ref().map(|old| old.id.as_str());
            c.class == Class::Preserved && old.is_some_and(|id| extract::key(id) == *key)
        };
        let Some(compared) = compared.find(is_preserved) else {
            continue;
        };
        let now = compared.after.iter().map(|new| extract::key(&new.id));
        let mut now = now.map(|key| (key, name.clone()));
        let decided = |d: &Decision| d.requirement() == key && same_name(&d.scenario, name);
        if !now.any(|scenario| after.contains(&scenario)) && !decisions.iter().any(decided) {
            lost.push(LostScenario {
                requirement: key.clone(),
                name: name.clone(),
            });
        }
    }
    Ok(lost)
}

/// Whether a renamed requirement says the same, whatever its number is.
fn same_behavior(old: &Requirement, new: &Requirement) -> bool {
    let unnumbered = |item: &Requirement| {
        let mut item = item.clone();
        let title = item.title.unwrap_or_default();
        let is_number = |c: char| c.is_ascii_digit() || matches!(c, '-' | ':' | ' ');
        let rest = title.strip_prefix("FR-").or(title.strip_prefix("SC-"));
        item.title = Some(
            rest.map_or(title.as_str(), |rest| rest.trim_start_matches(is_number))
                .to_string(),
        );
        item
    };
    same_text(&unnumbered(old), &unnumbered(new))
}

fn same_name(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// The scenarios that apply, with the key of their requirement.
fn scenarios(project: &Project, requirements: &Requirements) -> Result<BTreeSet<(String, String)>> {
    let mut found = BTreeSet::new();
    for feature in project.features()? {
        let (Ok(group), path) = (&feature.group, feature.dir.join("scenarios.md")) else {
            continue;
        };
        let Some(text) = files::read_text_optional(&path)? else {
            continue;
        };
        let rows = documents::scenarios(&text)
            .map_err(|reason| Error::usage(format!("{}: {reason}", project.relative(&path))))?;
        for row in rows
            .into_iter()
            .filter(|row| row.applies.eq_ignore_ascii_case("yes"))
        {
            if let Some(item) = requirement(requirements, group, &row.requirement) {
                found.insert((item.key.clone(), row.name));
            }
        }
    }
    Ok(found)
}

impl Compared {
    fn new(class: Class, old: &Requirement, new: &[&Requirement]) -> Self {
        Self {
            class,
            before: Some(NamedRequirement::of(old)),
            after: new.iter().map(|new| NamedRequirement::of(new)).collect(),
            same_revision: false,
            reason: String::new(),
            decided_by: String::new(),
            absence: String::new(),
        }
    }

    fn added(new: &Requirement) -> Self {
        Self {
            class: Class::Added,
            before: None,
            after: vec![NamedRequirement::of(new)],
            same_revision: false,
            reason: String::new(),
            decided_by: String::new(),
            absence: String::new(),
        }
    }
}
