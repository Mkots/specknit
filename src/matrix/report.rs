//! The matrix, and how it is shown.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::error::Outcome;
use crate::gate::{Known, Proof, Proven};
use crate::output::Report;
use crate::publish::{self, Publish};
use crate::trace::{Edge, Link, Resolution};
use crate::verify::{InspectedReport, ReportState, TestState};

/// The outcome is always clean: `trace` and `verify` give the verdict.
#[derive(Debug, Serialize)]
pub struct MatrixReport {
    /// The ID group, if the matrix is limited to one feature.
    pub feature: Option<String>,
    pub rows: Vec<Row>,
    pub summary: Summary,
    /// The test results that were looked at.
    pub reports: Vec<InspectedReport>,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub requirements: usize,
    pub without_gaps: usize,
    pub gaps: BTreeMap<Gap, usize>,
    pub evidence: Proven,
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub id: String,
    pub title: Option<String>,
    pub revision: String,
    pub file: String,
    pub line: usize,
    /// flashtrace's word for it.
    pub status: &'static str,
    pub design: Column,
    pub design_items: Vec<Edge>,
    pub implementation: Column,
    pub code: Vec<Code>,
    /// Whether there are tests, whatever their results.
    pub tests: Column,
    pub tagged_tests: Vec<TaggedTest>,
    pub results: Results,
    /// References for which there is nothing.
    pub missing: Vec<String>,
    pub dependencies: Vec<Edge>,
    /// Set if approvals are enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval: Option<Approval>,
    /// What the gate knows about it. `None` if it evaluated nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Known>,
    /// Everything that is not as it should be, so that nothing hides another.
    pub gaps: Vec<Gap>,
}

/// The links of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Column {
    Linked,
    /// Something was made for another revision.
    Outdated,
    Missing,
    NotNeeded,
}

/// The least favourable result of the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Results {
    Passed,
    Failed,
    Skipped,
    /// The sources are newer than the results.
    Outdated,
    /// There are none, or they cannot be matched to the tests.
    Unavailable,
    /// There is no test that could have a result.
    NoTest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gap {
    MissingDesign,
    OutdatedDesign,
    MissingImplementation,
    OutdatedImplementation,
    MissingTest,
    OutdatedTest,
    FailedTest,
    SkippedTest,
    OutdatedResult,
    UnavailableResult,
    /// A reference to another requirement leads to nothing or to another
    /// revision.
    BrokenDependency,
    /// Another requirement matches, but its own coverage has gaps.
    IncompleteDependency,
    /// Any other defect that `specknit trace` has for the requirement.
    TraceDefect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Code {
    pub id: String,
    pub file: String,
    pub line: usize,
    pub outdated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaggedTest {
    #[serde(flatten)]
    pub code: Code,
    pub result: TestState,
    pub reason: Option<String>,
}

/// Of the document with the requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Approval {
    Approved { signer: String },
    NotApproved { reason: String },
    NotProtected,
}

impl Code {
    pub(super) fn new(link: &Link) -> Self {
        Self {
            id: link.id.clone(),
            file: link.file.clone(),
            line: link.line,
            outdated: link.outdated,
        }
    }
}

impl Column {
    /// `is_open` means that it is not known whether more is needed.
    pub(super) fn of(
        missing: &[String],
        mut outdated: impl ExactSizeIterator<Item = bool>,
        is_open: bool,
    ) -> Self {
        let is_empty = outdated.len() == 0;
        if !missing.is_empty() || (is_empty && is_open) {
            Self::Missing
        } else if is_empty {
            Self::NotNeeded
        } else if outdated.any(|outdated| outdated) {
            Self::Outdated
        } else {
            Self::Linked
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Linked => "linked",
            Self::Outdated => "outdated",
            Self::Missing => "missing",
            Self::NotNeeded => "-",
        }
    }
}

impl Results {
    // [impl:matrix/fr-003#1]
    pub(super) fn of(states: impl Iterator<Item = TestState>) -> Self {
        let results = states.map(|state| match state {
            TestState::Failed | TestState::Flaky => Self::Failed,
            TestState::NoResult | TestState::Unresolved => Self::Unavailable,
            TestState::Outdated => Self::Outdated,
            TestState::Skipped => Self::Skipped,
            TestState::Passed => Self::Passed,
        });
        let severity = |result: &Self| match result {
            Self::NoTest | Self::Passed => 0,
            Self::Skipped => 1,
            Self::Outdated => 2,
            Self::Unavailable => 3,
            Self::Failed => 4,
        };
        results.max_by_key(severity).unwrap_or(Self::NoTest)
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Outdated => "outdated",
            Self::Unavailable => "unavailable",
            Self::NoTest => "-",
        }
    }
}

