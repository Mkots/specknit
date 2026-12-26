//! The format of specknit's own reporters, for any test runner. It is
//! described in `schemas/README.md`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::Value;

use super::js_tests::{self, JsTests};
use super::{
    Enclosing, Fingerprint, Origin, Place, RunError, Runner, Status, Suite, TestCase, TestRun,
    TestSources, real,
};
use crate::error::Result;
use crate::sources::Sources;

pub struct Specknit;

const VERSION: u64 = 1;

type Read<T> = std::result::Result<T, String>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: Option<u64>,
    runner: String,
    run_id: String,
    source_id: String,
    root: String,
    #[serde(flatten)]
    tested: Fingerprint,
    started_at: Timestamp,
    finished_at: Option<Timestamp>,
    scope: Scope,
    scope_reason: Option<String>,
    shard: Shard,
    projects: Option<BTreeSet<String>>,
    complete: bool,
    status: RunStatus,
    errors: Vec<Failure>,
    tests: Vec<Test>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Scope {
    Full,
    Filtered,
    Unknown,
}

#[derive(Deserialize)]
struct Shard {
    index: usize,
    total: usize,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum RunStatus {
    Passed,
    Failed,
    TimedOut,
    Interrupted,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Failure {
    message: String,
    file: Option<String>,
    line: Option<usize>,
    column: Option<usize>,
    project: Option<String>,
    suite: Option<Vec<String>>,
    suite_locations: Option<Vec<Option<Location>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Test {
    id: String,
    file: String,
    line: Option<usize>,
    column: Option<usize>,
    project: Option<String>,
    suite: Vec<String>,
    suite_locations: Option<Vec<Option<Location>>>,
    title: String,
    status: TestStatus,
    expected_status: Option<Expected>,
    attempts: Option<Vec<Attempt>>,
}

#[derive(Deserialize, Clone, Copy)]
struct Location {
    line: usize,
    column: usize,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum TestStatus {
    Passed,
    Failed,
    Skipped,
    NotRun,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum Expected {
    Passed,
    Failed,
    Skipped,
}

#[derive(Deserialize)]
struct Attempt {
    retry: usize,
    status: AttemptStatus,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum AttemptStatus {
    Passed,
    Failed,
    TimedOut,
    Interrupted,
    Skipped,
}

impl Runner for Specknit {
    fn name(&self) -> &'static str {
        "specknit"
    }

    fn directory(&self) -> Option<&'static str> {
        Some(".specknit/results")
    }

    fn hint(&self) -> &'static str {
        "Add the reporter @mkots/specknit-vitest or @mkots/specknit-playwright to the configuration \
         of the test runner, and run the tests"
    }

    fn fingerprint_hint(&self) -> &'static str {
        "the report does not say which files were tested. Raise the reporter \
         @mkots/specknit-vitest or @mkots/specknit-playwright to the version of this specknit, \
         and run the tests in a Git repository that has a commit"
    }

    fn separator(&self) -> &'static str {
        js_tests::SEPARATOR
    }

    fn sources(
        &self,
        files: &Rc<Sources>,
        project: &Path,
        root: &Path,
    ) -> Result<Box<dyn TestSources>> {
        Ok(Box::new(JsTests::new(files, project, root)))
    }

    // [impl:reporters/fr-002#1]
    fn read(&self, report: &str, project: &Path) -> Read<TestRun> {
        let run = Self::parse(report, project)?;
        exists(&run)?;
        Ok(run)
    }
}

impl Specknit {
    /// What a report says, wherever its files are. Refuses what the format does
    /// not allow or what cannot be true.
    pub fn parse(report: &str, project: &Path) -> Read<TestRun> {
        let report = match serde_json::from_str::<Report>(report) {
            Ok(found) if found.schema_version == Some(VERSION) => found,
            other => return Err(refusal(report, other.err())),
        };
        report.check()?;
        report.run(project)
    }
}

/// Why a text is no report of this version. What is wrong with the whole file
/// comes before the error of a single value.
fn refusal(report: &str, error: Option<serde_json::Error>) -> String {
    let value: Value = match serde_json::from_str(report) {
        Ok(value) => value,
        Err(error) => return error.to_string(),
    };
    match &value["schemaVersion"] {
        Value::Null => return foreign(&value),
        version if version.as_u64() == Some(VERSION) => {}
        version => {
            return format!(
                "the report has version {version} of the format, and this specknit reads \
                 version {VERSION}; use the same version of the reporter and of specknit"
            );
        }
    }
    let start = value["startedAt"].as_str().unwrap_or_default();
    if let Err(error) = start.parse::<Timestamp>() {
        return format!("bad `startedAt`: {error}");
    }
    error.map_or_else(|| foreign(&value), |error| error.to_string())
}

/// Refuse a report of another project.
fn exists(run: &TestRun) -> Read<()> {
    let mut files = run.cases.iter().filter_map(|case| match &case.suite {
        Suite::File(file) => Some(file),
        Suite::Name(_) => None,
    });
    if let Some(first) = files.next()
        && !first.exists()
        && !files.any(|file| file.exists())
    {
        return Err(format!(
            "it is about files such as {}, none of which exists",
            first.display()
        ));
    }
    Ok(())
}

/// What a file without a version is.
fn foreign(value: &Value) -> String {
    let has = |names: &[&str]| names.iter().all(|name| value.get(name).is_some());
    if has(&["testResults", "startTime"]) {
        super::migration("vitest")
    } else if has(&["config", "suites", "stats"]) {
        super::migration("playwright")
    } else {
        "it has no `schemaVersion`, so it is no report of a specknit reporter".to_string()
    }
}

impl Report {
    /// Refuse what cannot be true, whichever part of it is wrong.
    fn check(&self) -> Read<()> {
        let Shard { index, total } = self.shard;
        let named = self
            .source_id
            .starts_with(|c: char| c.is_ascii_alphanumeric())
            && self
                .source_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        let passed = self.status == RunStatus::Passed;
        for (wrong, reason) in [
            (!named, "bad `sourceId`"),
            (self.run_id.is_empty(), "`runId` is empty"),
            (self.runner.is_empty(), "`runner` is empty"),
            (index == 0 || index > total, "there is no such shard"),
            (
                self.finished_at.is_some_and(|end| end < self.started_at),
                "the run finished before it started",
            ),
            (
                passed && !self.complete,
                "the run passed, but is not complete",
            ),
            (
                self.complete && self.status == RunStatus::Interrupted,
                "the run was interrupted, but is complete",
            ),
            (
                passed && !self.errors.is_empty(),
                "the run passed, but has errors",
            ),
        ] {
            if wrong {
                return Err(reason.to_string());
            }
        }
        let mut ids = HashSet::new();
        for test in &self.tests {
            let refused = |reason: &str| Err(format!("the test \"{}\" {reason}", test.title));
            if !ids.insert(&test.id) {
                return refused("has the `id` of another one");
            }
            if let Some(reason) = test.contradiction() {
                return refused(reason);
            }
            if passed && test.outcome() == Status::Failed {
                return refused("failed, but the run passed");
            }
            let project = test.project.as_ref();
            if let (Some(projects), Some(project)) = (&self.projects, project)
                && !projects.contains(project)
            {
                return refused("is from a project that the run does not have");
            }
        }
        Ok(())
    }

