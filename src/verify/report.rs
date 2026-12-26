//! The verdict of `specknit verify`, and how it is shown.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::execution::Execution;
use super::freshness::Age;
use super::projects::NotApplicable;
use super::retries::Flakiness;
use super::source::Source;
use crate::approval;
use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::Outcome;
use crate::output::Report;
use crate::publish::{self, Publish};
use crate::runners::{Place, Status};
use crate::trace::TestTag;

#[derive(Debug, Serialize)]
pub struct VerifyReport {
    pub ok: bool,
    /// The report, if there is only one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub results: Option<PathBuf>,
    pub sources: Vec<SourceReport>,
    pub tags: Vec<TagReport>,
    pub summary: Summary,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codeowners: Option<codeowners::Source>,
    /// Set when approvals are enforced or were asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approvals: Option<approval::Report>,
    /// Set when there is evidence of what the tests executed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution: Option<Execution>,
    /// Set when the settings limit flaky tests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retries: Option<Flakiness>,
}

/// A report that the tags were checked against.
#[derive(Debug, Serialize)]
pub struct SourceReport {
    /// The one that ran the tests.
    pub runner: String,
    pub results: PathBuf,
    pub root: PathBuf,
    pub started: String,
    /// What was run, if the report says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Why the run proves less than its tests say.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// Why the results need not be about the present files. No defect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub tags: usize,
    pub verified: usize,
    /// Defective items and problems that `specknit trace` reports.
    pub trace_defects: usize,
    /// The tests behind the tags, each counted once.
    pub tests: TestCounts,
}

/// How tests ended.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct TestCounts {
    pub passed: usize,
    /// Passed when they were repeated.
    pub flaky: usize,
    pub failed: usize,
    /// Failed as they were expected to.
    pub expected_failure: usize,
    pub skipped: usize,
    pub not_run: usize,
}

impl TestCounts {
    // [impl:verify/fr-014#1]
    /// A test can be behind several tags.
    pub fn of<'a>(tests: impl Iterator<Item = &'a TestReport>) -> Self {
        let mut counts = Self::default();
        let mut known = HashSet::new();
        for test in tests {
            let place = (&test.suite, test.place, &test.name, &test.context);
            if !known.insert((place, test.status)) {
                continue;
            }
            *match test.status {
                Status::Passed => &mut counts.passed,
                Status::Flaky => &mut counts.flaky,
                Status::Failed => &mut counts.failed,
                Status::ExpectedFailure => &mut counts.expected_failure,
                Status::Skipped => &mut counts.skipped,
                Status::NotRun => &mut counts.not_run,
            } += 1;
        }
        counts
    }
}

#[derive(Debug, Serialize)]
pub struct TagReport {
    #[serde(flatten)]
    pub tag: TestTag,
    pub verified: bool,
    pub tests: Vec<TestReport>,
    /// Why no test belongs to the tag, or why its result is outdated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The projects in which it does not have to pass, and why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_applicable: Vec<NotApplicable>,
    // [impl:verify/fr-016#1]
    /// Why it is not known what the tests rely on, so that a change of it can go
    /// unnoticed. No defect.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown_inputs: Vec<String>,
    /// Who owns the source file of an unverified tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ownership: Option<Ownership>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestReport {
    pub suite: String,
    pub name: String,
    /// The project or browser, if the runner names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Where it is declared, if the report says so. It tells tests with the
    /// same name apart.
    #[serde(skip)]
    pub place: Option<Place>,
    pub status: Status,
    /// Whether it counts as passed if it is flaky.
    #[serde(skip)]
    pub accepts_flaky: bool,
    /// The attempt that passed, if the runner tells attempts apart.
    #[serde(skip)]
    pub attempt: Option<Attempt>,
}

/// Identifies one execution of a test, in the runner's own terms.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Attempt {
    /// `None` if the report does not name the run.
    pub run: Option<String>,
    pub binary: String,
    pub test: String,
    /// From 1.
    pub number: usize,
}

impl SourceReport {
    fn new(source: &Source, age: Age) -> Self {
        Self {
            runner: source.producer().to_string(),
            results: source.results.clone(),
            root: source.root.clone(),
            started: source.run.started.to_string(),
            source: source
                .run
                .origin
                .as_ref()
                .map(|origin| origin.source.clone()),
            problems: source.run.problems.clone(),
            warning: age.warning,
        }
    }
}

