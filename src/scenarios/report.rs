//! The scenarios of a feature, and how they are shown.

use std::collections::BTreeMap;

use serde::Serialize;

use super::review::{Review, ReviewState};
use crate::error::Outcome;
use crate::feature::FeatureReport;
use crate::output::Report;
use crate::trace::{Link, Requirement};
use crate::verify::{InspectedReport, ReportState, TestState};

#[derive(Debug, Serialize)]
pub struct ScenariosReport {
    /// Whether every scenario that applies has passed. Says nothing about
    /// reviews.
    pub ok: bool,
    pub feature: String,
    pub group: String,
    pub file: String,
    pub scenarios: Vec<Scenario>,
    /// Requirements of the feature that no scenario names.
    pub without_scenario: Vec<NamedRequirement>,
    pub reports: Vec<InspectedReport>,
    pub summary: BTreeMap<Evidence, usize>,
    /// Scenarios that apply and that a reviewer confirmed.
    pub reviewed: usize,
    /// Set if the feature has records of reviews or the project asks for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviews: Option<Reviews>,
}

/// The records of reviews, apart from the column Reviewed.
#[derive(Debug, Serialize)]
pub struct Reviews {
    pub file: String,
    /// Whether only a current review counts.
    pub required: bool,
    pub summary: BTreeMap<ReviewState, usize>,
    /// Names in reviews that fit no scenario.
    pub without_scenario: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scenario {
    /// If the table has IDs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    /// In `scenarios.md`.
    pub line: usize,
    /// What the tests show.
    pub evidence: Evidence,
    /// What the column Reviewed says: the tests check this outcome. Nobody
    /// knows which tests that were.
    pub reviewed: bool,
    pub review_note: String,
    /// The recorded review, compared with the present state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    pub requirement: Option<NamedRequirement>,
    pub contract: Option<String>,
    pub implementation: Vec<Implementation>,
    pub tests: Vec<NamedTest>,
    pub projects: Vec<ProjectResult>,
    /// Why the evidence is open or unclear.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Evidence {
    /// Every named test passed, in every named project.
    Passed,
    /// A test or its result is missing, or it did not pass.
    Open,
    /// The table does not fit the spec, or a link needs a look.
    Unclear,
    /// The author has not said whether it applies.
    Undecided,
    NotApplicable,
}

#[derive(Debug, Clone, Serialize)]
pub struct NamedRequirement {
    pub id: String,
    pub title: Option<String>,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Implementation {
    pub id: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct NamedTest {
    /// Without a revision.
    pub id: String,
    /// `None`, like the line and the state, if there is no such tag. Several
    /// tests can have the same one.
    pub file: Option<String>,
    pub line: Option<usize>,
    pub state: Option<TestState>,
    /// It was made for another revision of the requirement, so its result says
    /// nothing, and `state` is `None`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub outdated: bool,
}

impl NamedTest {
    pub(crate) fn state(&self) -> &'static str {
        match self.state {
            Some(state) => state.as_str(),
            None if self.outdated => "for another revision",
            None => "no such tag",
        }
    }
}

/// A project or browser that the scenario asks for.
#[derive(Debug, Clone, Serialize)]
pub struct ProjectResult {
    pub name: String,
    pub has_result: bool,
    pub passed: bool,
}

impl NamedRequirement {
    pub(crate) fn of(item: &Requirement) -> Self {
        Self {
            id: item.id.clone(),
            title: item.title.clone(),
            file: item.file.clone(),
            line: item.line,
        }
    }
}

impl Implementation {
    pub(super) fn of(link: &Link) -> Self {
        Self {
            id: link.id.clone(),
            file: link.file.clone(),
            line: link.line,
        }
    }
}

impl Evidence {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "tests passed",
            Self::Open => "open",
            Self::Unclear => "unclear",
            Self::Undecided => "undecided",
            Self::NotApplicable => "does not apply",
        }
    }
}

impl Reviews {
    pub(super) fn new(
        file: String,
        required: bool,
        scenarios: &[Scenario],
        without_scenario: Vec<String>,
    ) -> Self {
        let mut summary = BTreeMap::new();
        for review in scenarios.iter().filter_map(|s| s.review.as_ref()) {
            *summary.entry(review.state).or_default() += 1;
        }
        Self {
            file,
            required,
            summary,
            without_scenario,
        }
    }

    fn text(&self, feature: &str, lines: &mut Vec<String>) {
        if !self.without_scenario.is_empty() {
            lines.extend([String::new(), "Reviews without a scenario".to_string()]);
            let names = self.without_scenario.iter();
            lines.extend(names.map(|name| format!("  {name}")));
        }
        let is_done = self.summary.keys().all(|s| *s == ReviewState::Current);
        if !is_done || !self.without_scenario.is_empty() {
            lines.extend([
                String::new(),
                format!(
                    "Only a person records or renews a review: specknit scenarios approve --feature {feature} --scenario NAME"
                ),
            ]);
        }
    }
}

