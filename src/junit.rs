//! Results of a test run, read from a JUnit XML report.
//!
//! Written against cargo-nextest, where a suite is a test binary and a case
//! is the module path of a test.

use std::path::Path;

use jiff::Timestamp;
use roxmltree::{Document, Node};
use serde::Serialize;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Passed,
    /// Failed at first and passed when it was repeated.
    Flaky,
    Failed,
    Skipped,
    /// Known from the source, but absent from the report.
    NotRun,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    pub suite: String,
    pub name: String,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRun {
    pub started: Timestamp,
    pub results: Vec<TestResult>,
}

// [impl:verify/fr-008#1]
/// Read the report at `path`. `hint` says how to produce it.
pub fn read(path: &Path, hint: &str) -> Result<TestRun> {
    let unusable = |reason: String| {
        Error::usage(format!(
            "no usable test results in {}: {reason}\n{hint}",
            path.display()
        ))
    };
    let xml = std::fs::read_to_string(path).map_err(|error| unusable(error.to_string()))?;
    parse(&xml).map_err(unusable)
}

fn parse(xml: &str) -> std::result::Result<TestRun, String> {
    let document = Document::parse(xml).map_err(|error| error.to_string())?;
    let root = document.root_element();
    if !root.has_tag_name("testsuites") {
        return Err(format!(
            "expected a JUnit report, found <{}>",
            root.tag_name().name()
        ));
    }
    let started = root
        .attribute("timestamp")
        .ok_or("the report does not say when the run started")?
        .parse()
        .map_err(|error| format!("bad timestamp: {error}"))?;
    let mut results = Vec::new();
    for suite in children(root, "testsuite") {
        for case in children(suite, "testcase") {
            results.push(TestResult {
                suite: attribute(suite, "name")?,
                name: attribute(case, "name")?,
                status: status(case),
            });
        }
    }
    Ok(TestRun { started, results })
}

fn children<'a, 'i>(node: Node<'a, 'i>, tag: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |child| child.has_tag_name(tag))
}

fn attribute(node: Node, name: &str) -> std::result::Result<String, String> {
    node.attribute(name)
        .map(str::to_string)
        .ok_or_else(|| format!("<{}> without a {name}", node.tag_name().name()))
}

// [impl:verify/fr-007#1]
/// The final outcome decides: a repeated test has a `flakyFailure` for each
/// failed attempt, and a `failure` only if the last one failed too.
fn status(case: Node) -> Status {
    let has = |tags: &[&str]| case.children().any(|c| tags.contains(&c.tag_name().name()));
    if has(&["failure", "error"]) {
        Status::Failed
    } else if has(&["skipped"]) {
        Status::Skipped
    } else if has(&["flakyFailure", "flakyError"]) {
        Status::Flaky
    } else {
        Status::Passed
    }
}