impl VerifyReport {
    /// The verdict on the tags, together with the defects of the trace.
    pub(super) fn new(
        sources: &[Source],
        ages: Vec<Age>,
        tags: Vec<TagReport>,
        trace_defects: usize,
    ) -> Self {
        let summary = Summary {
            tags: tags.len(),
            verified: tags.iter().filter(|tag| tag.verified).count(),
            trace_defects,
            tests: TestCounts::of(tags.iter().flat_map(|tag| &tag.tests)),
        };
        let retries = Flakiness::of(sources);
        Self {
            // [impl:verify/fr-002#1]
            ok: summary.verified == summary.tags
                && summary.trace_defects == 0
                && retries.as_ref().is_none_or(|retries| retries.ok)
                && sources.iter().all(|source| source.run.problems.is_empty()),
            results: match sources {
                [source] => Some(source.results.clone()),
                _ => None,
            },
            sources: sources
                .iter()
                .zip(ages)
                .map(|(source, age)| SourceReport::new(source, age))
                .collect(),
            tags,
            summary,
            codeowners: None,
            approvals: None,
            execution: None,
            retries,
        }
    }

    /// What is wrong with the runs, each with its report.
    fn run_problems(&self) -> impl Iterator<Item = String> {
        self.sources.iter().flat_map(|source| {
            let name = source.source.as_deref().unwrap_or(&source.runner);
            let place = source.results.display();
            let problems = source.problems.iter();
            problems.map(move |problem| format!("{name}: {problem} ({place})"))
        })
    }

    /// How many verified tags have tests of which nobody knows all that they rely
    /// on. The JSON has every reason.
    fn unknown_inputs(&self) -> Option<String> {
        let verified = self.tags.iter().filter(|report| report.verified);
        let mut reasons = verified.filter_map(|report| report.unknown_inputs.first());
        let first = reasons.next()?;
        let count = reasons.count() + 1;
        Some(format!(
            "⚠ inputs  it is not known what the tests of {count} of the tags rely on, so a change \
             there goes unnoticed; `scenarios.inputs` can name it. The first: {first}"
        ))
    }

    /// Missing approvals count as defects.
    pub fn with_approvals(mut self, approvals: Option<approval::Report>) -> Self {
        self.ok &= approvals.as_ref().is_none_or(|approvals| approvals.ok);
        self.approvals = approvals;
        self
    }

    // [impl:execution/fr-006#1]
    /// Gaps only count as defects if there is a minimum.
    pub fn with_execution(mut self, execution: Option<Execution>) -> Self {
        self.ok &= execution.as_ref().is_none_or(|execution| execution.ok);
        self.execution = execution;
        self
    }

    // [impl:codeowners/fr-007#1]
    /// Add the owners of each unverified tag, whose file is relative to `cwd`.
    pub fn with_owners(mut self, cwd: &Path, owners: Option<&Codeowners>) -> Self {
        for report in self.tags.iter_mut().filter(|tag| !tag.verified) {
            report.ownership = owners.and_then(|owners| owners.of(cwd, &report.tag.file));
        }
        self.codeowners = owners.map(|owners| owners.source.clone());
        self
    }
}

impl TestReport {
    pub fn passed(&self) -> bool {
        // [impl:verify/fr-011#1]
        self.status == Status::Passed || (self.status == Status::Flaky && self.accepts_flaky)
    }

    fn status(&self) -> &'static str {
        match self.status {
            Status::Flaky if !self.accepts_flaky => {
                "flaky, passed only when repeated, which `verify.retries` refuses"
            }
            status => Self::describe(status),
        }
    }

    pub(super) fn describe(status: Status) -> &'static str {
        match status {
            Status::Passed => "passed",
            Status::Flaky => "flaky, passed when repeated",
            Status::Failed => "failed",
            Status::ExpectedFailure => "failed as expected, which verifies nothing",
            Status::Skipped => "skipped",
            Status::NotRun => "did not run",
        }
    }

    /// Suite, name and context.
    fn title(&self) -> String {
        let context = self.context.as_ref();
        let context = context.map_or(String::new(), |context| format!(" [{context}]"));
        format!("{} {}{context}", self.suite, self.name)
    }

    pub(crate) fn line(&self) -> String {
        format!("{}: {}", self.title(), self.status())
    }
}

