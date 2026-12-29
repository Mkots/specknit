//! The verdict of the gate, and how it is shown.

use std::collections::BTreeMap;

use serde::Serialize;

use super::scope::{Extent, Scope};
use super::{Known, Proven, Removed};
use crate::affected::Reason;
use crate::change_review::Reviews;
use crate::config::Profile;
use crate::error::{Error, Outcome};
use crate::impact::JointChanges;
use crate::output::Report;
use crate::policy::{Exemption, Policy, Rule, Strength};
use crate::publish::{self, Publish};
use crate::scenarios::Change;
use crate::verify::TestCounts;

/// Raised when something in the JSON changes its meaning or goes away.
pub const VERSION: u32 = 1;

#[derive(Debug, Serialize)]
pub struct GateReport {
    pub version: u32,
    pub verdict: Verdict,
    /// Whether the verdict is about any requirement.
    pub evaluation: Evaluation,
    pub profile: Profile,
    pub scope: Scope,
    pub summary: Summary,
    pub work: Work,
    /// The evaluated ones, in the order of their files.
    pub requirements: Vec<Evaluated>,
    pub findings: Vec<Finding>,
    /// What the policy would like to have, and results whose age is only known from times. They do not change the verdict.
    pub warnings: Vec<Finding>,
    /// `None` if the settings cannot be read.
    pub policy: Option<Policy>,
    /// The exemptions of the policy that were needed.
    pub exemptions: Vec<Exemption>,
    /// What the requirements and their texts were compared with.
    pub revision_base: Compared,
    /// What the base has and the project does not. `None` if nobody asked or
    /// there is nothing to compare with.
    pub removed: Option<Vec<Removed>>,
    /// Who looked at the change. Left out if the trusted base does not ask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change_reviews: Option<Reviews>,
    /// Code and tests that changed together. They are no findings by themselves.
    /// `None` if there is nothing to compare with.
    pub joint_changes: Option<JointChanges>,
}

/// Whether changed texts and removed requirements were looked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Compared {
    With(String),
    /// The policy asks for one of them, and nobody named a revision.
    WithoutBase,
    NotAsked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
    /// Something could not be evaluated. There can be known defects as well.
    Error,
}

/// A pass says little if there was nothing to evaluate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Evaluation {
    /// At least one requirement.
    Evaluated,
    /// The change affects none.
    NoImpact,
    /// The change removes requirements and affects no other one.
    OnlyRemoved,
    /// The project has none.
    NoRequirements,
    /// Something kept it from starting.
    NotStarted,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    /// In the project.
    pub requirements: usize,
    pub evaluated: usize,
    pub not_evaluated: usize,
    pub defects: usize,
    pub errors: usize,
    pub warnings: usize,
    /// How many evaluated requirements have each state of each check.
    pub checks: BTreeMap<Check, BTreeMap<State, usize>>,
    /// What is known about the evaluated requirements.
    pub evidence: Proven,
}

/// How much was read for the verdict.
#[derive(Debug, Default, Serialize)]
pub struct Work {
    pub reports: usize,
    /// Source files that were parsed for what tests rely on.
    pub files: usize,
    /// How the tests of the evaluated requirements ended, each counted once.
    pub tests: TestCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Trace,
    Tests,
    Scenarios,
    Edges,
    Review,
}

/// From the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Nobody asked for the check.
    NotConfigured,
    /// The check has nothing to say about the requirement.
    NotApplicable,
    Pass,
    Fail,
    /// It is not known.
    Error,
}

/// The result of a check for one requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Checked {
    pub state: State,
    /// The word of the evaluator, such as `covered` or `stale`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Evaluated {
    pub id: String,
    pub title: Option<String>,
    pub file: String,
    pub line: usize,
    pub evidence: Known,
    pub checks: BTreeMap<Check, Checked>,
    /// Why it is evaluated. Empty if everything is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub selected_by: Vec<Reason>,
}

