//! What is known about each tagged test, for commands that show progress.
//!
//! [`super::verify`] gives a verdict on the whole project or none. This keeps
//! going when a report is missing or outdated, and says so for each test.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::evaluation::check_tag;
use super::fingerprint::Current;
use super::freshness::{Ran, age, read_all};
use super::matching;
use super::projects::{Exceptions, NotApplicable};
use super::report::{TagReport, TestReport};
use super::reports;
use super::retries::Flakiness;
use super::source::{Input, Source};
use crate::error::Result;
use crate::project::Project;
use crate::runners::{Registry, Status, real};
use crate::trace::{self, TestTag};

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub reports: Vec<InspectedReport>,
    pub tags: Vec<InspectedTag>,
    /// Why the reports do not belong together, if they do not.
    #[serde(skip)]
    pub mixed: Option<String>,
    /// Set when the settings limit flaky tests.
    #[serde(skip)]
    pub retries: Option<Flakiness>,
}

/// A report of a test run. Paths start at the root of the project.
#[derive(Debug, Clone, Serialize)]
pub struct InspectedReport {
    pub runner: Option<String>,
    pub results: Option<String>,
    pub root: String,
    pub state: ReportState,
    /// Why it cannot be used.
    pub reason: Option<String>,
    /// Why the run proves less than its tests say.
    #[serde(skip)]
    pub problems: Vec<String>,
    /// Why the results need not be about the present files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    /// `None` if there is no run.
    #[serde(skip)]
    ran: Option<Ran>,
}

impl InspectedReport {
    /// Why the results are too old for a file that a test relies on, if they
    /// are.
    pub fn is_older_than(&mut self, project: &Project, file: &str) -> Result<Option<String>> {
        let Some(ran) = &mut self.ran else {
            return Ok(None);
        };
        let changed = ran.change(project, &project.root().join(file), false)?;
        let results = self.results.as_deref().unwrap_or_default();
        Ok(changed.map(|changed| changed.message(&results, &file)))
    }

    /// The warning, with the name of the report.
    pub fn about_its_age(&self) -> Option<String> {
        let results = self.results.as_deref().unwrap_or("the report");
        Some(format!("{results}: {}", self.warning.as_ref()?))
    }