impl Gap {
    pub fn label(self) -> &'static str {
        match self {
            Self::MissingDesign => "missing design",
            Self::OutdatedDesign => "outdated design",
            Self::MissingImplementation => "missing implementation",
            Self::OutdatedImplementation => "outdated implementation",
            Self::MissingTest => "missing test",
            Self::OutdatedTest => "outdated test",
            Self::FailedTest => "failed test",
            Self::SkippedTest => "skipped test",
            Self::OutdatedResult => "outdated result",
            Self::UnavailableResult => "unavailable result",
            Self::BrokenDependency => "broken dependency",
            Self::IncompleteDependency => "incomplete dependency",
            Self::TraceDefect => "trace defect",
        }
    }
}

impl Approval {
    fn text(&self) -> String {
        match self {
            Self::Approved { signer } => format!("approved by {signer}"),
            Self::NotApproved { reason } => format!("not approved: {reason}"),
            Self::NotProtected => "not protected".to_string(),
        }
    }
}

impl Row {
    pub(super) fn find_gaps(&self) -> Vec<Gap> {
        let mut gaps = Vec::new();
        // A column shows only the worst state, and both can occur.
        let mut design = self.design_items.iter();
        let design = design.any(|edge| edge.resolution == Resolution::RevisionMismatch);
        let code = self.code.iter().any(|code| code.outdated);
        let tests = self.tagged_tests.iter().any(|test| test.code.outdated);
        for (is_found, gap) in [
            (self.design == Column::Missing, Gap::MissingDesign),
            (design, Gap::OutdatedDesign),
            (
                self.implementation == Column::Missing,
                Gap::MissingImplementation,
            ),
            (code, Gap::OutdatedImplementation),
            (self.tests == Column::Missing, Gap::MissingTest),
            (tests, Gap::OutdatedTest),
        ] {
            if is_found {
                gaps.push(gap);
            }
        }
        // Each one that occurs, because the worst one is shown already.
        let has = |state| self.tagged_tests.iter().any(|test| test.result == state);
        for (states, gap) in [
            (&[TestState::Failed, TestState::Flaky][..], Gap::FailedTest),
            (&[TestState::Skipped], Gap::SkippedTest),
            (&[TestState::Outdated], Gap::OutdatedResult),
            (
                &[TestState::NoResult, TestState::Unresolved],
                Gap::UnavailableResult,
            ),
        ] {
            if states.iter().any(|state| has(*state)) {
                gaps.push(gap);
            }
        }
        let mut edges = self.dependencies.iter();
        if edges.any(|edge| edge.resolution != Resolution::Matched) {
            gaps.push(Gap::BrokenDependency);
        }
        let incomplete = |edge: &Edge| edge.to.as_ref().is_some_and(|to| !to.deep_covered);
        let mut edges = self.dependencies.iter();
        if edges.any(|edge| edge.resolution == Resolution::Matched && incomplete(edge)) {
            gaps.push(Gap::IncompleteDependency);
        }
        // A duplicate ID, for example, or a defect of the design.
        let explained = |gap: &Gap| {
            !matches!(
                gap,
                Gap::FailedTest
                    | Gap::SkippedTest
                    | Gap::OutdatedResult
                    | Gap::UnavailableResult
                    | Gap::IncompleteDependency
            )
        };
        if self.status == "defective" && !gaps.iter().any(explained) {
            gaps.push(Gap::TraceDefect);
        }
        gaps
    }
}

impl MatrixReport {
    pub(super) fn new(
        feature: Option<String>,
        rows: Vec<Row>,
        reports: Vec<InspectedReport>,
    ) -> Self {
        let mut gaps = BTreeMap::new();
        for gap in rows.iter().flat_map(|row| &row.gaps) {
            *gaps.entry(*gap).or_default() += 1;
        }
        Self {
            summary: Summary {
                requirements: rows.len(),
                without_gaps: rows.iter().filter(|row| row.gaps.is_empty()).count(),
                gaps,
                evidence: Proven::count(rows.iter().filter_map(|row| row.evidence.as_ref())),
            },
            feature,
            rows,
            reports,
        }
    }
}