/// One reason against the verdict `pass`. Paths start at the root of the
/// project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// Stays the same, whatever the message says.
    pub code: String,
    pub check: Check,
    pub kind: Kind,
    /// `None` if it is about the project as a whole.
    pub requirement: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// More about the reason, one line each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// What is different from a recorded review.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Warning,
    Defect,
    Error,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Error => "ERROR",
        }
    }
}

impl Evaluation {
    fn as_str(self) -> &'static str {
        match self {
            Self::Evaluated => "evaluated",
            Self::NoImpact => "no_impact",
            Self::OnlyRemoved => "only_removed",
            Self::NoRequirements => "no_requirements",
            Self::NotStarted => "not_started",
        }
    }

    /// What to say instead of a pass.
    fn label(self) -> Option<&'static str> {
        match self {
            Self::NoImpact => Some("no impact"),
            Self::OnlyRemoved => Some("only removed"),
            Self::NoRequirements => Some("no requirements"),
            Self::Evaluated | Self::NotStarted => None,
        }
    }
}

impl Check {
    pub const ALL: [Self; 5] = [
        Self::Trace,
        Self::Tests,
        Self::Scenarios,
        Self::Edges,
        Self::Review,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Tests => "tests",
            Self::Scenarios => "scenarios",
            Self::Edges => "edges",
            Self::Review => "review",
        }
    }
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotConfigured => "not_configured",
            Self::NotApplicable => "not_applicable",
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Error => "error",
        }
    }
}

impl Checked {
    pub fn of(state: State) -> Self {
        Self {
            state,
            detail: None,
        }
    }

    fn as_str(&self) -> &'static str {
        self.detail.unwrap_or(self.state.as_str())
    }
}

impl Finding {
    pub fn new(code: impl Into<String>, check: Check, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            check,
            kind: Kind::Defect,
            requirement: None,
            message: message.into(),
            file: None,
            line: None,
            notes: Vec::new(),
            changes: Vec::new(),
        }
    }

    pub fn error(code: impl Into<String>, check: Check, error: &Error) -> Self {
        let text = error.to_string();
        let mut lines = text.lines().map(str::to_string);
        Self {
            kind: Kind::Error,
            message: lines.next().unwrap_or_default(),
            notes: lines.filter(|line| !line.trim().is_empty()).collect(),
            ..Self::new(code, check, "")
        }
    }

    pub fn about(mut self, requirement: Option<&str>) -> Self {
        self.requirement = requirement.map(str::to_string);
        self
    }

    pub fn at(mut self, file: &str, line: Option<usize>) -> Self {
        self.file = Some(file.to_string());
        self.line = line;
        self
    }

    fn place(&self) -> String {
        match (&self.file, self.line) {
            (Some(file), Some(line)) => format!("  {file}:{line}"),
            (Some(file), None) => format!("  {file}"),
            _ => String::new(),
        }
    }

    fn lines(&self, lines: &mut Vec<String>) {
        let mark = match self.kind {
            Kind::Defect => "✘",
            Kind::Error => "⚠",
            Kind::Warning => "•",
        };
        let (code, message, place) = (&self.code, &self.message, self.place());
        lines.push(format!("  {mark} {code}  {message}{place}"));
        lines.extend(self.notes.iter().map(|note| format!("      {note}")));
        for change in &self.changes {
            lines.extend(
                change
                    .lines()
                    .into_iter()
                    .map(|line| format!("      {line}")),
            );
        }
    }
}

impl GateReport {
    /// The report about something that kept the evaluation from starting.
    pub fn failed(profile: Profile, base: Option<&str>, error: &Error) -> Self {
        let finding = Finding::error("project.unusable", Check::Trace, error);
        Self {
            evaluation: Evaluation::NotStarted,
            ..Self::new(
                profile,
                Scope::unknown(base),
                0,
                Work::default(),
                Vec::new(),
                vec![finding],
            )
        }
    }