impl Report for VerifyReport {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for report in &self.tags {
            let shown: Vec<String> = report
                .tests
                .iter()
                .filter(|test| test.status != Status::Passed)
                .map(|test| format!("    • {}", test.line()))
                .collect();
            if report.verified && shown.is_empty() && report.not_applicable.is_empty() {
                continue;
            }
            let tag = &report.tag;
            let mark = match report.verified {
                false => "✘",
                true if shown.is_empty() => "✔",
                true => "⚠",
            };
            lines.push(format!("{mark} {}  {}:{}", tag.id, tag.file, tag.line));
            for id in &tag.wanted_by {
                lines.push(format!("    needed by {id}"));
            }
            if let Some(reason) = &report.reason {
                lines.push(format!("    • {reason}"));
            }
            lines.extend(shown);
            let left_out = report.not_applicable.iter();
            lines.extend(left_out.map(|item| format!("    • {}", item.line())));
            lines.push(String::new());
        }
        let problems: Vec<String> = self.run_problems().collect();
        if !problems.is_empty() {
            lines.extend(problems.iter().map(|problem| format!("✘ run  {problem}")));
            lines.push(String::new());
        }
        if let Some((_, problem)) = self.retries.as_ref().and_then(Flakiness::problem) {
            lines.extend([format!("✘ retries  {problem}"), String::new()]);
        }
        let warnings = self.sources.iter().filter_map(|source| {
            let name = source.source.as_deref().unwrap_or(&source.runner);
            Some(format!("⚠ run  {name}: {}", source.warning.as_ref()?))
        });
        let warnings: Vec<String> = warnings.chain(self.unknown_inputs()).collect();
        if !warnings.is_empty() {
            lines.extend(warnings);
            lines.push(String::new());
        }
        if let Some(approvals) = &self.approvals {
            for problem in &approvals.problems {
                lines.push(format!("✘ approval  {}", problem.line()));
            }
            if !approvals.ok {
                lines.push(String::new());
            }
        }
        if let Some(execution) = &self.execution {
            lines.extend(execution.lines());
        }
        let Summary {
            tags,
            verified,
            trace_defects,
            ..
        } = self.summary;
        lines.push("Summary".to_string());
        lines.push(format!("  test tags   {tags}"));
        lines.push(format!("  verified    {verified}"));
        lines.push(format!("  unverified  {}", tags - verified));
        if trace_defects > 0 {
            lines.push(format!(
                "  trace       {trace_defects} defects; run `specknit trace` to see them"
            ));
        }
        if let Some(approvals) = &self.approvals {
            lines.push(format!("  approvals   {}", approvals.summary()));
        }
        if let Some(retries) = &self.retries {
            lines.push(format!("  retries     {}", retries.share()));
        }
        if let Some(execution) = &self.execution {
            lines.push(format!("  execution   {}", execution.share()));
        }
        lines.push(String::new());
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

impl Publish for VerifyReport {
    const COMMAND: &'static str = "verify";
    const TEMPLATE: &'static str = include_str!("../../assets/reports/verify.html");

    fn outcome(&self) -> Outcome {
        Report::outcome(self)
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let tests = self.tags.iter().flat_map(|tag| &tag.tests);
        let mut counts = vec![
            ("test tags", self.summary.tags),
            ("verified", self.summary.verified),
            ("unverified", self.summary.tags - self.summary.verified),
            (
                "flaky tests",
                tests.filter(|test| test.status == Status::Flaky).count(),
            ),
            ("trace defects", self.summary.trace_defects),
        ];
        if let Some(approvals) = &self.approvals {
            counts.push(("approved files", approvals.approved.len()));
            counts.push(("approval problems", approvals.problems.len()));
        }
        if let Some(execution) = &self.execution {
            counts.push(("executed", execution.summary.hits));
            counts.push(("not executed", execution.summary.misses));
            counts.push(("execution unknown", execution.summary.unknown));
        }
        counts
    }

    fn entries(&self) -> Vec<String> {
        let trace = (self.summary.trace_defects > 0)
            .then(|| "The trace has defects. Run `specknit trace` to see them.".to_string());
        let retries = self.retries.as_ref().and_then(Flakiness::problem);
        let retries = retries.map(|(_, problem)| publish::prose(&problem));
        let unverified = self.tags.iter().filter(|tag| !tag.verified);
        let approvals = self.approvals.iter();
        let approvals = approvals.flat_map(|approvals| &approvals.problems);
        let execution = self.execution.iter().filter(|execution| !execution.ok);
        let execution = execution.map(|execution| {
            let share = publish::prose(&execution.share());
            format!("Too few tests executed the code that is linked to their requirement: {share}")
        });
        approvals
            .map(approval::Problem::entry)
            .chain(self.run_problems().map(|problem| publish::prose(&problem)))
            .chain(retries)
            .chain(trace)
            .chain(execution)
            .chain(unverified.map(TagReport::entry))
            .collect()
    }
}

impl TagReport {
    /// The tag and why it is not verified, for the run summary.
    fn entry(&self) -> String {
        let tag = &self.tag;
        let wanted_by = match tag.wanted_by.as_slice() {
            [] => String::new(),
            ids => {
                let ids = ids.iter().map(|id| publish::code(id)).collect();
                format!(", needed by {}", publish::enumerate(ids))
            }
        };
        let tests = self.tests.iter().filter(|test| !test.passed());
        let tests = tests.map(|test| {
            let name = publish::code(&test.title());
            format!("{name} {}", test.status())
        });
        let reason = self.reason.iter().map(|reason| publish::prose(reason));
        format!(
            "{} at {}{wanted_by}: {}",
            publish::code(&tag.id),
            publish::place(&tag.file, Some(tag.line)),
            publish::enumerate(reason.chain(tests).collect())
        )
    }
}