impl ScenariosReport {
    pub(super) fn new(
        status: FeatureReport,
        file: String,
        scenarios: Vec<Scenario>,
        without_scenario: Vec<NamedRequirement>,
        reports: Vec<InspectedReport>,
        reviews: Option<Reviews>,
    ) -> Self {
        let mut summary = BTreeMap::new();
        for scenario in &scenarios {
            *summary.entry(scenario.evidence).or_default() += 1;
        }
        let applies = |s: &&Scenario| s.evidence != Evidence::NotApplicable;
        let reviewed = scenarios.iter().filter(applies).filter(|s| s.reviewed);
        Self {
            ok: scenarios
                .iter()
                .all(|s| matches!(s.evidence, Evidence::Passed | Evidence::NotApplicable)),
            reviewed: reviewed.count(),
            feature: status.feature,
            group: status.group,
            file,
            scenarios,
            without_scenario,
            reports,
            summary,
            reviews,
        }
    }
}

impl Scenario {
    fn text(&self, lines: &mut Vec<String>) {
        let mark = match self.evidence {
            Evidence::Passed => "✔",
            Evidence::Open => "✘",
            Evidence::Unclear | Evidence::Undecided => "?",
            Evidence::NotApplicable => "-",
        };
        let kind = match self.kind.as_str() {
            "" => String::new(),
            kind => format!(" ({kind})"),
        };
        let evidence = self.evidence.as_str();
        if matches!(self.evidence, Evidence::NotApplicable | Evidence::Undecided) {
            lines.push(format!("{mark} {}{kind}: {evidence}", self.name));
            self.review_lines(lines);
            return;
        }
        let review = match (&self.review, self.reviewed) {
            (Some(review), _) => format!("review {}", review.state.as_str()),
            (None, true) => "reviewed".to_string(),
            (None, false) => "not reviewed".to_string(),
        };
        lines.push(format!("{mark} {}{kind}: {evidence}, {review}", self.name));
        if let Some(requirement) = &self.requirement {
            let title = requirement.title.as_deref().unwrap_or_default();
            let (id, file, line) = (&requirement.id, &requirement.file, requirement.line);
            lines.push(format!("    requirement  {id}  {title}  {file}:{line}"));
        }
        if let Some(contract) = &self.contract {
            lines.push(format!("    contract     {contract}"));
        }
        for code in &self.implementation {
            lines.push(format!("    code         {}:{}", code.file, code.line));
        }
        for test in &self.tests {
            let state = test.state();
            let place = match (&test.file, test.line) {
                (Some(file), Some(line)) => format!("  {file}:{line}"),
                _ => String::new(),
            };
            lines.push(format!("    test         {}{place}  {state}", test.id));
        }
        for project in &self.projects {
            let state = match (project.has_result, project.passed) {
                (false, _) => "no result",
                (_, true) => "passed",
                (_, false) => "not passed",
            };
            lines.push(format!("    project      {}  {state}", project.name));
        }
        lines.extend(self.notes.iter().map(|note| format!("    • {note}")));
        self.review_lines(lines);
    }

    fn review_lines(&self, lines: &mut Vec<String>) {
        let Some(review) = &self.review else {
            return;
        };
        let found = review.lines().into_iter();
        lines.extend(found.map(|line| format!("    • review: {line}")));
        if self.reviewed {
            let note = &self.review_note;
            lines.push(format!("    note         Reviewed: {note}"));
        }
    }
}

impl Report for ScenariosReport {
    // [impl:scenarios/fr-006#1]
    fn text(&self) -> String {
        let mut lines = vec![format!("Scenarios of {}", self.file), String::new()];
        for scenario in &self.scenarios {
            scenario.text(&mut lines);
        }
        if !self.without_scenario.is_empty() {
            lines.extend([String::new(), "Requirements without a scenario".to_string()]);
            for requirement in &self.without_scenario {
                let title = requirement.title.as_deref().unwrap_or_default();
                lines.push(format!("  {}  {title}", requirement.id));
            }
        }
        if let Some(reviews) = &self.reviews {
            reviews.text(&self.group, &mut lines);
        }
        let unusable = self
            .reports
            .iter()
            .filter(|r| r.state != ReportState::Current);
        let reasons = unusable.filter_map(|report| report.reason.as_deref()?.lines().next());
        let reasons: Vec<_> = reasons.map(|reason| format!("  • {reason}")).collect();
        if !reasons.is_empty() {
            lines.extend([String::new(), "Reports that do not count".to_string()]);
            lines.extend(reasons);
        }
        let count = |evidence| self.summary.get(&evidence).copied().unwrap_or_default();
        let applicable = self.scenarios.len() - count(Evidence::NotApplicable);
        lines.extend([
            String::new(),
            "Summary".to_string(),
            format!("  scenarios     {applicable}"),
            format!("  tests passed  {}", count(Evidence::Passed)),
            format!("  open          {}", count(Evidence::Open)),
            format!("  unclear       {}", count(Evidence::Unclear)),
            format!("  undecided     {}", count(Evidence::Undecided)),
            format!("  reviewed      {}", self.reviewed),
        ]);
        for (state, number) in self.reviews.iter().flat_map(|reviews| &reviews.summary) {
            lines.push(format!("  review {:<13} {number}", state.as_str()));
        }
        lines.extend([
            String::new(),
            if self.ok { "ok" } else { "not ok" }.to_string(),
        ]);
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
