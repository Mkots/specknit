//! What a review is about: the scenario, its requirement and its tests, as a
//! person saw them, and what is different now.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::documents::Row;
use crate::inputs::{Doubt, Files, Input as Dependency, Inputs, Kind, fingerprint};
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
    /// What the tests rely on, and the content of the contract. `None` in a
    /// review by a version that did not look at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<Vec<Dependency>>,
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
    /// What the tests with a certain source rely on.
    pub inputs: Inputs,
    /// The sources as they are now.
    pub sources: &'a Files,
}

pub struct Test {
    /// Without a revision.
    pub id: String,
    /// File and line of the tag, if there is one.
    pub tag: Option<(String, usize)>,
    /// Several tests have the tag, and `tag` is only the first one.
    pub is_shared: bool,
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
    /// The files from the test to a changed input, if there is one between.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub way: Vec<String>,
}

impl Change {
    /// What it is, and where.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("{}  {}:{}", self.message, self.file, self.line)];
        if !self.way.is_empty() {
            lines.push(format!("  {}", self.way.join(" → ")));
        }
        lines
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
    /// Something that a test relies on, or the content of the contract.
    Dependency,
}

// [impl:scenario-review/fr-003#2]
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
        // [impl:review-inputs/fr-006#1]
        let mut doubts = self.inputs.doubts.iter();
        if let Some(doubt) = doubts.next() {
            return Err(doubt.text());
        }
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
            inputs: Some(self.inputs.list.clone()),
        })
    }

    fn projects(&self) -> BTreeSet<String> {
        self.row.projects.iter().cloned().collect()
    }

    /// Tests whose source, or what they rely on, is uncertain, although they
    /// are there.
    pub fn uncertain(&self) -> Vec<String> {
        let tests = self.tests.iter().filter(|test| test.tag.is_some());
        let reasons = tests.filter_map(|test| {
            let reason = test.declaration.as_ref().err()?;
            Some(format!("{}: {reason}", test.id))
        });
        let doubts = self.inputs.doubts.iter().map(Doubt::text);
        reasons.chain(doubts).collect()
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
                way: Vec::new(),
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
        if let Some(before) = &review.inputs
            && self.has_tests_of(review)
        {
            self.add_input_changes(before, row.contract == review.contract, &mut changes);
        }
        changes
    }

    /// Whether the tests are those of the review, whatever their source is now.
    /// Others rely on other things, which says nothing new.
    fn has_tests_of(&self, review: &Snapshot) -> bool {
        self.tests.len() == review.tests.len()
            && self.tests.iter().zip(&review.tests).all(|(now, before)| {
                let file = now.tag.as_ref().map(|(file, _)| file);
                now.id == before.id && file == Some(&before.file) && now.declaration.is_ok()
            })
    }

    // [impl:review-inputs/fr-008#1]
    /// What the tests rely on now and did not before, or the other way round,
    /// and what has another content.
    fn add_input_changes(
        &self,
        before: &[Dependency],
        same_contract: bool,
        changes: &mut Vec<Change>,
    ) {
        let counts = |input: &&Dependency| same_contract || input.kind != Kind::Contract;
        let now: Vec<&Dependency> = self.inputs.list.iter().filter(counts).collect();
        let before: Vec<&Dependency> = before.iter().filter(counts).collect();
        let is_in = |list: &[&Dependency], input: &Dependency| {
            list.iter().any(|other| other.key() == input.key())
        };
        // The same name in another file, such as behind an alias.
        let moved = |list: &[&Dependency], others: &[&Dependency], input: &Dependency| {
            let same = |other: &&&Dependency| {
                input.kind == Kind::Declaration
                    && other.kind == input.kind
                    && other.name == input.name
                    && !is_in(others, other)
            };
            list.iter().find(same).and_then(|other| other.file.clone())
        };
        let tag = self.tests.iter().find_map(|test| test.tag.clone());
        let (file, line) = tag.unwrap_or((self.file.to_string(), self.row.line));
        let mut add = |input: &Dependency, message: String, is_there: bool| {
            let place = input.file.clone().filter(|_| is_there);
            let way = input.way();
            changes.push(Change {
                input: Input::Dependency,
                id: None,
                message,
                line: if place.is_some() {
                    input.line.max(1)
                } else {
                    line
                },
                file: place.unwrap_or_else(|| file.clone()),
                way: if way.len() > 1 { way } else { Vec::new() },
            });
        };
        // Before 0.10, other modules of Rust counted as a whole. Such a review
        // says nothing about single items, but as long as the file is the same,
        // so are they.
        let is_wide = |file: &str| {
            let is_whole = |input: &&Dependency| input.key() == (Some(file), None);
            let mut wide = before.iter().filter(|input| input.kind == Kind::File);
            file.ends_with(".rs") && wide.any(&is_whole) && !now.iter().any(is_whole)
        };
        for input in &now {
            let what = input.describe();
            if input.name.is_some() && input.file.as_deref().is_some_and(is_wide) {
                continue;
            }
            match before.iter().find(|other| other.key() == input.key()) {
                Some(other) if other.source == input.source && other.kind == input.kind => {}
                Some(_) => add(input, format!("{what} changed"), true),
                None => match moved(&before, &now, input) {
                    Some(from) => add(input, format!("{what} was in {from}"), true),
                    None => add(input, format!("{what} is new for the tests"), true),
                },
            }
        }
        for input in before.iter().filter(|input| !is_in(&now, input)) {
            let file = input.file.as_deref().unwrap_or_default();
            if is_wide(file) && self.sources.exists(file) {
                if self.sources.whole(file) != input.source {
                    add(input, format!("{file} changed"), true);
                }
                continue;
            }
            // It was there because of everything else in such a file.
            if input.via.last().is_some_and(|last| is_wide(last)) {
                continue;
            }
            if moved(&now, &before, input).is_none() {
                let message = format!("the tests do not rely on {} any more", input.describe());
                add(input, message, false);
            }
        }
    }

    fn requirement_change(&self, before: &RequirementSnapshot) -> Option<Change> {
        let change = |id: &str, message, file: &str, line| {
            Some(Change {
                input: Input::Requirement,
                id: Some(id.to_string()),
                message,
                file: file.to_string(),
                line,
                way: Vec::new(),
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
                way: Vec::new(),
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
            // Which of several tests comes first says nothing about the review.
            let moved = !test.is_shared && *file != before.file;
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
