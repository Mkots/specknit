//! Vitest: its JSON reporter.

use std::path::Path;

use jiff::Timestamp;
use serde::Deserialize;

use super::js_tests::{self, Dialect, JsTests};
use super::{Runner, Status, Suite, TestCase, TestRun, TestSources, real};
use crate::error::Result;

pub struct Vitest;

const DIALECT: Dialect = Dialect {
    tests: &["test", "it"],
    suites: &["describe", "suite"],
    modifiers: &[
        "only",
        "skip",
        "todo",
        "fails",
        "concurrent",
        "sequential",
        "shuffle",
    ],
    conditions: &["skipIf", "runIf"],
    generators: &["each", "for"],
    untitled_suites: false,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    /// Milliseconds since 1970.
    start_time: Option<f64>,
    test_results: Vec<TestFile>,
}

/// A file has one of these for each project that includes it. The report does
/// not say which.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestFile {
    name: String,
    assertion_results: Vec<Assertion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assertion {
    ancestor_titles: Vec<String>,
    title: String,
    status: String,
    failure_messages: Option<Vec<String>>,
}

impl Runner for Vitest {
    fn name(&self) -> &'static str {
        "vitest"
    }

    fn hint(&self) -> &'static str {
        "Run `vitest run --reporter=default --reporter=json --outputFile.json=vitest-results.json`, \
         and name the file with `--results` or in specknit.toml"
    }

    fn separator(&self) -> &'static str {
        js_tests::SEPARATOR
    }

    fn sources(&self, project: &Path, root: &Path) -> Result<Box<dyn TestSources>> {
        Ok(Box::new(JsTests::new(&DIALECT, project, root)))
    }

    // [impl:runners/fr-003#1]
    fn read(&self, report: &str, root: &Path) -> std::result::Result<TestRun, String> {
        let report: Report = serde_json::from_str(report).map_err(|error| error.to_string())?;
        let started = report
            .start_time
            .ok_or("the report does not say when the run started")?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "fractions do not matter, and Timestamp refuses a saturated number"
        )]
        let started = Timestamp::from_millisecond(started as i64)
            .ok()
            .filter(|time| *time > Timestamp::UNIX_EPOCH)
            .ok_or_else(|| format!("bad start time: {started}"))?;
        let mut cases = Vec::new();
        let mut files = Vec::new();
        for file in report.test_results {
            let path = real(&root.join(&file.name));
            for test in file.assertion_results {
                let status = status(&test)?;
                cases.push(TestCase {
                    suite: Suite::File(path.clone()),
                    path: js_tests::path(test.ancestor_titles, test.title),
                    context: None,
                    status,
                    passing_attempt: None,
                });
            }
            files.push(path);
        }
        js_tests::expect_files_in(root, &files)?;
        Ok(TestRun {
            id: None,
            started,
            cases,
        })
    }
}

fn status(test: &Assertion) -> std::result::Result<Status, String> {
    let failures = test.failure_messages.as_ref();
    match test.status.as_str() {
        // the errors of failed attempts stay in the report
        "passed" if failures.is_some_and(|failures| !failures.is_empty()) => Ok(Status::Flaky),
        "passed" => Ok(Status::Passed),
        "failed" => Ok(Status::Failed),
        "skipped" | "todo" | "disabled" => Ok(Status::Skipped),
        // the run ended before the test did
        "pending" => Ok(Status::NotRun),
        other => Err(format!(
            "unknown status \"{other}\" of the test \"{}\"",
            test.title
        )),
    }
}
