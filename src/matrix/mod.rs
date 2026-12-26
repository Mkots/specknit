//! `specknit matrix`: one row for each requirement, with everything that is
//! known about it. A view of what `trace`, `verify` and `check` know, and no
//! verdict of its own.

mod report;

use std::collections::BTreeMap;
use std::path::Path;

use crate::approval::{self, Policy};
use crate::error::Result;
use crate::gate::{self, Known};
use crate::project::Project;
use crate::runners::Registry;
use crate::trace::{Link, Requirement, Requirements, Resolution};
use crate::verify::{Input, InspectedReport, InspectedTag, TestState, inspect};

pub use report::{Approval, Code, Column, Gap, MatrixReport, Results, Row, TaggedTest};

// [impl:matrix/fr-001#1]
/// The evidence is that of the gate with the same request.
pub fn matrix(request: &gate::Request, feature: Option<&str>) -> Result<MatrixReport> {
    let gate::Request {
        project,
        cwd,
        runners,
        inputs,
        ..
    } = *request;
    let policy = request.config.approvals.as_ref();
    let requirements = Requirements::load(project)?;
    let (group, found) = match feature {
        Some(feature) => {
            let (group, found) = requirements.of_feature(project, feature)?;
            (Some(group), found)
        }
        None => (None, (0..requirements.items.len()).collect()),
    };
    let (mut rows, reports) = rows(project, cwd, &requirements, found, runners, inputs, policy)?;
    // [impl:matrix/fr-006#1]
    let evaluated = gate::gate(request).requirements;
    let evidence: BTreeMap<String, Known> = evaluated
        .into_iter()
        .map(|item| (item.id, item.evidence))
        .collect();
    for row in &mut rows {
        row.evidence = evidence.get(&row.id).copied();
    }
    Ok(MatrixReport::new(group, rows, reports))
}

/// The rows of the items `found`, and the test results behind them.
pub fn rows(
    project: &Project,
    cwd: &Path,
    requirements: &Requirements,
    found: Vec<usize>,
    runners: &Registry,
    inputs: &[Input],
    policy: Option<&Policy>,
) -> Result<(Vec<Row>, Vec<InspectedReport>)> {
    let inspection = inspect(project, runners, inputs)?;
    let approvals = approval::check(project, cwd, policy, None)?;
    let rows = found
        .into_iter()
        // It is in the row of the requirement that it belongs to.
        .filter(|&index| !requirements.graph.is_design(index))
        .map(|index| {
            let item = &requirements.items[index];
            let approval = approvals.as_ref().map(|report| approval_of(report, item));
            row(item, &inspection.tags, approval)
        });
    Ok((rows.collect(), inspection.reports))
}

// [impl:matrix/fr-002#1]
fn row(item: &Requirement, results: &[InspectedTag], approval: Option<Approval>) -> Row {
    let is_test = |id: &str| id.starts_with("test:");
    let is_design = |id: &str| id.starts_with("dsn:");
    let missing = |wanted: &dyn Fn(&str) -> bool| -> Vec<String> {
        let missing = item.missing.iter().filter(|need| wanted(need));
        missing.cloned().collect()
    };
    let design_missing = missing(&is_design);
    let design = if !design_missing.is_empty() {
        Column::Missing
    } else if item.design.is_empty() {
        Column::NotNeeded
    } else if item
        .design
        .iter()
        .any(|edge| edge.resolution != Resolution::Matched)
    {
        Column::Outdated
    } else {
        Column::Linked
    };
    // Without the design, nobody knows what else is needed.
    let is_open = design == Column::Missing;
    let code: Vec<Code> = links(item, false).map(Code::new).collect();
    let implementation = Column::of(
        &missing(&|need| !is_test(need) && !is_design(need)),
        code.iter().map(|code| code.outdated),
        is_open,
    );
    let tests: Vec<TaggedTest> = links(item, true)
        .map(|link| {
            let is_it = |found: &&InspectedTag| {
                let tag = &found.tag;
                (&tag.id, &tag.file, tag.line) == (&link.id, &link.file, link.line)
            };
            let found = results.iter().find(is_it);
            TaggedTest {
                code: Code::new(link),
                result: found.map_or(TestState::NoResult, |found| found.state),
                reason: found.and_then(|found| found.reason.clone()),
            }
        })
        .collect();
    let test_links = Column::of(
        &missing(&is_test),
        tests.iter().map(|test| test.code.outdated),
        is_open,
    );
    let results = Results::of(tests.iter().map(|test| test.result));
    let mut row = Row {
        id: item.id.clone(),
        title: item.title.clone(),
        revision: item
            .id
            .split_once('#')
            .map_or(String::new(), |(_, revision)| revision.to_string()),
        file: item.file.clone(),
        line: item.line,
        status: item.status,
        design,
        design_items: item.design.clone(),
        implementation,
        code,
        tests: test_links,
        tagged_tests: tests,
        results,
        missing: item.missing.clone(),
        dependencies: item.dependencies.clone(),
        approval,
        evidence: None,
        gaps: Vec::new(),
    };
    row.gaps = row.find_gaps();
    row
}

fn links(item: &Requirement, tests: bool) -> impl Iterator<Item = &Link> {
    let links = item.links.iter();
    links.filter(move |link| link.is_test() == tests)
}

// [impl:matrix/fr-004#1]
fn approval_of(report: &approval::Report, item: &Requirement) -> Approval {
    if let Some(approved) = report.approved.iter().find(|file| file.path == item.file) {
        return Approval::Approved {
            signer: approved.signer.clone(),
        };
    }
    match report.problems.iter().find(|file| file.path == item.file) {
        Some(problem) => Approval::NotApproved {
            reason: problem.reason.clone(),
        },
        None => Approval::NotProtected,
    }
}
