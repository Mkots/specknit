//! Loading the reports of test runs, each with the declarations it is about.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::project::Project;
use crate::runners::{self, Names, Registry, Runner, Suite, TestCase, TestRun, TestSources};

/// A report to check against, before it is read.
#[derive(Debug, Clone)]
pub struct Input {
    /// Name in the registry. Without it, the first runner is meant.
    pub runner: Option<String>,
    /// Without it, the runner's default.
    pub results: Option<PathBuf>,
    /// The workspace that the report is about.
    pub root: PathBuf,
}

impl Input {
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

/// A report and the declarations of the tests it is about.
pub struct Source {
    pub runner: &'static dyn Runner,
    pub results: PathBuf,
    pub root: PathBuf,
    pub tests: Box<dyn TestSources>,
    pub run: TestRun,
}

impl Source {
    pub fn load(project: &Project, runners: &Registry, input: &Input) -> Result<Self> {
        let runner = input.runner(runners)?;
        let tests = runner.sources(project.root(), &input.root)?;
        let results = input.results.clone().or_else(|| tests.default_report());
        let results = results.ok_or_else(|| {
            Error::usage(format!(
                "the runner {} has no default report\n{}",
                runner.name(),
                runner.hint()
            ))
        })?;
        let run = read(runner, &results, &input.root)?;
        Ok(Self {
            runner,
            results,
            root: input.root.clone(),
            tests,
            run,
        })
    }

    /// The cases that match, by suite and name.
    pub fn cases<'a>(
        &'a self,
        suite: &'a Suite,
        names: &'a Names,
    ) -> impl Iterator<Item = &'a TestCase> {
        let cases = self.run.cases.iter();
        cases.filter(move |case| case.suite == *suite && names.contain(&case.path))
    }
}

// [impl:verify/fr-008#1]
fn read(runner: &dyn Runner, results: &Path, root: &Path) -> Result<TestRun> {
    let text = std::fs::read_to_string(results).map_err(|error| error.to_string());
    text.and_then(|text| runner.read(&text, root))
        .map_err(|reason| {
            Error::usage(format!(
                "no usable test results in {}: {reason}\n{}",
                results.display(),
                runner.hint()
            ))
        })
}
