//! Whether the review of a scenario is about its present state.

use serde::Serialize;

use super::snapshot::{Change, Snapshot, Subject, Test};
use super::{Context, requirement};
use crate::documents::Row;
use crate::inputs::{Input as Dependency, Inputs};

#[derive(Debug, Clone, Serialize)]
pub struct Review {
    pub state: ReviewState,
    /// What is different from what was reviewed.
    pub changes: Vec<Change>,
    /// What cannot be compared, and why.
    pub reasons: Vec<String>,
    /// Whether somebody recorded one.
    #[serde(skip)]
    pub recorded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewState {
    /// Nothing changed since the review.
    Current,
    Stale,
    /// Nobody recorded a review.
    Missing,
    /// It is not known whether something changed, or who made the record.
    Unverifiable,
}

impl ReviewState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Stale => "stale",
            Self::Missing => "missing",
            Self::Unverifiable => "unverifiable",
        }
    }
}

impl Review {
    pub fn is_current(&self) -> bool {
        self.state == ReviewState::Current
    }

    /// What is wrong, each with its place.
    pub(super) fn lines(&self) -> Vec<String> {
        let changes = self.changes.iter().flat_map(Change::lines);
        changes.chain(self.reasons.iter().cloned()).collect()
    }
}

impl Context<'_> {
    /// Whether the project uses records of reviews at all.
    pub(super) fn compares_reviews(&self) -> bool {
        self.require_current_review || self.records.is_some()
    }

    fn record(&self, row: &Row) -> Option<&Snapshot> {
        self.records.as_ref()?.of(row)
    }

    /// Reviews that fit no scenario.
    pub(super) fn obsolete(&self) -> impl Iterator<Item = &Snapshot> {
        let reviews = self.records.iter().flat_map(|records| &records.reviews);
        reviews.filter(|review| !self.rows.iter().any(|row| self.record(row) == Some(review)))
    }

    // [impl:scenario-review/fr-005#1]
    /// `None` if there is nothing to say: the project has no reviews, or the
    /// scenario does not apply and never did.
    pub(super) fn review(&self, row: &Row) -> Option<Review> {
        let record = self.record(row);
        let applies = row.applies.eq_ignore_ascii_case("yes");
        if !self.compares_reviews() || (record.is_none() && !applies) {
            return None;
        }
        let subject = self.subject(row);
        let mut reasons = subject.uncertain();
        let Some(record) = record else {
            return Some(Review {
                state: if reasons.is_empty() {
                    ReviewState::Missing
                } else {
                    ReviewState::Unverifiable
                },
                changes: Vec::new(),
                reasons,
                recorded: false,
            });
        };
        let others = self.rows.iter().filter(|other| other.line != row.line);
        for other in others.filter(|other| self.record(other) == Some(record)) {
            let line = other.line;
            reasons.push(format!(
                "the review also fits line {line}; give each scenario an ID of its own"
            ));
        }
        reasons.extend(self.not_approved.clone());
        if record.inputs.is_none() {
            reasons.push(
                "the review does not say what the tests rely on, because an older specknit recorded it; look at the tests and what they use, and renew it".to_string(),
            );
        }
        let changes = subject.changes(record);
        Some(Review {
            state: if !changes.is_empty() {
                ReviewState::Stale
            } else if !reasons.is_empty() {
                ReviewState::Unverifiable
            } else {
                ReviewState::Current
            },
            changes,
            reasons,
            recorded: true,
        })
    }

    /// What a review of the row is about.
    pub(super) fn subject<'a>(&'a self, row: &'a Row) -> Subject<'a> {
        let requirement = match requirement(self.requirements, &self.status.group, &row.requirement)
        {
            Some(item) => Ok(item),
            None if row.requirement.is_empty() => Err("no requirement is named".to_string()),
            None => Err(format!("{} does not exist", row.requirement)),
        };
        let mut ids: Vec<&str> = row
            .tests
            .iter()
            .map(|id| id.split_once('#').map_or(id.as_str(), |(key, _)| key))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let tests: Vec<Test> = ids.into_iter().map(|id| self.subject_test(id)).collect();
        Subject {
            row,
            file: &self.file,
            requirement,
            inputs: self.inputs(row, &tests),
            tests,
            sources: self.sources,
        }
    }

    /// The content of the contract, and what the tests rely on.
    fn inputs(&self, row: &Row, tests: &[Test]) -> Inputs {
        let path = row.contract.split('#').next().unwrap_or_default();
        let contract = Some(path).filter(|path| !path.is_empty());
        let contract = contract
            .and_then(|path| self.sources.join(&self.status.feature_directory, path))
            .and_then(|path| Dependency::contract(self.sources, &path));
        let contract = Inputs {
            list: contract.into_iter().collect(),
            ..Inputs::default()
        };
        let tests = tests.iter().filter_map(|test| {
            let (file, _) = test.tag.as_ref()?;
            let line = test.declaration.as_ref().ok()?.first_line;
            Some(self.sources.of_test(file, line))
        });
        Inputs::join([contract].into_iter().chain(tests))
    }

    fn subject_test(&self, id: &str) -> Test {
        let tags = self.inspection.with_key(id);
        let mut tags = tags.map(|inspected| &inspected.tag);
        let (tag, second) = (tags.next(), tags.next());
        let declaration = match (tag, second) {
            (None, _) => Err("does not exist".to_string()),
            (Some(first), Some(second)) => Err(format!(
                "two tests have the tag, {}:{} and {}:{}",
                first.file, first.line, second.file, second.line
            )),
            (Some(tag), None) => self
                .declarations
                .at(&self.root.join(&tag.file), tag.line)
                .map_err(|reason| format!("its source is not certain, because {reason}")),
        };
        Test {
            id: id.to_string(),
            tag: tag.map(|tag| (tag.file.clone(), tag.line)),
            is_shared: second.is_some(),
            declaration,
        }
    }
}