fn padded(rows: &[Vec<String>]) -> Vec<String> {
    let columns = rows.first().map_or(0, Vec::len);
    let width = |column: usize| {
        let cells = rows.iter().map(|row| row[column].chars().count());
        cells.max().unwrap_or_default()
    };
    let widths: Vec<usize> = (0..columns).map(width).collect();
    let line = |row: &Vec<String>| {
        let cells = row.iter().zip(&widths);
        let cells = cells.map(|(cell, width)| format!("{cell:<width$}"));
        let line = cells.collect::<Vec<_>>().join("  ");
        line.trim_end().to_string()
    };
    rows.iter().map(line).collect()
}

impl Report for MatrixReport {
    // [impl:matrix/fr-005#1]
    fn text(&self) -> String {
        let mut lines = Vec::new();
        if let Some(feature) = &self.feature {
            lines.extend([format!("Feature {feature}"), String::new()]);
        }
        let proof = |proof: Option<Proof>| proof.unwrap_or(Proof::Unknown).as_str().to_string();
        let head = [
            "Requirement",
            "Design",
            "Code",
            "Tests",
            "Results",
            "Executed",
            "Reviewed",
            "Gaps",
        ];
        let mut table = vec![head.map(str::to_string).to_vec()];
        table.extend(self.rows.iter().map(|row| {
            let gaps: Vec<_> = row.gaps.iter().map(|gap| gap.label()).collect();
            vec![
                row.id.clone(),
                row.design.as_str().to_string(),
                row.implementation.as_str().to_string(),
                row.tests.as_str().to_string(),
                row.results.as_str().to_string(),
                proof(row.evidence.map(|evidence| evidence.executed)),
                proof(row.evidence.map(|evidence| evidence.reviewed)),
                gaps.join(", "),
            ]
        }));
        lines.extend(padded(&table));
        lines.push(String::new());
        let mut approvals = vec![];
        for row in &self.rows {
            if let Some(approval) = &row.approval {
                let line = format!("  {}  {}", row.file, approval.text());
                if !approvals.contains(&line) {
                    approvals.push(line);
                }
            }
        }
        if !approvals.is_empty() {
            lines.push("Approvals".to_string());
            lines.extend(approvals);
            lines.push(String::new());
        }
        let reports = self.reports.iter();
        let reports = reports.filter(|report| report.state != ReportState::Current);
        let reasons = reports.filter_map(|report| report.reason.as_deref()?.lines().next());
        let reasons: Vec<_> = reasons.map(|reason| format!("  • {reason}")).collect();
        if !reasons.is_empty() {
            lines.push("Reports that do not count".to_string());
            lines.extend(reasons);
            lines.push(String::new());
        }
        let Summary {
            requirements,
            without_gaps,
            ..
        } = self.summary;
        lines.push(format!("{without_gaps} of {requirements} without gaps."));
        lines.push(
            "This is no verdict; `specknit trace` and `specknit verify` give it.".to_string(),
        );
        lines.join("\n")
    }
}

impl Publish for MatrixReport {
    const COMMAND: &'static str = "matrix";
    const TEMPLATE: &'static str = include_str!("../../assets/reports/matrix.html");

    fn outcome(&self) -> Outcome {
        Outcome::Clean
    }

    fn feature(&self) -> Option<&str> {
        self.feature.as_deref()
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let summary = &self.summary;
        let mut counts = vec![
            ("requirements", summary.requirements),
            ("without gaps", summary.without_gaps),
        ];
        counts.extend(
            summary
                .gaps
                .iter()
                .map(|(gap, count)| (gap.label(), *count)),
        );
        counts
    }

    fn entries(&self) -> Vec<String> {
        let rows = self.rows.iter().filter(|row| !row.gaps.is_empty());
        let rows = rows.map(|row| {
            let gaps = row.gaps.iter().map(|gap| gap.label().to_string());
            format!(
                "{} at {}: {}",
                publish::code(&row.id),
                publish::place(&row.file, Some(row.line)),
                publish::enumerate(gaps.collect())
            )
        });
        rows.collect()
    }
}