    /// Prepare for [`is_older_than`](Self::is_older_than) with many files.
    pub fn read(&self, project: &Project, files: &BTreeSet<String>) -> Result<()> {
        let Some(ran) = &self.ran else {
            return Ok(());
        };
        let files: Vec<PathBuf> = files.iter().map(|file| project.root().join(file)).collect();
        ran.read(project, files.iter().map(PathBuf::as_path))
    }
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
    /// The projects in which it does not have to pass, and why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_applicable: Vec<NotApplicable>,
    /// The projects that the settings demand, whatever a scenario says.
    #[serde(skip)]
    pub demanded: BTreeSet<String>,
    /// The current reports that are about it, as [`InspectedReport::results`].
    #[serde(skip)]
    pub results: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestState {
    /// Every test behind the tag passed in a current run.
    Passed,
    Failed,
    /// A test passed only when it was repeated, and the settings refuse that.
    Flaky,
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
        } else if any(Status::Failed) || any(Status::ExpectedFailure) {
            Self::Failed
        } else if tests
            .iter()
            .any(|test| test.status == Status::Flaky && !test.passed())
        {
            Self::Flaky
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
            Self::Flaky => "flaky",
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
    inspect_traced(project, runners, inputs, &evidence, None)
}

/// The same for a trace that is there already, and only for the tests in some
/// files if `only` is set.
pub(super) fn inspect_traced(
    project: &Project,
    runners: &Registry,
    inputs: &[Input],
    evidence: &trace::Evidence,
    only: Option<&BTreeSet<String>>,
) -> Result<Inspection> {
    let wanted: Option<Vec<PathBuf>> = only.map(|files| {
        let files = files.iter().map(|file| project.root().join(file));
        files.map(|file| real(&file)).collect()
    });
    let wanted = wanted.as_deref();
    let exceptions = Exceptions::load(project, inputs)?;
    let mut loaded = Vec::new();
    let mut found = Vec::new();
    let mut unusable: Vec<PathBuf> = Vec::new();
    for input in inputs {
        if !is_about(&real(&input.root), wanted) {
            continue;
        }
        match Source::load(project, runners, input, wanted) {
            Ok(sources) => loaded.extend(sources),
            Err(error) => {
                unusable.push(input.root.clone());
                found.push(InspectedReport {
                    runner: input.runner.clone(),
                    results: input.expected_results(project, runners),
                    root: project.relative(&input.root),
                    state: ReportState::Unusable,
                    reason: Some(error.to_string()),
                    problems: Vec::new(),
                    warning: None,
                    ran: None,
                });
            }
        }
    }
    let with_origin = loaded.iter().filter(|source| source.run.origin.is_some());
    let runs = with_origin.map(|source| (source.results.as_path(), &source.run));
    let mixed = reports::one_run(runs).err();
    let current = Current::new(project);
    read_all(project, &loaded, &evidence.files, &current)?;
    let mut ages = Vec::new();
    for source in &loaded {
        let mut ran = Ran::of(source, &current);
        let age = age(project, source, &loaded, &evidence.files, &mut ran)?;
        let state = match (&age.outdated, &age.unproven) {
            (_, Some(_)) => ReportState::Unusable,
            (Some(_), None) => ReportState::Outdated,
            (None, None) => ReportState::Current,
        };
        if state == ReportState::Unusable {
            unusable.push(source.root.clone());
        }
        ages.push(state);
        found.push(InspectedReport {
            runner: Some(source.producer().to_string()),
            results: Some(project.relative(&source.results)),
            root: project.relative(&source.root),
            state,
            reason: age.unproven.or(age.outdated),
            problems: source.run.problems.clone(),
            warning: age.warning,
            ran: Some(ran),
        });
    }
    let (mut old, mut current) = (Vec::new(), Vec::new());
    for (source, state) in loaded.into_iter().zip(ages) {
        match state {
            ReportState::Current => current.push(source),
            ReportState::Outdated => old.push(source),
            ReportState::Unusable => {}
        }
    }

    let retries = Flakiness::of(&current);
    let root = project.root();
    let tags = evidence.test_tags.iter();
    let tags = tags.filter(|tag| only.is_none_or(|only| only.contains(&tag.file)));
    let tags = tags.cloned();
    let tags = tags.map(|tag| {
        let mut found = inspect_tag(tag, root, &current, &old, &unusable, &exceptions);
        let file = root.join(&found.tag.file);
        let about = matching::select(&file, found.tag.line, &current).unwrap_or_default();
        let demanded = about.iter().flat_map(|(source, _)| {
            let applicable = exceptions.applicable(source, &found.tag);
            applicable.demanded
        });
        let demanded: BTreeSet<String> = demanded.collect();
        found.demanded = demanded;
        let results = about.iter().map(|(source, _)| &source.results);
        found.results = results.map(|path| project.relative(path)).collect();
        found
    });
    Ok(Inspection {
        tags: tags.collect(),
        reports: found,
        mixed: mixed.map(|error| error.to_string()),
        retries,
    })
}

/// Whether a report about the directory `root` matters.
pub(super) fn is_about(root: &Path, wanted: Option<&[PathBuf]>) -> bool {
    wanted.is_none_or(|files| files.iter().any(|file| file.starts_with(root)))
}

fn inspect_tag(
    tag: TestTag,
    root: &Path,
    current: &[Source],
    old: &[Source],
    unusable: &[PathBuf],
    exceptions: &Exceptions,
) -> InspectedTag {
    let file: PathBuf = root.join(&tag.file);
    let real_root = real(root);
    let checked = check_tag(tag.clone(), &real_root, root, current, exceptions);
    let not_run = |report: &TagReport| report.tests.iter().all(|t| t.status == Status::NotRun);
    let mut state = TestState::of(&checked.tests);
    let (mut tests, mut reason) = (checked.tests.clone(), checked.reason.clone());
    // Without a result in the current reports, another one may say why.
    if not_run(&checked) {
        let earlier = check_tag(tag.clone(), &real_root, root, old, exceptions);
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
        not_applicable: checked.not_applicable,
        demanded: BTreeSet::new(),
        results: BTreeSet::new(),
    }
}

fn old_has(old: &[Source], file: &Path) -> bool {
    old.iter().any(|source| file.starts_with(&source.root))
}