    fn run(self, project: &Path) -> Read<TestRun> {
        let root = real(&project.join(relative(&self.root)?));
        // [impl:reporters/fr-003#1]
        let file = |path: &str| relative(path).map(|path| real(&root.join(path)));

        let mut partial = None;
        if !self.complete {
            partial = Some("the run did not come to its end".to_string());
        } else if self.scope != Scope::Full {
            let what = match self.scope {
                Scope::Filtered => "only a part of the tests was selected",
                _ => "it is unknown whether all tests were selected",
            };
            let reason = self.scope_reason.iter();
            let reason: String = reason.map(|reason| format!(" ({reason})")).collect();
            partial = Some(format!("{what}{reason}"));
        }
        // [impl:reporters/fr-007#1]
        let mut problems: Vec<String> = partial.iter().cloned().collect();
        let failed = |test: &Test| test.outcome() == Status::Failed;
        let whole_run = self.errors.iter().filter(|error| error.file.is_none());
        problems.extend(whole_run.map(|error| format!("error in the run: {}", error.message)));
        if self.complete
            && self.status != RunStatus::Passed
            && self.errors.is_empty()
            && !self.tests.iter().any(failed)
        {
            problems.push("the run failed, and no test says why".to_string());
        }

        let mut cases = Vec::new();
        let mut files: HashMap<String, PathBuf> = HashMap::new();
        for test in self.tests {
            let path = match files.get(&test.file) {
                Some(path) => path.clone(),
                None => {
                    let path = file(&test.file)?;
                    files.insert(test.file.clone(), path.clone());
                    path
                }
            };
            cases.push(TestCase {
                suite: Suite::File(path),
                path: js_tests::path(test.suite.iter(), &test.title),
                place: place(test.line, test.column)?,
                context: test.project.clone().filter(|name| !name.is_empty()),
                status: test.outcome(),
                passing_attempt: None,
                tells_attempts: test.attempts.is_some(),
                suites: enclosing(test.suite, test.suite_locations)?,
            });
        }
        let errors = self.errors.into_iter().map(|error| {
            place(error.line, error.column)?;
            if error.suite.is_some() && error.file.is_none() {
                return Err("an error of a suite has no `file`".to_string());
            }
            Ok(RunError {
                message: error.message,
                file: error.file.as_deref().map(file).transpose()?,
                context: error.project.filter(|name| !name.is_empty()),
                suites: enclosing(error.suite.unwrap_or_default(), error.suite_locations)?,
            })
        });
        Ok(TestRun {
            errors: errors.collect::<Read<_>>()?,
            partial,
            problems,
            origin: Some(Origin {
                producer: self.runner,
                source: self.source_id,
                shard: self.shard.index,
                shards: self.shard.total,
                root,
            }),
            tested: self.tested.read()?,
            ..TestRun::new(Some(self.run_id), self.started_at, cases)
        })
    }
}

impl Test {
    // [impl:reporters/fr-009#1]
    fn outcome(&self) -> Status {
        let expected = self.expected_status.unwrap_or(Expected::Passed);
        match (self.status, expected) {
            (TestStatus::NotRun, _) => Status::NotRun,
            (TestStatus::Skipped, _) => Status::Skipped,
            (TestStatus::Failed, Expected::Failed) => Status::ExpectedFailure,
            // also a test that should have failed
            (TestStatus::Failed, _) | (TestStatus::Passed, Expected::Failed) => Status::Failed,
            (TestStatus::Passed, _) => {
                let attempts = self.attempts.iter().flatten();
                let before = attempts.filter(|attempt| attempt.status != AttemptStatus::Passed);
                match before.count() {
                    0 => Status::Passed,
                    _ => Status::Flaky,
                }
            }
        }
    }

