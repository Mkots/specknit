//! The numbers of a project that starts with specknit, and what was recorded.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{Mode, RECORD, Record};
use crate::error::Outcome;
use crate::gate::{Check, GateReport, State};
use crate::output::Report;
use crate::policy::Exempt;

#[derive(Debug, Serialize)]
pub struct AdoptionReport {
    pub mode: Mode,
    /// Whether the gate looks at the record.
    pub active: bool,
    /// Source and test files.
    pub files: Share,
    /// Requirements with everything that they need.
    pub traced: Share,
    /// Requirements with passed tests, of those that need one. `None` if no
    /// result can be used.
    pub tested: Option<Share>,
    /// `None` if nothing was recorded yet.
    pub recorded: Option<Gaps>,
    /// They make the gate fail.
    pub unrecorded: Gaps,
    /// Recorded files that need no excuse any more.
    pub closed: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RecordReport {
    /// Whether nothing is left out of the record.
    pub ok: bool,
    /// There was no record before.
    pub first: bool,
    pub active: bool,
    pub recorded: Gaps,
    /// How many gaps are gone since the last time.
    pub closed: usize,
    /// Gaps that were not in the last record.
    pub added: Gaps,
    /// Whether the user asked to record those, too.
    pub accepted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Gaps {
    pub files: BTreeSet<String>,
    /// What the policy misses, by requirement.
    pub requirements: BTreeMap<String, BTreeSet<Exempt>>,
}

/// A number with what it is a share of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Share {
    pub count: usize,
    pub of: usize,
    /// Rounded down, so that 100 means all. `None` of nothing.
    pub percent: Option<usize>,
}

impl From<Record> for Gaps {
    fn from(record: Record) -> Self {
        Self {
            files: record.files.into_keys().collect(),
            requirements: record.requirements,
        }
    }
}

impl Gaps {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.requirements.is_empty()
    }

    /// Such as `3 files and 2 checks of requirements`.
    fn text(&self) -> String {
        let checks: usize = self.requirements.values().map(BTreeSet::len).sum();
        let count = |count, one: &str, several: &str| match count {
            1 => format!("1 {one}"),
            count => format!("{count} {several}"),
        };
        format!(
            "{} without a requirement, {} of the policy",
            count(self.files.len(), "file", "files"),
            count(checks, "unmet rule", "unmet rules")
        )
    }

    fn lines(&self) -> Vec<String> {
        let files = self.files.iter().map(|file| format!("  {file}"));
        let requirements = self.requirements.iter().map(|(id, checks)| {
            let checks: Vec<&str> = checks.iter().map(|check| check.as_str()).collect();
            format!("  {id}  {}", checks.join(", "))
        });
        files.chain(requirements).collect()
    }
}

impl Share {
    pub fn new(count: usize, of: usize) -> Self {
        Self {
            count,
            of,
            percent: (count * 100).checked_div(of),
        }
    }

    /// `None` if nothing is known.
    pub fn of(gate: &GateReport, check: Check) -> Option<Self> {
        let states = gate.summary.checks.get(&check);
        let count = |state| states.and_then(|states| states.get(&state)).copied();
        let count = |state| count(state).unwrap_or_default();
        let done = count(State::Pass);
        let (failed, unknown) = (count(State::Fail), count(State::Error));
        (done + failed > 0 || unknown == 0).then(|| Self::new(done, done + failed + unknown))
    }

    // [impl:adoption/fr-006#1]
    fn text(&self, name: &str, unit: &str) -> String {
        let percent = self.percent.map_or("-".to_string(), |p| format!("{p}%"));
        format!(
            "{name:<34}{percent:>4}  {} of {} {unit}",
            self.count, self.of
        )
    }
}

const ACTIVATE: &str = "The gate does not look at the record until specknit.toml has \
     `adoption.mode = \"new-and-changed\"`";

impl Report for AdoptionReport {
    fn text(&self) -> String {
        let mut lines = vec![
            self.files.text("Files that lead to a requirement", "files"),
            self.traced
                .text("Requirements with code and tests", "requirements"),
            match &self.tested {
                Some(tested) => {
                    let unit = "requirements that need a test";
                    tested.text("Requirements with passed tests", unit)
                }
                None => {
                    "Requirements with passed tests       ?  no usable test results".to_string()
                }
            },
            String::new(),
        ];
        let Some(recorded) = &self.recorded else {
            lines.push("Nothing is recorded yet. Run `specknit adoption record`".to_string());
            return lines.join("\n");
        };
        lines.push(format!("Recorded: {}", recorded.text()));
        if !self.closed.is_empty() {
            lines.push(format!(
                "{} of these files need no excuse any more. Run `specknit adoption record`",
                self.closed.len()
            ));
        }
        if self.unrecorded.is_empty() {
            lines.push("Not recorded: nothing".to_string());
        } else {
            lines.push("Not recorded:".to_string());
            lines.extend(self.unrecorded.lines());
        }
        if !self.active {
            lines.extend([String::new(), ACTIVATE.to_string()]);
        }
        lines.join("\n")
    }
}

impl Report for RecordReport {
    fn text(&self) -> String {
        let mut lines = vec![format!("{RECORD}: {}", self.recorded.text())];
        if self.closed > 0 {
            lines.push(format!("Gone since the last time: {}", self.closed));
        }
        if !self.added.is_empty() {
            lines.push(match self.accepted {
                true => "New in the record, because of --accept-new:".to_string(),
                false => "Not recorded, because they are new. Link them to a requirement, or \
                          accept them with --accept-new:"
                    .to_string(),
            });
            lines.extend(self.added.lines());
        }
        if !self.active {
            lines.push(ACTIVATE.to_string());
        } else if self.first {
            lines.push(format!(
                "Next: commit {RECORD}, and run `specknit gate` in CI"
            ));
        }
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
