//! What is known about each tagged test, for commands that show progress.
//!
//! [`super::verify`] gives a verdict on the whole project or none. This keeps
//! going when a report is missing or outdated, and says so for each test.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::evaluation::check_tag;
use super::fingerprint::Current;
use super::freshness::{Checked, Ran};
use super::matching::{Selected, Sources};
use super::projects::{Exceptions, NotApplicable};
use super::report::{TagReport, TestReport};
use super::reports::{Reports, one_run};
use super::retries::Flakiness;
use super::source::{Input, Source};
use crate::error::Result;
use crate::project::Project;
use crate::runners::{Registry, Status, real};
use crate::trace::{self, Link, TestTag};

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub reports: Vec<InspectedReport>,
    pub tags: Vec<InspectedTag>,
    /// Why the reports do not belong together, if they do not.
    #[serde(skip)]
    pub mixed: Option<String>,
    /// The places in `tags`, by ID without a revision.
    #[serde(skip)]
    by_key: HashMap<String, Vec<usize>>,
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
}

impl Inspection {
    // [impl:scale/fr-007#1]
    /// Every tag with this ID, in whatever revision.
    pub fn with_key(&self, key: &str) -> impl Iterator<Item = &InspectedTag> {
        let places = self.by_key.get(key).into_iter().flatten();
        places.map(|&at| &self.tags[at])
    }

    /// What is known about the tag of a link. The same tag twice in a line means
    /// the same tests.
    pub fn of_link(&self, link: &Link) -> Option<&InspectedTag> {
        self.with_key(link.key()).find(|found| {
            let tag = &found.tag;
            (tag.id.as_str(), tag.file.as_str(), tag.line) == link.place()
        })
    }

    /// Prepare for [`InspectedReport::is_older_than`] with many files.
    pub fn read(&self, project: &Project, files: &BTreeSet<String>) -> Result<()> {
        // They all read through the same memory.
        let runs = self.reports.iter().filter_map(|report| report.ran.as_ref());
        let Some(ran) = runs.into_iter().find(|ran| ran.is_known()) else {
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
    let mut reports = Reports::new(project, wanted);
    let mut loaded = Vec::new();
    let mut found = Vec::new();
    let mut unusable: Vec<PathBuf> = Vec::new();
    for input in inputs {
        if !is_about(&real(&input.root), wanted) {
            continue;
        }
        match Source::load(project, runners, input, &mut reports) {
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
    drop(reports);
    let with_origin = loaded.iter().filter(|source| source.run.origin.is_some());
    let runs = with_origin.map(|source| (source.results.as_path(), &*source.run));
    let mixed = one_run(runs).err();
    let current = Current::new(project);
    let checked = Checked::new(project, &loaded, &evidence.files);
    checked.read(&current)?;
    let mut ages = Vec::new();
    for source in &loaded {
        let mut ran = Ran::of(source, &current);
        let age = checked.age(source, &mut ran)?;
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
    let evaluation = Evaluation {
        project,
        root: real(project.root()),
        current: Sources::new(&current),
        old: Sources::new(&old),
        old_roots: old.iter().map(|source| source.root.as_path()).collect(),
        unusable,
        exceptions,
    };
    let tags = evidence.test_tags.iter();
    let tags = tags.filter(|tag| only.is_none_or(|only| only.contains(&tag.file)));
    let tags = tags.map(|tag| evaluation.inspect(tag));
    let tags: Vec<InspectedTag> = tags.collect();
    let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
    for (at, found) in tags.iter().enumerate() {
        if let Some((key, _)) = found.tag.id.split_once('#') {
            by_key.entry(key.to_string()).or_default().push(at);
        }
    }
    Ok(Inspection {
        tags,
        by_key,
        reports: found,
        mixed: mixed.map(|error| error.to_string()),
        retries,
    })
}

/// Whether a report about the directory `root` matters.
pub(super) fn is_about(root: &Path, wanted: Option<&[PathBuf]>) -> bool {
    wanted.is_none_or(|files| files.iter().any(|file| file.starts_with(root)))
}

/// What the tests behind tags are held against.
struct Evaluation<'a> {
    project: &'a Project,
    /// The root of the project, see [`real`].
    root: PathBuf,
    current: Sources<'a>,
    old: Sources<'a>,
    old_roots: BTreeSet<&'a Path>,
    unusable: Vec<PathBuf>,
    exceptions: Exceptions,
}

impl Evaluation<'_> {
    fn inspect(&self, tag: &TestTag) -> InspectedTag {
        let file: PathBuf = self.project.root().join(&tag.file);
        let selected = self.current.select(&file, tag.line);
        let about = selected.iter().flatten();
        let results = about.map(|(source, _)| self.project.relative(&source.results));
        let results = results.collect();
        let demanded = selected.iter().flatten();
        let demanded = demanded.flat_map(|(source, _)| {
            let applicable = self.exceptions.applicable(source, tag);
            applicable.demanded
        });
        let demanded = demanded.collect();
        let check = |selected: std::result::Result<Vec<Selected>, String>| {
            check_tag(
                tag.clone(),
                &self.root,
                selected.as_deref().map_err(Clone::clone),
                &self.exceptions,
            )
        };
        let checked = check(selected);
        let not_run = |report: &TagReport| report.tests.iter().all(|t| t.status == Status::NotRun);
        let is_not_run = not_run(&checked);
        let mut state = TestState::of(&checked.tests);
        let (mut tests, mut reason) = (checked.tests, checked.reason);
        // Without a result in the current reports, another one may say why.
        if is_not_run {
            let earlier = check(self.old.select(&file, tag.line));
            if !not_run(&earlier) {
                state = TestState::Outdated;
                tests = earlier.tests;
                reason = None;
            } else if self.unusable.iter().any(|dir| file.starts_with(dir))
                || file.ancestors().any(|dir| self.old_roots.contains(dir))
            {
                state = TestState::NoResult;
                reason = None;
            }
        }
        InspectedTag {
            tag: tag.clone(),
            state,
            tests,
            reason,
            not_applicable: checked.not_applicable,
            demanded,
            results,
        }
    }
}
