//! `specknit extract`: where the requirements of an existing application come
//! from, and what was looked at.
//!
//! Reading an application takes judgement and is left to the skill. This holds
//! its two private documents against the requirements in `specs/`. It never
//! looks at the application.

mod ledger;
mod report;

use std::collections::BTreeSet;

use crate::edges::fingerprint;
use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;
use crate::scenarios::NamedRequirement;
use crate::snapshot::Snapshot;
use crate::templates::{self, Template};
use crate::trace::{Requirement, Requirements};

use ledger::{Candidate, Entry};
pub(crate) use ledger::{key, keys};
pub use report::{Coverage, ExtractReport, Extracted, InventoryEntry, SetupReport, State};

/// Holds the private documents of an analysis.
pub const DIR: &str = ".specify/extraction";
pub const EVIDENCE: &str = ".specify/extraction/evidence.md";
pub const INVENTORY: &str = ".specify/extraction/inventory.md";

/// Create both documents from their templates. Existing ones are kept.
pub fn setup(project: &Project) -> Result<SetupReport> {
    let create = |file: &str, template: Template| {
        let text = templates::resolve(project, template)?;
        files::create(project.root(), &project.root().join(file), &text)
    };
    Ok(SetupReport {
        evidence: EVIDENCE,
        evidence_created: create(EVIDENCE, templates::EVIDENCE)?,
        inventory: INVENTORY,
        inventory_created: create(INVENTORY, templates::INVENTORY)?,
    })
}

/// The requirements that features define, without design items.
pub(crate) fn of_features(requirements: &Requirements) -> impl Iterator<Item = &Requirement> {
    let items = requirements.items.iter();
    items.filter(|item| item.key.starts_with("req:") && item.file.starts_with("specs/"))
}

/// Compare the documents with the requirements. An error means that one of
/// them is missing or has no readable table.
pub fn extract(project: &Project) -> Result<ExtractReport> {
    let snapshot = Snapshot::of(project);
    let requirements = snapshot.requirements()?;
    let missing = |file: &str| {
        Error::usage(format!(
            "{file} does not exist; create it with `specknit extract setup`"
        ))
    };
    let candidates = candidates(project)?.ok_or_else(|| missing(EVIDENCE))?;
    let text = files::read_text_optional(&project.root().join(INVENTORY))?;
    let text = text.ok_or_else(|| missing(INVENTORY))?;
    let entries = ledger::entries(&text);
    let entries = entries.map_err(|reason| Error::usage(format!("{INVENTORY}: {reason}")))?;

    let (extracted, problems) = states(requirements, candidates);
    let entries = entries
        .into_iter()
        .map(|entry| covered(requirements, entry));
    Ok(ExtractReport::new(extracted, entries.collect(), problems))
}

/// The ledger, or `None` if the project has none.
pub(crate) fn candidates(project: &Project) -> Result<Option<Vec<Candidate>>> {
    let Some(text) = files::read_text_optional(&project.root().join(EVIDENCE))? else {
        return Ok(None);
    };
    let candidates = ledger::candidates(&text);
    let candidates = candidates.map_err(|reason| Error::usage(format!("{EVIDENCE}: {reason}")))?;
    Ok(Some(candidates))
}

// [impl:extract/fr-004#1]
/// Each requirement with the state of its candidate, and what is wrong with
/// lines that fit none.
fn states(
    requirements: &Requirements,
    candidates: Vec<Candidate>,
) -> (Vec<Extracted>, Vec<String>) {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    let known: BTreeSet<&str> = of_features(requirements)
        .map(|item| item.key.as_str())
        .collect();
    for candidate in &candidates {
        let (line, id) = (candidate.line, &candidate.requirement);
        if !seen.insert(id.as_str()) {
            problems.push(format!("{EVIDENCE}:{line}: {id} has a line already"));
        } else if !known.contains(id.as_str()) && candidate.decision != "rejected" {
            problems.push(format!("{EVIDENCE}:{line}: {id} does not exist in specs/"));
        }
    }
    let extracted = of_features(requirements).map(|item| {
        let candidate = candidates.iter().find(|c| c.requirement == item.key);
        extracted(item, candidate)
    });
    (extracted.collect(), problems)
}

