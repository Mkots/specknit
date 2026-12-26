//! What `specknit review` found, and how it is shown.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::recorded::Recorded;
use crate::bindings::{Bound, Rebound};
use crate::codeowners::{self, Codeowners, Ownership};
use crate::git::Comparison;
use crate::output::Report;
use crate::project::Project;
use crate::trace::{Edge, Requirement, is_test};

/// The outcome is always clean: a change is something to look at, no defect.
#[derive(Debug, Serialize)]
pub struct ReviewReport {
    #[serde(flatten)]
    pub comparison: Comparison,
    pub changes: Vec<RequirementChange>,
    /// Which of the changes are one, as somebody recorded it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<Recorded>,
    pub summary: BTreeMap<Kind, usize>,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codeowners: Option<codeowners::Source>,
    /// By the file of a requirement or its evidence.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub owners: BTreeMap<String, Ownership>,
    /// The changed files that someone bound to a requirement, by its key, also
    /// to one that did not change.
    #[serde(skip)]
    pub bound: BTreeMap<String, BTreeSet<Bound>>,
    /// The bindings that only one side has, likewise.
    #[serde(skip)]
    pub rebound: BTreeMap<String, BTreeSet<Rebound>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Added,
    Removed,
    /// The revision is another one, and so may be the text.
    Revised,
    /// Another text at the same revision.
    Edited,
    /// Other needs at the same revision and with the same text.
    Needs,
    /// The definition is the same, but code or a test for it is gone.
    Evidence,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Revised => "revised",
            Self::Edited => "edited at the same revision",
            Self::Needs => "other needs at the same revision",
            Self::Evidence => "unchanged, but evidence was removed",
        }
    }
}

/// A need that asks for another revision than before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedNeed {
    pub before: String,
    pub after: String,
}

#[derive(Debug, Serialize)]
pub struct RequirementChange {
    pub kind: Kind,
    pub before: Option<Version>,
    pub after: Option<Version>,
    /// Without revisions. Empty for an added or removed requirement.
    pub removed_needs: Vec<String>,
    pub added_needs: Vec<String>,
    /// Those that follow the revision of the requirement are left out.
    pub changed_needs: Vec<ChangedNeed>,
    pub evidence: Vec<Evidence>,
    pub removed_evidence: Vec<Evidence>,
    /// Changed files that belong to it because someone says so. No evidence.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bound_files: Vec<Bound>,
    /// The references of other requirements to this one.
    pub dependents: Vec<Edge>,
}

/// A requirement on one side of the comparison.
#[derive(Debug, Serialize)]
pub struct Version {
    pub id: String,
    pub title: Option<String>,
    pub statement: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Serialize)]
pub struct Evidence {
    pub id: String,
    pub file: String,
    /// In the old version of the file if the evidence was removed.
    pub line: usize,
    pub state: State,
    pub file_changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// The revisions match, which says nothing about the text.
    Linked,
    /// Made for another revision.
    Outdated,
    /// Still there, but the requirement does not need it any more.
    Unlinked,
    Removed,
}

impl Version {
    pub(super) fn of(item: &Requirement) -> Self {
        Self {
            id: item.id.clone(),
            title: item.title.clone(),
            statement: item.statement.clone(),
            file: item.file.clone(),
            line: item.line,
        }
    }

    fn place(&self) -> String {
        format!("{}:{}", self.file, self.line)
    }
}

impl RequirementChange {
    /// The new version, or the old one of a removed requirement.
    ///
    /// # Panics
    ///
    /// If both versions are missing, which [`super::review`] never returns.
    pub fn current(&self) -> &Version {
        let version = self.after.as_ref().or(self.before.as_ref());
        version.expect("a change has at least one side")
    }

    pub(super) fn place(&self) -> (&str, usize) {
        let version = self.current();
        (&version.file, version.line)
    }

