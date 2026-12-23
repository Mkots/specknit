//! What is known about each tagged test, for commands that show progress.
//!
//! [`super::verify`] gives a verdict on the whole project or none. This keeps
//! going when a report is missing or outdated, and says so for each test.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::evaluation::check_tag;
use super::freshness::outdated;
use super::report::{TagReport, TestReport};
use super::source::{Input, Source};
use crate::error::Result;
use crate::project::Project;
use crate::runners::{Registry, Status, real};
use crate::trace::{self, TestTag};

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub reports: Vec<InspectedReport>,
    pub tags: Vec<InspectedTag>,
}

/// A report of a test run. Paths start at the root of the project.
#[derive(Debug, Serialize)]
pub struct InspectedReport {
    pub runner: Option<String>,
    pub results: Option<String>,
    pub root: String,
    pub state: ReportState,
    /// Why it cannot be used.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReportState {
    Current,
    Outdated,
    /// Missing or unreadable.
    Unusable,
}

#[derive(Debug, Serialize)]
pub struct InspectedTag {
    #[serde(flatten)]
    pub tag: TestTag,
    pub state: TestState,
    pub tests: Vec<TestReport>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestState {
    /// Every test behind the tag passed in a current run.
    Passed,
    Failed,
    Skipped,
    /// There are results, but the sources are newer.
    Outdated,
    NoResult,
    /// The tag cannot be linked to a test.
    Unresolved,
}

impl TestState {
    /// The state of a tag with these tests.
    pub fn of(tests: &[TestReport]) -> Self {
        let any = |status: Status| tests.iter().any(|test| test.status == status);
        if tests.is_empty() {
            Self::Unresolved
        } else if any(Status::Failed) {
            Self::Failed
        } else if any(Status::Skipped) {
            Self::Skipped
        } else if any(Status::NotRun) {
            Self::NoResult
        } else {
            Self::Passed
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Outdated => "outdated",
            Self::NoResult => "no result",
            Self::Unresolved => "unresolved",
        }
    }
}

// [impl:test-plan/fr-005#1]
/// Look at the results that `inputs` name. An error means that the project
/// cannot be traced or that the age of a file is unknown.
pub fn inspect(project: &Project, runners: &Registry, inputs: &[Input]) -> Result<Inspection> {
    let evidence = trace::evidence(project, project.root())?;
    let mut loaded = Vec::new();
    let mut reports = Vec::new();
    for input in inputs {
        let (state, reason) = match Source::load(project, runners, input) {
            Ok(source) => {
                loaded.push(source);
                (ReportState::Current, None)
            }
            Err(error) => (ReportState::Unusable, Some(error.to_string())),
        };
        let results = input.results.as_ref();
        reports.push(InspectedReport {
            runner: input.runner.clone(),
            results: results.map(|path| project.relative(path)),
            root: project.relative(&input.root),
            state,
            reason,
        });
    }
    let mut ages = Vec::new();
    let usable = reports.iter_mut();
    let usable = usable.filter(|report| report.state == ReportState::Current);
    for (report, source) in usable.zip(&loaded) {
        report.reason = outdated(project, source, &loaded, &evidence.files)?;
        ages.push(report.reason.is_some());
        if report.reason.is_some() {
            report.state = ReportState::Outdated;
        }
    }
    let mut ages = ages.into_iter();
    let (old, current): (Vec<_>, Vec<_>) =
        loaded.into_iter().partition(|_| ages.next() == Some(true));

    let unusable: Vec<&Path> = inputs
        .iter()
        .zip(&reports)
        .filter(|(_, report)| report.state == ReportState::Unusable)
        .map(|(input, _)| input.root.as_path())
        .collect();
    let root = project.root();
    let tags = evidence.test_tags.into_iter();
    let tags = tags.map(|tag| inspect_tag(tag, root, &current, &old, &unusable));
    Ok(Inspection {
        tags: tags.collect(),
        reports,
    })
}

fn inspect_tag(
    tag: TestTag,
    root: &Path,
    current: &[Source],
    old: &[Source],
    unusable: &[&Path],
) -> InspectedTag {
    let file: PathBuf = root.join(&tag.file);
    let real_root = real(root);
    let checked = check_tag(tag.clone(), &real_root, root, current);
    let not_run = |report: &TagReport| report.tests.iter().all(|t| t.status == Status::NotRun);
    let mut state = TestState::of(&checked.tests);
    let (mut tests, mut reason) = (checked.tests.clone(), checked.reason.clone());
    // Without a result in the current reports, another one may say why.
    if not_run(&checked) {
        let earlier = check_tag(tag.clone(), &real_root, root, old);
        if !not_run(&earlier) {
            state = TestState::Outdated;
            tests = earlier.tests;
            reason = None;
        } else if unusable.iter().any(|dir| file.starts_with(dir)) || old_has(old, &file) {
            state = TestState::NoResult;
            reason = None;
        }
    }
    InspectedTag {
        tag,
        state,
        tests,
        reason,
    }
}

fn old_has(old: &[Source], file: &Path) -> bool {
    old.iter().any(|source| file.starts_with(&source.root))
}
