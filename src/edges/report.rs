//! The edge cases of a feature, and how they are shown.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::context::tasks::Task;
use crate::error::Outcome;
use crate::feature::FeatureReport;
use crate::output::Report;
use crate::scenarios::{NamedRequirement, Scenario};

#[derive(Debug, Serialize)]
pub struct EdgesReport {
    /// Whether every case is settled. Says nothing about the results of tests.
    pub ok: bool,
    pub feature: String,
    pub group: String,
    /// `edges.md`, if it exists.
    pub file: Option<String>,
    pub requirements: Vec<CheckedRequirement>,
    /// In the order of the requirements.
    pub cases: Vec<Case>,
    pub summary: BTreeMap<State, usize>,
    pub needs_another_look: usize,
}

#[derive(Debug, Serialize)]
pub struct CheckedRequirement {
    #[serde(flatten)]
    pub requirement: NamedRequirement,
    /// What belongs into the column "Checked against".
    pub fingerprint: String,
    /// How many cases are about it.
    pub cases: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// A scenario names it, and its tests are linked.
    Covered,
    /// The result is defined, but the scenario or a test is absent.
    Missing,
    /// Nobody has decided it, or the entry lacks something.
    #[default]
    Unresolved,
    Dismissed,
    NotApplicable,
}

/// Texts are empty if there is no line in `edges.md`.
#[derive(Debug, Default, Serialize)]
pub struct Case {
    pub name: String,
    pub requirement: Option<NamedRequirement>,
    pub state: State,
    /// The requirement is not the one that the decision was made for.
    pub needs_another_look: bool,
    /// In `edges.md`.
    pub line: Option<usize>,
    pub decision: Option<String>,
    pub expected: String,
    pub source: String,
    pub reason: String,
    pub decided_by: String,
    pub checked_against: String,
    /// With the results of its tests.
    pub scenario: Option<Scenario>,
    /// Those that quote the name.
    pub tasks: Vec<CaseTask>,
    /// What is absent or does not fit.
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CaseTask {
    pub id: String,
    pub done: bool,
    /// In `tasks.md`.
    pub line: usize,
}

impl CaseTask {
    pub(super) fn of(task: &Task) -> Self {
        Self {
            id: task.id.clone(),
            done: task.done,
            line: task.line,
        }
    }
}

impl State {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Covered => "covered",
            Self::Missing => "missing",
            Self::Unresolved => "unresolved",
            Self::Dismissed => "dismissed",
            Self::NotApplicable => "not applicable",
        }
    }
}

impl Case {
    pub(super) fn note(&mut self, note: String) {
        self.notes.push(note);
    }

    pub(crate) fn is_settled(&self) -> bool {
        !matches!(self.state, State::Missing | State::Unresolved)
            && !self.needs_another_look
            && self.notes.is_empty()
    }

    fn text(&self, lines: &mut Vec<String>) {
        let mark = match self.state {
            _ if !self.is_settled() => "✘",
            State::Covered => "✔",
            _ => "-",
        };
        let look = if self.needs_another_look {
            ", needs another look"
        } else {
            ""
        };
        let state = self.state.as_str();
        lines.push(format!("  {mark} {}: {state}{look}", self.name));
        let expected = if self.decision.as_deref() == Some("open") {
            "question"
        } else {
            "expected"
        };
        for (label, text) in [
            (expected, &self.expected),
            ("source", &self.source),
            ("reason", &self.reason),
            ("decided by", &self.decided_by),
        ] {
            if !text.is_empty() {
                lines.push(format!("      {label:<11}{text}"));
            }
        }
        if let Some(scenario) = &self.scenario {
            let (line, evidence) = (scenario.line, scenario.evidence.as_str());
            let place = format!("scenarios.md:{line}");
            lines.push(format!("      {:<11}{place}  {evidence}", "scenario"));
            for test in &scenario.tests {
                let state = test.state();
                let same = scenario.tests.iter().filter(|other| other.id == test.id);
                let place = match (&test.file, test.line) {
                    (Some(file), Some(line)) if same.count() > 1 => format!("  {file}:{line}"),
                    _ => String::new(),
                };
                lines.push(format!("      {:<11}{}{place}  {state}", "test", test.id));
            }
        }
        for task in &self.tasks {
            let state = if task.done { "done" } else { "open" };
            lines.push(format!("      {:<11}{}  {state}", "task", task.id));
        }
        lines.extend(self.notes.iter().map(|note| format!("      • {note}")));
        if self.needs_another_look {
            lines.push(if self.checked_against.is_empty() {
                "      • it does not say which text it was checked against".to_string()
            } else {
                let then = &self.checked_against;
                format!("      • it was checked against {then}, and the requirement has changed")
            });
        }
    }
}

impl EdgesReport {
    pub(super) fn new(
        status: FeatureReport,
        file: Option<String>,
        requirements: Vec<CheckedRequirement>,
        cases: Vec<Case>,
    ) -> Self {
        let mut summary = BTreeMap::new();
        for case in &cases {
            *summary.entry(case.state).or_default() += 1;
        }
        Self {
            ok: cases.iter().all(Case::is_settled),
            needs_another_look: cases.iter().filter(|case| case.needs_another_look).count(),
            feature: status.feature,
            group: status.group,
            file,
            requirements,
            cases,
            summary,
        }
    }
}

impl Report for EdgesReport {
    // [impl:edges/fr-005#1]
    fn text(&self) -> String {
        let mut lines = vec![format!("Edge cases of specs/{}", self.feature)];
        let mut cases: HashMap<&str, Vec<&Case>> = HashMap::new();
        for case in &self.cases {
            if let Some(requirement) = &case.requirement {
                cases.entry(&requirement.id).or_default().push(case);
            }
        }
        for checked in &self.requirements {
            let NamedRequirement { id, title, .. } = &checked.requirement;
            let (title, now) = (title.as_deref().unwrap_or_default(), &checked.fingerprint);
            lines.extend([String::new(), format!("{id}  {title}  [{now}]")]);
            if checked.cases == 0 {
                lines.push("  no cases".to_string());
            }
            for case in cases.get(id.as_str()).into_iter().flatten() {
                case.text(&mut lines);
            }
        }
        let own = self.requirements.iter();
        let own: HashSet<&str> = own.map(|own| own.requirement.id.as_str()).collect();
        let is_shown = |case: &&Case| {
            let requirement = case.requirement.as_ref();
            requirement.is_some_and(|item| own.contains(item.id.as_str()))
        };
        let others = self.cases.iter().filter(|case| !is_shown(case));
        for (index, case) in others.enumerate() {
            if index == 0 {
                lines.extend([
                    String::new(),
                    "Not about a requirement of the feature".into(),
                ]);
            }
            case.text(&mut lines);
        }
        lines.extend([String::new(), "Summary".to_string()]);
        for state in [
            State::Covered,
            State::Missing,
            State::Unresolved,
            State::Dismissed,
            State::NotApplicable,
        ] {
            let count = self.summary.get(&state).copied().unwrap_or_default();
            lines.push(format!("  {:<19}{count}", state.as_str()));
        }
        let look = self.needs_another_look;
        lines.extend([
            format!("  {:<19}{look}", "needs another look"),
            String::new(),
            if self.ok { "ok" } else { "not ok" }.to_string(),
        ]);
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
