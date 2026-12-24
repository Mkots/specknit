//! The comparison of two environments, and how it is shown.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::baseline::Class;
use crate::config::Parity;
use crate::error::Outcome;
use crate::output::Report;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// Preserved, and both environments show it.
    Same,
    /// A difference that somebody decided, and the tests show it.
    Intended,
    Unexpected,
    MissingDecision,
    /// The evidence does not suffice.
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SideState {
    Passed,
    Failed,
    Unverified,
}

/// The tests in one environment.
#[derive(Debug, Serialize)]
pub struct Side {
    pub state: SideState,
    pub tests: Vec<String>,
    /// What did not pass.
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub verdict: Verdict,
    #[serde(skip)]
    pub name: String,
    pub class: Class,
    /// In the baseline and in the target.
    pub ids: Vec<String>,
    /// `None` if nothing is expected there.
    pub baseline: Option<Side>,
    pub target: Option<Side>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Parities {
    pub ok: bool,
    pub baseline: String,
    /// The test projects of each environment.
    pub environments: Parity,
    pub requirements: Vec<Row>,
    /// Decisions that do not fit.
    pub problems: Vec<String>,
    /// Reports that cannot be read or do not belong together.
    pub unusable_reports: Vec<String>,
    pub summary: BTreeMap<Verdict, usize>,
}

impl Verdict {
    const ALL: [Self; 5] = [
        Self::Unexpected,
        Self::MissingDecision,
        Self::Unverified,
        Self::Intended,
        Self::Same,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Intended => "intended changes",
            Self::Unexpected => "unexpected differences",
            Self::MissingDecision => "missing decisions",
            Self::Unverified => "unverified",
        }
    }

    fn is_fine(self) -> bool {
        matches!(self, Self::Same | Self::Intended)
    }
}

impl Side {
    pub(super) fn unverified(note: String) -> Self {
        Self {
            state: SideState::Unverified,
            tests: Vec::new(),
            notes: vec![note],
        }
    }

    pub(super) fn lacks(&mut self, note: String) {
        if self.state == SideState::Passed {
            self.state = SideState::Unverified;
        }
        self.notes.push(note);
    }

    pub(super) fn fails(&mut self, note: String) {
        self.state = SideState::Failed;
        self.notes.push(note);
    }
}

impl Parities {
    // [impl:parity/fr-005#1]
    pub(super) fn new(
        baseline: &str,
        environments: &Parity,
        requirements: Vec<Row>,
        problems: Vec<String>,
        unusable_reports: Vec<String>,
    ) -> Self {
        let mut summary: BTreeMap<_, _> = Verdict::ALL.into_iter().map(|v| (v, 0)).collect();
        for row in &requirements {
            *summary.entry(row.verdict).or_default() += 1;
        }
        Self {
            ok: problems.is_empty()
                && unusable_reports.is_empty()
                && requirements.iter().all(|row| row.verdict.is_fine()),
            baseline: baseline.to_string(),
            environments: environments.clone(),
            requirements,
            problems,
            unusable_reports,
            summary,
        }
    }
}

impl Report for Parities {
    fn text(&self) -> String {
        let (old, new) = (&self.environments.baseline, &self.environments.target);
        let mut lines = vec![format!(
            "Baseline {} in {}, target in {}",
            self.baseline,
            old.join(", "),
            new.join(", ")
        )];
        for verdict in Verdict::ALL {
            let mut rows = self
                .requirements
                .iter()
                .filter(|r| r.verdict == verdict)
                .peekable();
            if rows.peek().is_none() {
                continue;
            }
            lines.push(format!("\n{}", verdict.as_str()));
            for row in rows {
                let mark = if verdict.is_fine() { "✔" } else { "✘" };
                lines.push(format!("  {mark} {} ({})", row.name, row.class.as_str()));
                lines.extend(row.reasons.iter().map(|reason| format!("      • {reason}")));
            }
        }
        for (title, list) in [
            ("problems", &self.problems),
            ("unusable reports", &self.unusable_reports),
        ] {
            if !list.is_empty() {
                lines.push(format!("\n{title}"));
                lines.extend(list.iter().map(|line| format!("  ✘ {line}")));
            }
        }
        let counts = Verdict::ALL.iter();
        let counts = counts.map(|v| format!("{} {}", self.summary[v], v.as_str()));
        lines.push(format!("\n{}", counts.collect::<Vec<_>>().join(", ")));
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        match self.unusable_reports.is_empty() {
            true => Outcome::of(self.ok),
            false => Outcome::Incomplete,
        }
    }
}
