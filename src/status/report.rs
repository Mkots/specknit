//! How the status and one explained requirement are shown.

use serde::Serialize;

use super::explain::{ExplainReport, Explained};
use super::problems::Problem;
use crate::config::Profile;
use crate::gate::State;
use crate::output::Report;

/// Raised when something in the JSON changes its meaning or goes away.
pub const VERSION: u32 = 1;

/// The outcome is always clean: `specknit gate` gives the verdict.
#[derive(Debug, Serialize)]
pub struct StatusReport {
    pub version: u32,
    pub profile: Profile,
    /// In the project.
    pub requirements: usize,
    pub implemented: Progress,
    pub verified: Progress,
    pub reviewed: Progress,
    pub compared: Compared,
    /// Errors first.
    pub problems: Vec<Problem>,
    /// What the policy only warns about.
    pub warnings: usize,
    pub next_steps: Vec<String>,
}

/// Every requirement counts once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// `None` if nothing is known.
    pub done: Option<usize>,
    pub open: usize,
    /// Requirements that need none.
    pub not_needed: usize,
    pub unknown: usize,
}

/// The base for changed texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Compared {
    pub base: String,
    /// Why it cannot be compared with, if it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
}

impl Progress {
    /// `none` says what the requirements do not need.
    fn text(&self, none: &str) -> String {
        let mut notes = Vec::new();
        let done = match self.done {
            Some(done) => format!("{done:>5}"),
            None => {
                notes.push("no usable test results".to_string());
                "    ?".to_string()
            }
        };
        if self.done.is_some() && self.unknown > 0 {
            notes.push(format!("{} unknown", self.unknown));
        }
        if self.not_needed > 0 {
            notes.push(format!("{} {none}", self.not_needed));
        }
        match notes.is_empty() {
            true => done,
            false => format!("{done}  ({})", notes.join(", ")),
        }
    }
}

// [impl:status/fr-006#1]
impl Report for StatusReport {
    fn text(&self) -> String {
        let mut lines = vec!["Specknit · Project health".to_string(), String::new()];
        lines.push(format!("{:<14}{:>5}", "Requirements", self.requirements));
        for (name, progress, none) in [
            ("Implemented", &self.implemented, "need no code"),
            ("Verified", &self.verified, "need no test"),
            ("Reviewed", &self.reviewed, "with nothing to review"),
        ] {
            lines.push(format!("{name:<14}{}", progress.text(none)));
        }
        lines.extend([String::new(), "Problems".to_string()]);
        if self.problems.is_empty() {
            lines.push("  none".to_string());
        }
        let widths = self.problems.iter().map(|p| p.message.chars().count());
        let width = widths.max().unwrap_or_default();
        for Problem {
            message, command, ..
        } in &self.problems
        {
            lines.push(format!("  {message:<width$}  {command}"));
        }
        match self.warnings {
            0 => {}
            1 => lines.push("  1 warning of the policy, which `specknit gate` shows".to_string()),
            count => lines.push(format!(
                "  {count} warnings of the policy, which `specknit gate` shows"
            )),
        }
        if let Some(reason) = &self.compared.unknown
            && self.requirements > 0
        {
            let base = &self.compared.base;
            let reason = reason.lines().next().unwrap_or_default();
            lines.push(format!(
                "  Changed texts are unknown without {base}: {reason}. Name another one with --base"
            ));
        }
        lines.extend([String::new(), "Next steps".to_string()]);
        lines.extend(self.next_steps.iter().map(|step| format!("  {step}")));
        lines.join("\n")
    }
}

impl Report for ExplainReport {
    fn text(&self) -> String {
        let mut lines = self.requirement.text();
        if !self.decisions.is_empty() {
            lines.push("  Decisions".to_string());
            let decisions = self.decisions.iter();
            lines.extend(decisions.map(|decision| format!("    • {}", decision.text())));
        }
        lines.extend([String::new(), "Checks".to_string()]);
        for Explained {
            check,
            state,
            detail,
            reasons,
        } in &self.checks
        {
            let mark = match state {
                State::Pass => "✔",
                State::Fail => "✘",
                State::Error => "⚠",
                State::NotApplicable | State::NotConfigured => "-",
            };
            let detail = detail.map_or(String::new(), |detail| format!(", {detail}"));
            let (check, state) = (check.as_str(), state.as_str());
            lines.push(format!("  {mark} {check}  {state}{detail}"));
            for why in reasons {
                lines.push(format!("      {}  {}", why.message, why.place()));
                lines.extend(why.notes.iter().map(|note| format!("        {note}")));
            }
        }
        lines.push(String::new());
        let base = &self.compared.base;
        lines.push(match (&self.compared.unknown, &self.change) {
            (Some(reason), _) => {
                let reason = reason.lines().next().unwrap_or_default();
                format!("Changes since {base} are unknown: {reason}")
            }
            (None, Some(change)) => format!("Since {base}: {}", change.kind.label()),
            (None, None) => format!("Since {base}: unchanged"),
        });
        lines.join("\n")
    }
}
