//! What a review is about: the scenario, its requirement and its tests, as a
//! person saw them, and what is different now.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::table::Row;
use crate::runners::Declaration;
use crate::trace::{Requirement, same_id};

/// One review in `reviews.json`. Short values are kept as they are, so that a
/// change can be explained, and long ones as a fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// Of the scenario, if its table has IDs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub scenario: String,
    pub kind: String,
    pub applies: String,
    pub requirement: RequirementSnapshot,
    pub contract: String,
    pub projects: BTreeSet<String>,
    pub tests: Vec<TestSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequirementSnapshot {
    /// With its revision.
    pub id: String,
    /// Fingerprint of the title and the text.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestSnapshot {
    /// Without a revision.
    pub id: String,
    /// From the root of the project.
    pub file: String,
    /// Modules or suites in the file, and the name of the test.
    pub name: Vec<String>,
    /// Fingerprint of the declaration.
    pub source: String,
}

/// The present state of what a review can be about.
pub struct Subject<'a> {
    pub row: &'a Row,
    /// Where the row is.
    pub file: &'a str,
    /// Or why it is not known.
    pub requirement: Result<&'a Requirement, String>,
    /// In the order of their IDs, each once.
    pub tests: Vec<Test>,
}

pub struct Test {
    /// Without a revision.
    pub id: String,
    /// File and line of the tag, if there is one.
    pub tag: Option<(String, usize)>,
    /// Or why it is uncertain.
    pub declaration: Result<Declaration, String>,
}

/// Something that is not as it was when the review was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub input: Input,
    /// ID of the requirement or test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub message: String,
    pub file: String,
    pub line: usize,
}

