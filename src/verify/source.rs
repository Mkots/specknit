//! Loading the reports of test runs, each with the declarations it is about.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::fingerprint;
use super::projects::{Coverage, FeatureProjects};
use super::reports;
use super::retries::Retries;
use crate::error::{Error, Result};
use crate::project::Project;
use crate::runners::{self, Names, Registry, Runner, Suite, TestCase, TestRun, TestSources};
use crate::snapshot::Snapshot;
use crate::sources::observe;

/// A report to check against, before it is read.
#[derive(Debug, Clone, Default)]
pub struct Input {
    /// Name in the registry. Without it, the first runner is meant.
    pub runner: Option<String>,
    /// Without it, the runner's default. Can be a directory if the runner has
    /// one by default.
    pub results: Option<PathBuf>,
    /// The workspace that the report is about. The root of the project stands
    /// for any if reports name their own.
    pub root: PathBuf,
    /// What the reports have to contain, if they tell.
    pub source: Option<String>,
    pub projects: Vec<String>,
    pub shards: Option<usize>,
    /// Which tests need a result in each of `projects`.
    pub coverage: Coverage,
    /// The projects of single features. The same for all reports.
    pub matrix: Vec<FeatureProjects>,
    /// Whether the run has to prove which files it tested.
    pub require_fingerprint: bool,
    /// What to make of flaky tests. The same for all reports.
    pub retries: Retries,
}

impl Input {
    /// Where the results will be, if that is known without them.
    pub fn expected_results(&self, project: &Project, runners: &Registry) -> Option<String> {
        if let Some(path) = &self.results {
            return Some(project.relative(path));
        }
        let directory = self.runner(runners).ok()?.directory()?;
        let source = self.source.as_ref();
        Some(source.map_or(directory.to_string(), |name| {
            format!("{directory}/{name}.json")
        }))
    }

    pub fn runner(&self, runners: &Registry) -> Result<&'static dyn Runner> {
        match &self.runner {
            Some(name) => runners::find(runners, name)
                .ok_or_else(|| Error::usage(runners::unknown(runners, name))),
            None => runners
                .first()
                .copied()
                .ok_or_else(|| Error::usage("there is no test runner to read results with")),
        }
    }
}

/// The results of a run and the declarations of the tests they are about.
pub struct Source {
    pub runner: &'static dyn Runner,
    /// The report, or the directory with its parts.
    pub results: PathBuf,
    pub files: Vec<PathBuf>,
    pub root: PathBuf,
    pub tests: Rc<dyn TestSources>,
    pub run: Rc<TestRun>,
    /// Those of the run, by suite.
    pub cases: Cases,
    /// As in [`Input`], like what follows.
    pub projects: Vec<String>,
    pub coverage: Coverage,
    pub matrix: Vec<FeatureProjects>,
    pub require_fingerprint: bool,
    pub retries: Retries,
}

impl Source {
    /// Everything that `input` stands for, as far as it is about files that
    /// matter for the snapshot.
    pub fn load(snapshot: &Snapshot, input: &Input) -> Result<Vec<Self>> {
        let project = &snapshot.project;
        let runner = input.runner(snapshot.runners)?;
        if let Some(directory) = runner.directory() {
            return reports::load(snapshot, runner, input, directory);
        }
        let tests = snapshot.tests(runner, &input.root)?;
        let results = input.results.clone().or_else(|| tests.default_report());
        let results = results.ok_or_else(|| {
            Error::usage(format!(
                "the runner {} has no default report\n{}",
                runner.name(),
                runner.hint()
            ))
        })?;
        let mut run = read(runner, &results, &input.root)?;
        if let (None, Some(id)) = (&run.tested, &run.id) {
            let tested = fingerprint::recorded(project, id);
            run.tested = tested.map_err(|reason| unusable(runner, &results, &reason))?;
        }
        Ok(vec![Self {
            runner,
            files: vec![results.clone()],
            results,
            root: input.root.clone(),
            tests,
            cases: Cases::of(&run),
            run: Rc::new(run),
            projects: input.projects.clone(),
            coverage: input.coverage,
            matrix: input.matrix.clone(),
            require_fingerprint: input.require_fingerprint,
            retries: input.retries,
        }])
    }

    /// The runner behind the results.
    pub fn producer(&self) -> &str {
        let origin = self.run.origin.as_ref();
        origin.map_or(self.runner.name(), |origin| &origin.producer)
    }

    /// The cases that match, by suite and name.
    pub fn cases<'a>(
        &'a self,
        suite: &'a Suite,
        names: &'a Names,
    ) -> impl Iterator<Item = &'a TestCase> {
        self.in_suite(suite).filter(|case| names.contain(case))
    }

    /// The cases of a suite, in the order of the report.
    pub fn in_suite(&self, suite: &Suite) -> impl Iterator<Item = &TestCase> {
        let places = self.cases.0.get(suite).into_iter().flatten();
        places.map(|&index| &self.run.cases[index])
    }
}

/// Where the cases of each suite are in a run.
pub struct Cases(HashMap<Suite, Vec<usize>>);

impl Cases {
    pub fn of(run: &TestRun) -> Self {
        let mut found: HashMap<Suite, Vec<usize>> = HashMap::new();
        for (index, case) in run.cases.iter().enumerate() {
            match found.get_mut(&case.suite) {
                Some(places) => places.push(index),
                None => {
                    found.insert(case.suite.clone(), vec![index]);
                }
            }
        }
        Self(found)
    }
}

fn read(runner: &dyn Runner, results: &Path, root: &Path) -> Result<TestRun> {
    observe::parsed("report", results);
    let text = std::fs::read_to_string(results).map_err(|error| error.to_string());
    text.and_then(|text| runner.read(&text, root))
        .map_err(|reason| unusable(runner, results, &reason))
}

// [impl:verify/fr-008#1]
pub fn unusable(runner: &dyn Runner, results: &Path, reason: &str) -> Error {
    Error::usage(format!(
        "no usable test results in {}: {reason}\n{}",
        results.display(),
        runner.hint()
    ))
}