    fn advice(&self) -> &'static str {
        match self.kind {
            Kind::Added => "Check that the code and tests do what it says.",
            Kind::Removed => "Check whether the code and tests below should go as well.",
            Kind::Revised => {
                "Revisit the behaviour and the tests marked as outdated before you update their tags."
            }
            Kind::Edited => {
                "Did the meaning change? If so, raise the revision and revisit the code and tests. If not, nothing is left to do."
            }
            Kind::Needs => "Check that the requirement is still tested as it should be.",
            Kind::Evidence => "Check whether the code or test was removed on purpose.",
        }
    }

    // [impl:review/fr-006#1]
    fn text(&self, lines: &mut Vec<String>) {
        self.facts(lines);
        lines.push(format!("    {}", self.advice()));
    }

    /// Everything but the advice.
    pub(super) fn facts(&self, lines: &mut Vec<String>) {
        let current = self.current();
        let title = current.title.as_deref();
        let title = title.map_or(String::new(), |title| format!(" \"{title}\""));
        let id = match (&self.before, &self.after) {
            (Some(old), Some(new)) if old.id != new.id => format!("{} -> {}", old.id, new.id),
            _ => current.id.clone(),
        };
        lines.push(format!("{id}{title}: {}", self.kind.label()));
        match (&self.before, &self.after) {
            (Some(old), Some(new)) if old.file != new.file => {
                lines.push(format!("    at {}, before {}", new.place(), old.place()));
            }
            _ => lines.push(format!("    at {}", current.place())),
        }
        if let (Some(old), Some(new)) = (&self.before, &self.after) {
            let full = |version: &Version| {
                let title = version.title.as_deref().unwrap_or_default();
                let words = title.split_whitespace();
                (
                    words.collect::<Vec<_>>().join(" "),
                    version.statement.clone(),
                )
            };
            let (old, new) = (full(old), full(new));
            let mut show = |label: &str, old: &str, new: &str| {
                let words = |text: &str| text.split_whitespace().map(str::to_string).collect();
                let (a, b): (Vec<String>, Vec<String>) = (words(old), words(new));
                if a != b {
                    lines.push(format!("    {label}before: {}", a.join(" ")));
                    lines.push(format!("    {label}after:  {}", b.join(" ")));
                }
            };
            show("title ", &old.0, &new.0);
            show("", &old.1, &new.1);
        }
        for (label, needs) in [
            ("removed", &self.removed_needs),
            ("added", &self.added_needs),
        ] {
            let (tests, others): (Vec<_>, Vec<_>) =
                needs.iter().map(String::as_str).partition(|n| is_test(n));
            for (what, needs) in [("test needs", tests), ("needs", others)] {
                if !needs.is_empty() {
                    lines.push(format!("    {label} {what}: {}", needs.join(", ")));
                }
            }
        }
        for ChangedNeed { before, after } in &self.changed_needs {
            lines.push(format!("    changed need: {before} -> {after}"));
        }
        for evidence in self.evidence.iter().chain(&self.removed_evidence) {
            lines.push(format!("    • {}", evidence.text()));
        }
        for bound in &self.bound_files {
            lines.push(format!("    ? {}, and changed", bound.text()));
        }
        // [impl:review/fr-008#1]
        for edge in &self.dependents {
            lines.push(format!("    ← {}", edge.text()));
        }
    }
}

impl Evidence {
    fn text(&self) -> String {
        let state = match self.state {
            State::Linked => "linked",
            State::Outdated => "outdated",
            State::Unlinked => "no longer needed",
            State::Removed => "removed",
        };
        let file = if self.file_changed {
            "file changed"
        } else {
            "file not changed"
        };
        format!("{}  {}:{}  {state}, {file}", self.id, self.file, self.line)
    }
}

impl ReviewReport {
    pub(super) fn new(
        comparison: Comparison,
        changes: Vec<RequirementChange>,
        bound: BTreeMap<String, BTreeSet<Bound>>,
        rebound: BTreeMap<String, BTreeSet<Rebound>>,
    ) -> Self {
        let mut summary = BTreeMap::new();
        for change in &changes {
            *summary.entry(change.kind).or_default() += 1;
        }
        Self {
            comparison,
            changes,
            records: Vec::new(),
            summary,
            codeowners: None,
            owners: BTreeMap::new(),
            bound,
            rebound,
        }
    }

    // [impl:review/fr-007#1]
    /// Add the owners of the requirements and their evidence.
    pub fn with_owners(mut self, project: &Project, owners: Option<&Codeowners>) -> Self {
        let Some(owners) = owners else {
            return self;
        };
        let Ok(root) = std::path::absolute(project.root()) else {
            return self;
        };
        for change in &self.changes {
            let evidence = change.evidence.iter().chain(&change.removed_evidence);
            let files = evidence.map(|evidence| &evidence.file);
            for file in files.chain([&change.current().file]) {
                if let Some(ownership) = owners.of(&root, file) {
                    self.owners.insert(file.clone(), ownership);
                }
            }
        }
        self.codeowners = Some(owners.source.clone());
        self
    }
}

impl Report for ReviewReport {
    fn text(&self) -> String {
        let mut lines = vec![self.comparison.heading(), String::new()];
        for record in &self.records {
            record.text(&self.changes, &mut lines);
            lines.push(String::new());
        }
        let is_shown = |at: usize| self.records.iter().any(|record| record.has(at));
        let others = self.changes.iter().enumerate();
        let others: Vec<_> = others.filter(|(at, _)| !is_shown(*at)).collect();
        for (_, change) in &others {
            change.text(&mut lines);
            lines.push(String::new());
        }
        if !self.owners.is_empty() {
            lines.push("Owners".to_string());
            for (file, ownership) in &self.owners {
                let entries = ownership.entries.iter();
                let owners: Vec<_> = entries.map(|entry| entry.owners.join(" ")).collect();
                lines.push(format!("  {file}  {}", owners.join(", ")));
            }
            lines.push(String::new());
        }
        if !self.records.is_empty() {
            lines.push(match self.records.len() {
                1 => "1 recorded change to review.".to_string(),
                count => format!("{count} recorded changes to review."),
            });
        }
        lines.push(match others.len() {
            0 if !self.records.is_empty() => "No other requirement changed.".to_string(),
            0 => "No requirement changed.".to_string(),
            1 => "1 requirement to review.".to_string(),
            count => format!("{count} requirements to review."),
        });
        lines.push("This is no verdict; `specknit trace` checks the links.".to_string());
        lines.join("\n")
    }
}