    // [impl:gate/fr-002#1]
    pub fn new(
        profile: Profile,
        scope: Scope,
        total: usize,
        work: Work,
        requirements: Vec<Evaluated>,
        findings: Vec<Finding>,
    ) -> Self {
        let count = |kind| findings.iter().filter(|found| found.kind == kind).count();
        let (defects, errors) = (count(Kind::Defect), count(Kind::Error));
        let mut checks: BTreeMap<Check, BTreeMap<State, usize>> = BTreeMap::new();
        for requirement in &requirements {
            for (check, checked) in &requirement.checks {
                let states = checks.entry(*check).or_default();
                *states.entry(checked.state).or_default() += 1;
            }
        }
        Self {
            version: VERSION,
            verdict: match (errors, defects) {
                (0, 0) => Verdict::Pass,
                (0, _) => Verdict::Fail,
                _ => Verdict::Error,
            },
            // [impl:affected/fr-006#3]
            evaluation: match (total, requirements.len()) {
                (0, _) => Evaluation::NoRequirements,
                (_, 0) => Evaluation::NoImpact,
                _ => Evaluation::Evaluated,
            },
            profile,
            scope,
            summary: Summary {
                requirements: total,
                evaluated: requirements.len(),
                not_evaluated: total - requirements.len(),
                defects,
                errors,
                warnings: 0,
                checks,
                evidence: Proven::count(requirements.iter().map(|item| &item.evidence)),
            },
            work,
            requirements,
            findings,
            warnings: Vec::new(),
            policy: None,
            exemptions: Vec::new(),
            revision_base: Compared::NotAsked,
            removed: None,
            change_reviews: None,
            joint_changes: None,
        }
    }

    pub fn reviewed(mut self, reviews: Option<Reviews>) -> Self {
        self.change_reviews = reviews;
        self
    }

    // [impl:lifecycle/fr-011#1]
    pub fn comparing(
        mut self,
        compared: Compared,
        removed: Option<Vec<Removed>>,
        joint_changes: Option<JointChanges>,
    ) -> Self {
        let is_affected = removed.as_ref().is_some_and(|removed| !removed.is_empty());
        if is_affected {
            self.scope.no_impact = false;
            if self.evaluation == Evaluation::NoImpact {
                self.evaluation = Evaluation::OnlyRemoved;
            }
        }
        self.revision_base = compared;
        self.removed = removed;
        self.joint_changes = joint_changes;
        self
    }

    fn removed(&self) -> &[Removed] {
        self.removed.as_deref().unwrap_or_default()
    }

    // [impl:policy/fr-008#1]
    /// Add the policy, and what it said beside the findings.
    pub fn with_policy(
        mut self,
        policy: &Policy,
        exemptions: Vec<Exemption>,
        warnings: Vec<Finding>,
    ) -> Self {
        self.policy = Some(policy.clone());
        self.exemptions = exemptions;
        self.summary.warnings = warnings.len();
        self.warnings = warnings;
        self
    }

    /// What the verdict says, and no more: a policy is satisfied, which does not
    /// mean that everything is done.
    fn claim(&self) -> String {
        let level = self
            .policy
            .as_ref()
            .map_or("", |policy| policy.level.as_str());
        let own = self.evaluation.label();
        if let Some(label) = own.filter(|_| self.verdict == Verdict::Pass) {
            let label = label.to_uppercase();
            return format!("{label}  nothing was held against the policy {level}");
        }
        let verdict = self.verdict.as_str();
        match self.verdict {
            Verdict::Pass => format!("{verdict}  policy {level} satisfied"),
            Verdict::Fail => format!("{verdict}  policy {level} not satisfied"),
            Verdict::Error => {
                format!("{verdict}  nobody knows whether the policy {level} is satisfied")
            }
        }
    }

    fn of(&self, id: Option<&str>) -> impl Iterator<Item = &Finding> {
        let findings = self.findings.iter();
        findings.filter(move |finding| finding.requirement.as_deref() == id)
    }
}