impl Change {
    /// What it is, and where.
    pub(crate) fn lines(&self) -> Vec<String> {
        vec![format!("{}  {}:{}", self.message, self.file, self.line)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Input {
    Scenario,
    Kind,
    Applies,
    Requirement,
    Contract,
    Projects,
    Test,
}

// [impl:scenario-review/fr-003#1]
impl Subject<'_> {
    /// What a review of the present state would hold, or why there cannot be
    /// one.
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        let requirement = self.requirement.clone()?;
        let tests = self.tests.iter().map(|test| {
            let (id, declaration) = (&test.id, &test.declaration);
            let declaration = declaration
                .as_ref()
                .map_err(|reason| format!("{id}: {reason}"))?;
            let (file, _) = test.tag.as_ref().ok_or(format!("{id} does not exist"))?;
            Ok(TestSnapshot {
                id: id.clone(),
                file: file.clone(),
                name: declaration.path.clone(),
                source: source(declaration),
            })
        });
        Ok(Snapshot {
            id: Some(self.row.id.clone()).filter(|id| !id.is_empty()),
            scenario: self.row.name.clone(),
            kind: self.row.kind.clone(),
            applies: self.row.applies.to_ascii_lowercase(),
            requirement: RequirementSnapshot {
                id: requirement.id.clone(),
                text: text(requirement),
            },
            contract: self.row.contract.clone(),
            projects: self.projects(),
            tests: tests.collect::<Result<_, String>>()?,
        })
    }

    fn projects(&self) -> BTreeSet<String> {
        self.row.projects.iter().cloned().collect()
    }

    /// Tests whose source is uncertain, although they are there.
    pub fn uncertain(&self) -> Vec<String> {
        let tests = self.tests.iter().filter(|test| test.tag.is_some());
        let reasons = tests.filter_map(|test| {
            let reason = test.declaration.as_ref().err()?;
            Some(format!("{}: {reason}", test.id))
        });
        reasons.collect()
    }

    /// What is different from a review.
    pub fn changes(&self, review: &Snapshot) -> Vec<Change> {
        let row = self.row;
        let mut changes = Vec::new();
        let mut in_row = |input, message: String| {
            changes.push(Change {
                input,
                id: None,
                message,
                file: self.file.to_string(),
                line: row.line,
            });
        };
        if row.name != review.scenario {
            let before = &review.scenario;
            in_row(Input::Scenario, format!("the scenario was \"{before}\""));
        }
        if row.kind != review.kind {
            in_row(Input::Kind, was("the kind", &review.kind));
        }
        if !row.applies.eq_ignore_ascii_case(&review.applies) {
            in_row(Input::Applies, was("Applies", &review.applies));
        }
        if row.contract != review.contract {
            in_row(Input::Contract, was("the contract", &review.contract));
        }
        if self.projects() != review.projects {
            let before: Vec<_> = review.projects.iter().map(String::as_str).collect();
            in_row(
                Input::Projects,
                was("the list of projects", &before.join(", ")),
            );
        }
        for test in &review.tests {
            if !self.tests.iter().any(|now| now.id == test.id) {
                in_row(Input::Test, format!("{} is not named any more", test.id));
            }
        }
        changes.extend(self.requirement_change(&review.requirement));
        for test in &self.tests {
            let before = review.tests.iter().find(|before| before.id == test.id);
            changes.extend(self.test_change(test, before));
        }
        changes
    }

    fn requirement_change(&self, before: &RequirementSnapshot) -> Option<Change> {
        let change = |id: &str, message, file: &str, line| {
            Some(Change {
                input: Input::Requirement,
                id: Some(id.to_string()),
                message,
                file: file.to_string(),
                line,
            })
        };
        let now = match &self.requirement {
            Ok(now) => now,
            Err(reason) => {
                let message = format!("the requirement was {}, now {reason}", before.id);
                return change(&before.id, message, self.file, self.row.line);
            }
        };
        let message = if !same_id(&now.id, &before.id) {
            format!("the requirement was {}, now it is {}", before.id, now.id)
        } else if text(now) != before.text {
            format!("the text of {} changed at the same revision", now.id)
        } else {
            return None;
        };
        change(&now.id, message, &now.file, now.line)
    }

    fn test_change(&self, test: &Test, before: Option<&TestSnapshot>) -> Option<Change> {
        let id = &test.id;
        let change = |message, file: &str, line| {
            Some(Change {
                input: Input::Test,
                id: Some(id.clone()),
                message,
                file: file.to_string(),
                line,
            })
        };
        let Some(before) = before else {
            return change(format!("{id} was not named"), self.file, self.row.line);
        };
        let Some((file, line)) = &test.tag else {
            let message = format!("{id} does not exist any more, it was in {}", before.file);
            return change(message, self.file, self.row.line);
        };
        // Uncertain is not changed, see `uncertain`.
        let Ok(declaration) = &test.declaration else {
            let moved = *file != before.file;
            let message = format!("{id} was in {}", before.file);
            return moved.then(|| change(message, file, *line)).flatten();
        };
        let line = declaration.first_line;
        if *file != before.file || declaration.path != before.name {
            let name = before.name.join(" > ");
            return change(format!("{id} was {} {name}", before.file), file, line);
        }
        if source(declaration) != before.source {
            return change(format!("the source of {id} changed"), file, line);
        }
        None
    }
}

fn was(name: &str, before: &str) -> String {
    if before.is_empty() {
        format!("{name} was empty")
    } else {
        format!("{name} was {before}")
    }
}

/// Fingerprint of a requirement. White space does not count, like in `review`.
fn text(requirement: &Requirement) -> String {
    let title = requirement.title.as_deref().unwrap_or_default();
    let words = title
        .split_whitespace()
        .chain(["\n"])
        .chain(requirement.statement.split_whitespace());
    fingerprint(words)
}

/// Fingerprint of a test. Its name and place are kept beside it.
fn source(declaration: &Declaration) -> String {
    fingerprint(declaration.tokens.iter().map(String::as_str))
}

/// No part contains the character that separates them.
fn fingerprint<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    let hash = hasher.finalize();
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hash}")
}
