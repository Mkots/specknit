//! The JUnit XML format, as cargo-nextest writes it.

use jiff::Timestamp;
use roxmltree::{Document, Node};

use super::Status;

pub struct TestResult {
    pub suite: String,
    pub name: String,
    pub status: Status,
}

pub struct JunitReport {
    pub started: Timestamp,
    pub results: Vec<TestResult>,
}

pub fn parse(xml: &str) -> Result<JunitReport, String> {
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
    Ok(JunitReport { started, results })
}

fn children<'a, 'i>(node: Node<'a, 'i>, tag: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |child| child.has_tag_name(tag))
}

fn attribute(node: Node, name: &str) -> Result<String, String> {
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