impl Report for GateReport {
    // [impl:gate/fr-008#2]
    fn text(&self) -> String {
        let Summary {
            requirements: total,
            evaluated,
            not_evaluated,
            defects,
            errors,
            ..
        } = self.summary;
        let extent = self.scope.effective.as_str();
        let mut lines = vec![
            self.claim(),
            format!("{extent}  {evaluated} of {total} requirements evaluated"),
        ];
        lines.extend(self.scope.lines());
        let policies = self.policy.iter();
        let changed = policies.filter(|policy| policy.name() != policy.level.as_str());
        lines.extend(changed.map(|policy| format!("Policy {}", policy.name())));
        if self.revision_base == Compared::WithoutBase {
            for (rule, what) in [
                (Rule::RequireRevisionOnChange, "Changed texts"),
                (Rule::RequireRemovalRecord, "Removed requirements"),
            ] {
                let policy = self.policy.as_ref();
                if policy.is_some_and(|policy| policy.strength(rule) != Strength::Off) {
                    let why = "because there is no --revision-base";
                    lines.push(format!("{what} were not looked for, {why}"));
                }
            }
        }
        let rule = Rule::RequireReviewOnJointChange;
        let policy = self.policy.as_ref();
        if self.joint_changes.is_none()
            && policy.is_some_and(|policy| policy.strength(rule) != Strength::Off)
        {
            let what = "Code and tests that changed together were not looked for";
            lines.push(format!("{what}, because there is no --revision-base"));
        }
        for (at, removed) in self.removed().iter().enumerate() {
            if at == 0 {
                lines.extend([String::new(), "Removed requirements".to_string()]);
            }
            let mut indent = "  ";
            for line in removed.lines() {
                lines.push(format!("{indent}{line}"));
                indent = "      ";
            }
        }
        if let Some(reviews) = &self.change_reviews {
            lines.extend([String::new(), "Reviews of the change".to_string()]);
            lines.extend(reviews.lines().into_iter().map(|line| format!("  {line}")));
        }
        let mut shown = Vec::new();
        for requirement in &self.requirements {
            let id = requirement.id.as_str();
            shown.push(id);
            if self.of(Some(id)).next().is_none() {
                continue;
            }
            let checks = requirement.checks.iter();
            let checks =
                checks.map(|(check, checked)| format!("  {}={}", check.as_str(), checked.as_str()));
            let checks: String = checks.collect();
            lines.extend([String::new(), format!("{id}{checks}")]);
            self.of(Some(id)).for_each(|found| found.lines(&mut lines));
        }
        if self.scope.effective == Extent::Affected && !self.requirements.is_empty() {
            lines.extend([String::new(), "Selected".to_string()]);
            for requirement in &self.requirements {
                let why = requirement.selected_by.first().map(Reason::text);
                let id = &requirement.id;
                lines.push(format!("  {id}  {}", why.unwrap_or_default()));
            }
        }
        // The links are checked for all requirements.
        let mut others: Vec<&str> = Vec::new();
        for finding in &self.findings {
            if let Some(id) = finding.requirement.as_deref()
                && !shown.contains(&id)
                && !others.contains(&id)
            {
                others.push(id);
            }
        }
        for id in others {
            let is_removed = self.removed().iter().any(|removed| removed.id == id);
            let state = match is_removed {
                true => "removed",
                false => "only its links were evaluated",
            };
            lines.extend([String::new(), format!("{id}  {state}")]);
            self.of(Some(id)).for_each(|found| found.lines(&mut lines));
        }
        if self.of(None).next().is_some() {
            lines.extend([String::new(), "Project".to_string()]);
            self.of(None).for_each(|found| found.lines(&mut lines));
        }
        let joint = self.joint_changes.iter().flat_map(JointChanges::lines);
        let joint: Vec<String> = joint.collect();
        if !joint.is_empty() {
            lines.push(String::new());
            lines.extend(joint);
        }
        if !self.warnings.is_empty() {
            lines.extend([String::new(), "Warnings".to_string()]);
            for warning in &self.warnings {
                match &warning.requirement {
                    Some(id) => {
                        let message = format!("{id}: {}", warning.message);
                        let warning = warning.clone();
                        Finding { message, ..warning }.lines(&mut lines);
                    }
                    None => warning.lines(&mut lines),
                }
            }
        }
        if !self.exemptions.is_empty() {
            lines.extend([String::new(), "Exemptions".to_string()]);
            for exemption in &self.exemptions {
                let (id, check) = (&exemption.requirement, exemption.check.as_str());
                let reason = exemption.reason.as_deref().unwrap_or("no reason given");
                lines.push(format!("  {id}  {check}: {reason}"));
            }
        }
        if evaluated > 0 {
            lines.extend([String::new(), "Evidence".to_string()]);
            for (kind, counts) in self.summary.evidence.lines() {
                lines.push(format!("  {kind:<21}{counts}"));
            }
        }
        lines.extend([String::new(), "Summary".to_string()]);
        for (check, states) in &self.summary.checks {
            let counts = states.iter().rev();
            let counts = counts.map(|(state, count)| format!("{count} {}", state.as_str()));
            let counts: Vec<_> = counts.collect();
            lines.push(format!("  {:<11}{}", check.as_str(), counts.join(", ")));
        }
        lines.push(format!("  {:<11}{defects}", "defects"));
        lines.push(format!("  {:<11}{errors}", "errors"));
        if !self.warnings.is_empty() {
            lines.push(format!("  {:<11}{}", "warnings", self.warnings.len()));
        }
        if not_evaluated > 0 {
            lines.push(format!("  {:<11}{not_evaluated}", "left out"));
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        match self.verdict {
            Verdict::Pass => Outcome::Clean,
            Verdict::Fail => Outcome::Defects,
            Verdict::Error => Outcome::Incomplete,
        }
    }
}

// [impl:gate/fr-009#1]
impl Publish for GateReport {
    const COMMAND: &'static str = "gate";
    const TEMPLATE: &'static str = include_str!("../../assets/reports/gate.html");

