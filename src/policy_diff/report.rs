//! What `specknit policy diff` found, and how it is shown.

use serde::Serialize;

use crate::config::Profile;
use crate::error::Outcome;
use crate::output::Report;

#[derive(Debug, Serialize)]
pub struct PolicyDiff {
    /// The revision as the user named it.
    pub base: String,
    /// The commits that are compared with, usually one.
    pub merge_bases: Vec<String>,
    pub weakened: Vec<Change>,
    pub strengthened: Vec<Change>,
    /// Nobody can order the two sides without looking at them.
    pub changed: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    #[serde(skip)]
    pub direction: Direction,
    /// What changed, by a name that stays the same.
    pub code: &'static str,
    /// The setting, or the entry of a document.
    pub subject: String,
    /// `None` if it was added.
    pub before: Option<String>,
    /// `None` if it was removed.
    pub after: Option<String>,
    /// Empty for what is the same in all of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Something counts as good that did not before, or is not looked at.
    Weakened,
    Strengthened,
    Changed,
}

impl Direction {
    pub fn reversed(self) -> Self {
        match self {
            Self::Weakened => Self::Strengthened,
            Self::Strengthened => Self::Weakened,
            Self::Changed => Self::Changed,
        }
    }
}

impl Change {
    pub fn text(&self) -> String {
        let subject = &self.subject;
        let text = match (&self.before, &self.after) {
            (Some(before), Some(after)) => format!("{subject}: {before} → {after}"),
            (Some(before), None) => format!("{subject}: {before} was removed"),
            (None, Some(after)) => format!("{subject}: {after} was added"),
            (None, None) => format!("{subject} changed"),
        };
        match self.profiles[..] {
            [profile] => format!("{text} (profile {})", profile.as_str()),
            _ => text,
        }
    }

    fn place(&self) -> String {
        let line = self.line.map(|line| format!(":{line}"));
        format!("{}{}", self.file, line.unwrap_or_default())
    }
}

impl PolicyDiff {
    pub(super) fn new(base: String, merge_bases: Vec<String>, changes: Vec<Change>) -> Self {
        let mut report = Self {
            base,
            merge_bases,
            weakened: Vec::new(),
            strengthened: Vec::new(),
            changed: Vec::new(),
        };
        for change in changes {
            match change.direction {
                Direction::Weakened => report.weakened.push(change),
                Direction::Strengthened => report.strengthened.push(change),
                Direction::Changed => report.changed.push(change),
            }
        }
        report
    }
}

impl Report for PolicyDiff {
    // [impl:policy-diff/fr-004#1]
    fn text(&self) -> String {
        let commits = self.merge_bases.iter();
        let commits: Vec<&str> = commits.map(|c| c.get(..12).unwrap_or(c)).collect();
        let mut lines = vec![format!(
            "Working tree compared with {}, the merge base with {}",
            commits.join(" and "),
            self.base
        )];
        for (heading, changes) in [
            ("POLICY WEAKENED", &self.weakened),
            ("Strengthened", &self.strengthened),
            ("Changed, look at the difference", &self.changed),
        ] {
            if changes.is_empty() {
                continue;
            }
            lines.extend([String::new(), heading.to_string()]);
            for change in changes {
                lines.push(format!("  - {}  {}", change.text(), change.place()));
            }
        }
        if self.weakened.is_empty() {
            lines.extend([String::new(), "Nothing was weakened.".to_string()]);
        }
        lines.join("\n")
    }

    /// Like `specknit review`, it is no verdict. That is up to the gate.
    fn outcome(&self) -> Outcome {
        Outcome::Clean
    }
}
