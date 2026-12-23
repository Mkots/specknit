//! Playwright Test: its JSON reporter.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::js_tests::{self, Dialect, JsTests};
use super::{Runner, Status, Suite, TestCase, TestRun, TestSources, real};
use crate::error::Result;

pub struct Playwright;

const DIALECT: Dialect = Dialect {
    tests: &["test"],
    // `test.describe`
    suites: &["describe"],
    modifiers: &["only", "skip", "fixme", "fail", "serial", "parallel"],
    conditions: &[],
    generators: &[],
    untitled_suites: true,
};

#[derive(Deserialize)]
struct Report {
    config: Config,
    suites: Vec<ReportSuite>,
    stats: Stats,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    /// What the paths of files are relative to.
    root_dir: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    start_time: Option<String>,
}

/// A file at the top level, a `describe` below it.
#[derive(Deserialize)]
struct ReportSuite {
    title: String,
    specs: Vec<Spec>,
    #[serde(default)]
    suites: Vec<ReportSuite>,
}

#[derive(Deserialize)]
struct Spec {
    title: String,
    file: String,
    tests: Vec<Execution>,
}

/// A test in one project, with all its attempts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Execution {
    project_name: String,
    expected_status: String,
    status: String,
}

impl Runner for Playwright {
    fn name(&self) -> &'static str {
        "playwright"
    }

    fn hint(&self) -> &'static str {
        "Run `PLAYWRIGHT_JSON_OUTPUT_NAME=playwright-results.json playwright test --reporter=list,json`, \
         and name the file with `--results` or in specknit.toml"
    }

    fn separator(&self) -> &'static str {
        js_tests::SEPARATOR
    }

    fn sources(&self, project: &Path, root: &Path) -> Result<Box<dyn TestSources>> {
        Ok(Box::new(JsTests::new(&DIALECT, project, root)))
    }

    // [impl:runners/fr-004#1]
    fn read(&self, report: &str, root: &Path) -> std::result::Result<TestRun, String> {
        let report: Report = serde_json::from_str(report).map_err(|error| error.to_string())?;
        let started = report
            .stats
            .start_time
            .ok_or("the report does not say when the run started")?
            .parse()
            .map_err(|error| format!("bad start time: {error}"))?;
        let directory = root.join(report.config.root_dir);
        let mut cases = Vec::new();
        for file in report.suites {
            // the title of the file is not part of a test's path
            add_cases(file, &[], &directory, &mut cases)?;
        }
        let files = cases.iter().filter_map(|case| match &case.suite {
            Suite::File(file) => Some(file),
            Suite::Name(_) => None,
        });
        js_tests::expect_files_in(root, files)?;
        Ok(TestRun {
            id: None,
            started,
            cases,
        })
    }
}

fn add_cases(
    suite: ReportSuite,
    titles: &[String],
    directory: &Path,
    cases: &mut Vec<TestCase>,
) -> std::result::Result<(), String> {
    for spec in suite.specs {
        let file = real(&directory.join(&spec.file));
        for test in spec.tests {
            let status = status(&test, &spec.title)?;
            cases.push(TestCase {
                suite: Suite::File(file.clone()),
                path: js_tests::path(titles.to_vec(), spec.title.clone()),
                context: Some(test.project_name).filter(|name| !name.is_empty()),
                status,
                passing_attempt: None,
            });
        }
    }
    for child in suite.suites {
        let titles = [titles, std::slice::from_ref(&child.title)].concat();
        add_cases(child, &titles, directory, cases)?;
    }
    Ok(())
}

/// Playwright has already combined the attempts.
fn status(test: &Execution, title: &str) -> std::result::Result<Status, String> {
    match test.status.as_str() {
        "expected" => Ok(Status::Passed),
        "flaky" => Ok(Status::Flaky),
        "unexpected" => Ok(Status::Failed),
        "skipped" if test.expected_status == "skipped" => Ok(Status::Skipped),
        // after a failure in a serial suite, or when the run was stopped
        "skipped" => Ok(Status::NotRun),
        other => Err(format!(
            "unknown status \"{other}\" of the test \"{title}\""
        )),
    }
}