    fn contradiction(&self) -> Option<&'static str> {
        let locations = self.suite_locations.as_ref();
        if locations.is_some_and(|locations| locations.len() != self.suite.len()) {
            return Some("has not one location for each suite");
        }
        let attempts = self.attempts.as_ref()?;
        if !attempts.is_sorted_by(|a, b| a.retry < b.retry) {
            return Some("has attempts that are out of order");
        }
        let last = attempts.last().map(|attempt| attempt.status);
        match self.status {
            TestStatus::Passed if last != Some(AttemptStatus::Passed) => {
                Some("passed, but its last attempt did not")
            }
            TestStatus::Failed if matches!(last, None | Some(AttemptStatus::Passed)) => {
                Some("failed, but no last attempt did")
            }
            TestStatus::NotRun if last.is_some() => Some("did not run, but has an attempt"),
            _ => None,
        }
    }
}

/// A path that stays below the place it starts from.
pub(super) fn relative(path: &str) -> Read<PathBuf> {
    let drive = path.as_bytes().get(1) == Some(&b':');
    let leaves = path.split('/').any(|part| part == "..");
    if path.is_empty() || path.starts_with('/') || path.contains('\\') || drive || leaves {
        return Err(format!(
            "bad path `{path}`, expected one that is relative, stays inside and uses `/`"
        ));
    }
    Ok(PathBuf::from(path))
}

fn place(line: Option<usize>, column: Option<usize>) -> Read<Option<Place>> {
    match (line, column) {
        (None, None) => Ok(None),
        (Some(line), Some(column)) if line > 0 && column > 0 => Ok(Some(Place { line, column })),
        _ => Err("a place needs a line and a column from 1".to_string()),
    }
}

fn enclosing(titles: Vec<String>, places: Option<Vec<Option<Location>>>) -> Read<Vec<Enclosing>> {
    let places = places.unwrap_or_default().into_iter();
    let places = places.chain(std::iter::repeat(None));
    titles
        .into_iter()
        .zip(places)
        .map(|(title, at)| {
            let place = place(at.map(|at| at.line), at.map(|at| at.column))?;
            Ok(Enclosing { title, place })
        })
        .collect()
}