fn extracted(item: &Requirement, candidate: Option<&Candidate>) -> Extracted {
    let now = fingerprint(item);
    let requirement = NamedRequirement::of(item);
    let Some(candidate) = candidate else {
        return Extracted {
            requirement,
            fingerprint: now,
            state: State::Unrecorded,
            basis: String::new(),
            flag: String::new(),
            evidence: String::new(),
            decided_by: String::new(),
            ledger_line: None,
            notes: vec!["the ledger has no line for it".to_string()],
        };
    };
    let mut notes = Vec::new();
    let is_known = matches!(candidate.basis.as_str(), "observed" | "documented");
    if !is_known && !matches!(candidate.basis.as_str(), "inferred" | "unknown") {
        notes.push(format!("the basis \"{}\" is unknown", candidate.basis));
    }
    let flags = ["", "conflict", "possible bug", "assumption"];
    if !flags.contains(&candidate.flag.as_str()) {
        notes.push(format!("the flag \"{}\" is unknown", candidate.flag));
    }
    if candidate.evidence.is_empty() {
        notes.push("it names no evidence".to_string());
    }
    let state = match candidate.decision.as_str() {
        "approved" => {
            if candidate.decided_by.is_empty() {
                notes.push("it does not say who approved it".to_string());
            }
            if candidate.reason.is_empty() && !is_known {
                let basis = &candidate.basis;
                notes.push(format!("it is {basis}, and was approved without a reason"));
            }
            if candidate.reason.is_empty() && !candidate.flag.is_empty() {
                let flag = &candidate.flag;
                notes.push(format!("the flag \"{flag}\" was approved without a reason"));
            }
            if !notes.is_empty() {
                State::Open
            } else if candidate.checked_against != now {
                let then = match candidate.checked_against.as_str() {
                    "" => "it does not say which text was approved".to_string(),
                    then => format!("{then} was approved, and the text has changed"),
                };
                notes.push(then);
                State::Changed
            } else {
                State::Approved
            }
        }
        "rejected" => {
            notes.push("it was rejected, but is still in the specification".to_string());
            State::Rejected
        }
        "open" | "" => State::Open,
        other => {
            notes.push(format!("the decision \"{other}\" is unknown"));
            State::Open
        }
    };
    Extracted {
        requirement,
        fingerprint: now,
        state,
        basis: candidate.basis.clone(),
        flag: candidate.flag.clone(),
        evidence: candidate.evidence.clone(),
        decided_by: candidate.decided_by.clone(),
        ledger_line: Some(candidate.line),
        notes,
    }
}

// [impl:extract/fr-005#1]
fn covered(requirements: &Requirements, entry: Entry) -> InventoryEntry {
    let mut notes = Vec::new();
    if entry.name.is_empty() {
        notes.push("it has no name".to_string());
    }
    if !matches!(entry.kind.as_str(), "route" | "flow" | "variant") {
        notes.push(format!("the kind \"{}\" is unknown", entry.kind));
    }
    for id in &entry.requirements {
        if !of_features(requirements).any(|item| item.key == *id) {
            notes.push(format!("{id} does not exist in specs/"));
        }
    }
    let state = match entry.state.as_str() {
        "covered" => {
            if entry.requirements.is_empty() {
                notes.push("it names no requirement that covers it".to_string());
            }
            Coverage::Covered
        }
        "excluded" => {
            if entry.reason.is_empty() {
                notes.push("it was excluded without a reason".to_string());
            }
            Coverage::Excluded
        }
        "unresolved" => Coverage::Unresolved,
        "unexamined" | "" => Coverage::Unexamined,
        other => {
            notes.push(format!("the state \"{other}\" is unknown"));
            Coverage::Unresolved
        }
    };
    InventoryEntry {
        // What contradicts itself is not settled, whatever it says.
        state: match state {
            Coverage::Covered | Coverage::Excluded if !notes.is_empty() => Coverage::Unresolved,
            state => state,
        },
        name: entry.name,
        kind: entry.kind,
        requirements: entry.requirements,
        reason: entry.reason,
        line: entry.line,
        notes,
    }
}