    fn outcome(&self) -> Outcome {
        Report::outcome(self)
    }

    fn label(&self) -> Option<&'static str> {
        let passed = self.verdict == Verdict::Pass;
        let is_part = self.scope.effective == Extent::Affected;
        let part = is_part.then_some("clean in the affected part");
        passed.then(|| self.evaluation.label().or(part)).flatten()
    }

    // [impl:run-plan/fr-006#1]
    fn outputs(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("evaluation", self.evaluation.as_str()),
            ("scope", self.scope.effective.as_str()),
        ]
    }

    fn details(&self) -> Vec<String> {
        let mut details = self.scope.details(self.summary.not_evaluated);
        let removed = self.removed().iter();
        let removed = removed.map(|removed| format!("removed: {}", removed.lines().join(", ")));
        details.extend(removed);
        let reviews = self.change_reviews.iter();
        let reviews = reviews.flat_map(|reviews| reviews.lines());
        details.extend(reviews.map(|line| format!("review of the change: {}", line.trim())));
        if !self.requirements.is_empty() {
            let kinds = self.summary.evidence.lines().into_iter();
            details.extend(kinds.map(|(kind, counts)| format!("{kind}: {counts}")));
        }
        details
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        vec![
            ("requirements", self.summary.requirements),
            ("evaluated", self.summary.evaluated),
            ("not evaluated", self.summary.not_evaluated),
            ("defects", self.summary.defects),
            ("errors", self.summary.errors),
            ("warnings", self.summary.warnings),
        ]
    }

    fn entries(&self) -> Vec<String> {
        // what could not be evaluated comes first
        let mut findings: Vec<&Finding> = self.findings.iter().collect();
        findings.sort_by_key(|finding| std::cmp::Reverse(finding.kind));
        let entries = findings.into_iter().map(|finding| {
            let requirement = finding.requirement.iter();
            let requirement = requirement.map(|id| format!("{} ", publish::code(id)));
            let requirement: String = requirement.collect();
            let place = finding.file.iter();
            let place = place.map(|file| format!(" at {}", publish::place(file, finding.line)));
            let place: String = place.collect();
            let (code, message) = (publish::code(&finding.code), &finding.message);
            format!("{requirement}{code}{place}: {}", publish::prose(message))
        });
        entries.collect()
    }
}
