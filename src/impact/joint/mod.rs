//! Code and its test that changed together while the requirement did not.
//!
//! Whoever breaks the code can change the test to match, and then everything
//! passes. Nobody can tell from the source whether that happened, so this names
//! each such pair of a requirement and a test and claims nothing about it.
//!
//! `sides` says what changed in the code and in a test, `scenarios` looks for
//! those that are gone, and `report` has the findings. The gate and `specknit
//! impact` show the same.

mod report;
mod scenarios;
mod sides;

use std::collections::BTreeSet;

pub use report::{Code, Finding, JointChanges, Part, What};
use sides::{Sides, Test};

use crate::error::Result;
use crate::review::{Compared, same_text};
use crate::revision;
use crate::snapshot::Snapshot;
use crate::trace::{Link, Requirement, same_id};

/// What became of a requirement that both sides have.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Meaning {
    Same,
    /// Another text at the same revision.
    Text,
    /// Another revision, and whether the text is another one as well.
    Revision(bool),
}

// [impl:joint-change/fr-001#1]
/// What changed together since the base of a comparison, which needs all files
/// that a test can rely on, see [`crate::affected::compare`].
pub fn joint(snapshot: &Snapshot, compared: &Compared) -> Result<JointChanges> {
    let (after, before) = (snapshot.requirements()?, compared.before.requirements()?);
    // Somebody who said that the text means the same was asked about nothing else.
    let revisions = revision::of(snapshot, compared);
    let confirmed: BTreeSet<String> = revisions
        .iter()
        .flat_map(|report| report.confirmed.iter().map(|change| change.id.clone()))
        .collect();
    let sides = Sides::new(snapshot, compared)?;
    let mut found = Vec::new();
    for (index, new) in after.items.iter().enumerate() {
        let Some(old) = before.find(&new.key) else {
            continue;
        };
        if after.graph.is_design(index) || after.position(&new.key) != Some(index) {
            continue;
        }
        let meaning = if !same_id(&old.id, &new.id) {
            Meaning::Revision(!same_text(old, new))
        } else if same_text(old, new) || confirmed.contains(&new.id) {
            Meaning::Same
        } else {
            Meaning::Text
        };
        pairs(&sides, old, new, meaning, &mut found);
    }
    scenarios::removed(snapshot, compared, &mut found)?;
    if let Some(error) = &compared.unknown_bindings {
        let reason = format!("the bindings of the base are unknown: {error}");
        found.push(Finding {
            needs_review: true,
            ..Finding::new(Code::Unknown, None, reason)
        });
    }
    Ok(JointChanges::new(&compared.review.comparison, found))
}

/// The findings about one requirement.
fn pairs(
    sides: &Sides,
    old: &Requirement,
    new: &Requirement,
    meaning: Meaning,
    found: &mut Vec<Finding>,
) {
    let earlier = |test: &Link| {
        let links = old.links.iter().filter(|link| link.key() == test.key());
        let same_file = links.clone().find(|link| link.file == test.file);
        same_file.or(links.clone().next())
    };
    let tests = || new.links.iter().filter(|link| link.is_test());
    let code = sides.code(old, new);
    for test in tests() {
        let Some(before) = earlier(test) else {
            continue;
        };
        if code.parts.is_empty() && code.unknown.is_empty() {
            break;
        }
        let Test {
            parts,
            unknown: reasons,
        } = sides.test(before, test, &code);
        let is_unknown = parts.is_empty() || code.parts.is_empty();
        if parts.is_empty() && reasons.is_empty() {
            continue;
        }
        let (kind, reason) = match meaning {
            _ if is_unknown => (
                Code::Unknown,
                "nobody can tell whether its code and its test changed together",
            ),
            Meaning::Same => (
                Code::Changed,
                "its code and its test changed, the requirement did not",
            ),
            Meaning::Text => (
                Code::TextChanged,
                "its code and its test changed, and so did the text at the same revision",
            ),
            Meaning::Revision(true) => (
                Code::NewRevision,
                "its code and its test changed, and the requirement has a new revision",
            ),
            Meaning::Revision(false) => (
                Code::NewRevision,
                "its code and its test changed, and the new revision has the same text",
            ),
        };
        found.push(Finding {
            test: Some(test.id.clone()),
            tags: Some([before.clone(), test.clone()]),
            needs_review: meaning != Meaning::Revision(true),
            code_changes: code.parts.clone(),
            test_changes: parts,
            notes: match is_unknown {
                true => code.unknown.iter().cloned().chain(reasons).collect(),
                false => Vec::new(),
            },
            ..Finding::new(kind, Some(new), reason)
        });
    }
    let mut known = BTreeSet::new();
    for gone in &old.links {
        let is_there = new.links.iter().any(|link| link.key() == gone.key());
        if is_there || !known.insert(gone.key()) {
            continue;
        }
        let reason = match sides.has_tag(gone.key()) {
            true => format!("{} does not belong to it any more", gone.id),
            false => format!("the tag {} was removed", gone.id),
        };
        let part = Part::new(What::RemovedTag, &gone.file, gone.line).with_id(&gone.id);
        let finding = |test: Option<&Link>| Finding {
            needs_review: true,
            test: test.map(|test| test.id.clone()),
            ..Finding::new(Code::TagRemoved, Some(new), reason.clone())
        };
        if gone.is_test() {
            found.push(Finding {
                test_changes: vec![part],
                code_changes: code.parts.clone(),
                ..finding(Some(gone))
            });
            continue;
        }
        let tests = tests().map(Some).chain([None]);
        // Without a test, the tag alone is worth a finding.
        let count = tests.clone().count();
        found.extend(tests.take((count - 1).max(1)).map(|test| Finding {
            code_changes: vec![part.clone()],
            ..finding(test)
        }));
    }
}
