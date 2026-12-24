//! What an extraction has reached, and how it is shown.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{EVIDENCE, INVENTORY};
use crate::error::Outcome;
use crate::output::Report;
use crate::scenarios::NamedRequirement;

#[derive(Debug, Serialize)]
pub struct SetupReport {
    pub evidence: &'static str,
    /// False if it was there.
    pub evidence_created: bool,
    pub inventory: &'static str,
    pub inventory_created: bool,
}

impl Report for SetupReport {
    fn text(&self) -> String {
        let line = |file: &str, created: bool| match created {
            true => format!("created {file}"),
            false => format!("kept {file}, which already exists"),
        };
        format!(
            "{}\n{}",
            line(self.evidence, self.evidence_created),
            line(self.inventory, self.inventory_created)
        )
    }
}

#[derive(Debug, Serialize)]
pub struct ExtractReport {
    /// Whether everything that is recorded is settled. Not whether everything
    /// was found.
    pub ok: bool,
    pub evidence_file: &'static str,
    pub inventory_file: &'static str,
    pub requirements: Vec<Extracted>,
    pub inventory: Vec<InventoryEntry>,
    pub problems: Vec<String>,
    pub states: BTreeMap<State, usize>,
    pub coverage: BTreeMap<Coverage, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Approved,
    /// Nobody has decided, or the approval lacks something.
    Open,
    Rejected,
    /// The text is not the one that was approved.
    Changed,
    /// Without a line in the ledger.
    Unrecorded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Coverage {
    Covered,
    Excluded,
    Unresolved,
    Unexamined,
}

/// Texts are empty if the ledger has no line.
#[derive(Debug, Clone, Serialize)]
pub struct Extracted {
    #[serde(flatten)]
    pub requirement: NamedRequirement,
    /// What belongs into the column "Checked against".
    pub fingerprint: String,
    pub state: State,
    pub basis: String,
    pub flag: String,
    pub evidence: String,
    pub decided_by: String,
    /// In the ledger.
    pub ledger_line: Option<usize>,
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct InventoryEntry {
    pub name: String,
    pub kind: String,
    pub state: Coverage,
    pub requirements: Vec<String>,
    pub reason: String,
    pub line: usize,
    pub notes: Vec<String>,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Open => "open",
            Self::Rejected => "rejected",
            Self::Changed => "changed",
            Self::Unrecorded => "unrecorded",
        }
    }
}

impl Coverage {
    fn as_str(self) -> &'static str {
        match self {
            Self::Covered => "covered",
            Self::Excluded => "excluded",
            Self::Unresolved => "unresolved",
            Self::Unexamined => "unexamined",
        }
    }

    fn is_settled(self) -> bool {
        matches!(self, Self::Covered | Self::Excluded)
    }
}

impl ExtractReport {
    // [impl:extract/fr-006#1]
    pub(super) fn new(
        requirements: Vec<Extracted>,
        inventory: Vec<InventoryEntry>,
        problems: Vec<String>,
    ) -> Self {
        let mut states = BTreeMap::new();
        for item in &requirements {
            *states.entry(item.state).or_default() += 1;
        }
        let mut coverage = BTreeMap::new();
        for entry in &inventory {
            *coverage.entry(entry.state).or_default() += 1;
        }
        let is_settled = |entry: &InventoryEntry| entry.state.is_settled();
        Self {
            ok: problems.is_empty()
                && requirements.iter().all(|r| r.state == State::Approved)
                && inventory.iter().all(is_settled),
            evidence_file: EVIDENCE,
            inventory_file: INVENTORY,
            requirements,
            inventory,
            problems,
            states,
            coverage,
        }
    }
}

fn counts<K: Copy>(counts: &BTreeMap<K, usize>, name: impl Fn(K) -> &'static str) -> String {
    let counts = counts.iter().map(|(key, n)| format!("{n} {}", name(*key)));
    let counts: Vec<String> = counts.collect();
    if counts.is_empty() {
        "none".to_string()
    } else {
        counts.join(", ")
    }
}

impl Report for ExtractReport {
    fn text(&self) -> String {
        let mut lines = vec![format!("Requirements, with {EVIDENCE}")];
        for item in &self.requirements {
            let mark = if item.state == State::Approved {
                "✔"
            } else {
                "✘"
            };
            let requirement = &item.requirement;
            let title = requirement.title.as_deref().unwrap_or_default();
            lines.push(format!(
                "  {mark} {}  {title}: {}",
                requirement.id,
                item.state.as_str()
            ));
            let mut about = Vec::new();
            if !item.basis.is_empty() {
                about.push(item.basis.clone());
            }
            if !item.flag.is_empty() {
                about.push(item.flag.clone());
            }
            about.push(format!("fingerprint {}", item.fingerprint));
            lines.push(format!("      {}", about.join(", ")));
            if !item.evidence.is_empty() {
                lines.push(format!("      {}", item.evidence));
            }
            lines.extend(item.notes.iter().map(|note| format!("      • {note}")));
        }
        lines.push(format!("\nInventory, in {INVENTORY}"));
        for entry in &self.inventory {
            let mark = if entry.state.is_settled() {
                "✔"
            } else {
                "✘"
            };
            let by = match entry.requirements.is_empty() {
                true => String::new(),
                false => format!(" by {}", entry.requirements.join(", ")),
            };
            let reason = match entry.reason.as_str() {
                "" => String::new(),
                reason => format!(" ({reason})"),
            };
            let (kind, name, state) = (&entry.kind, &entry.name, entry.state.as_str());
            lines.push(format!("  {mark} {kind} {name}: {state}{by}{reason}"));
            lines.extend(entry.notes.iter().map(|note| format!("      • {note}")));
        }
        if !self.problems.is_empty() {
            lines.push("\nProblems".to_string());
            lines.extend(self.problems.iter().map(|problem| format!("  ✘ {problem}")));
        }
        lines.push(format!(
            "\nRequirements: {}\nInventory: {}",
            counts(&self.states, State::as_str),
            counts(&self.coverage, Coverage::as_str)
        ));
        lines.push(
            "The inventory has what somebody wrote down. Neither this nor a passing trace shows that nothing was missed."
                .to_string(),
        );
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
