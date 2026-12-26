//! From the findings of the gate to counted problems and the next steps.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use super::Request;
use crate::gate::{Check, Finding, GateReport, Kind};
use crate::matrix::{Gap, Row};
use crate::trace::Resolution;

/// Findings of one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// The code of the gate, or the gap of the matrix after `links.`.
    pub code: String,
    pub kind: Kind,
    pub count: usize,
    /// With the number, such as `2 requirements with a failed test`.
    pub message: String,
    /// Shows the details.
    pub command: String,
    /// Those that it is about, as far as it is about single ones.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<String>,
}

/// Gaps in the links, which the trace finds too.
const LINK_GAPS: [Gap; 7] = [
    Gap::MissingDesign,
    Gap::OutdatedDesign,
    Gap::MissingImplementation,
    Gap::OutdatedImplementation,
    Gap::MissingTest,
    Gap::OutdatedTest,
    Gap::BrokenDependency,
];

// [impl:status/fr-003#1]
/// Errors first, and then in the order of the checks.
pub(super) fn problems(
    request: &Request,
    gate: &GateReport,
    rows: &[Row],
    edited: &BTreeSet<String>,
    base: &str,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for gap in LINK_GAPS {
        let ids = rows.iter().filter(|row| row.gaps.contains(&gap));
        let ids: BTreeSet<&str> = ids.map(|row| row.id.as_str()).collect();
        if ids.is_empty() {
            continue;
        }
        let code = format!("links.{}", gap.label().replace(' ', "-"));
        problems.push(Problem {
            message: counted(&code, ids.len()),
            kind: Kind::Defect,
            count: ids.len(),
            command: request.command("trace"),
            requirements: ids.into_iter().map(str::to_string).collect(),
            code,
        });
    }
    let mut others: BTreeMap<(Check, &str, Kind), Vec<&Finding>> = BTreeMap::new();
    for finding in &gate.findings {
        if !is_link_gap(finding, rows) {
            let key = (finding.check, finding.code.as_str(), finding.kind);
            others.entry(key).or_default().push(finding);
        }
    }
    for ((_, code, kind), findings) in others {
        let ids = findings.iter().filter_map(|f| f.requirement.clone());
        let ids: BTreeSet<String> = ids.collect();
        let count = match wording(code) {
            Some((Unit::Requirement, ..)) => ids.len(),
            _ => findings.len(),
        };
        problems.push(Problem {
            message: counted(code, count),
            command: request.command(&details(code, &findings)),
            code: code.to_string(),
            kind,
            count,
            requirements: ids.into_iter().collect(),
        });
    }
    if !edited.is_empty() {
        let code = "text.edited";
        problems.push(Problem {
            message: counted(code, edited.len()),
            code: code.to_string(),
            kind: Kind::Defect,
            count: edited.len(),
            command: request.command(&format!("review --base {base}")),
            requirements: edited.iter().cloned().collect(),
        });
    }
    problems.sort_by_key(|problem| problem.kind != Kind::Error);
    problems
}

/// Whether a gap of its requirement says the same as the finding.
fn is_link_gap(finding: &Finding, rows: &[Row]) -> bool {
    let mut own = rows
        .iter()
        .filter(|row| Some(&row.id) == finding.requirement.as_ref());
    match finding.code.as_str() {
        "trace.uncovered-need" => own.any(|row| row.gaps.iter().any(|gap| LINK_GAPS.contains(gap))),
        "trace.unwanted-item" => own.any(|row| is_outdated_link(finding, row)),
        _ => false,
    }
}

/// Whether a tag or a design item that nobody needs is one that was made for
/// another revision. Others have no gap.
fn is_outdated_link(finding: &Finding, row: &Row) -> bool {
    let is_here =
        |file: &String, line| (finding.file.as_ref(), finding.line) == (Some(file), Some(line));
    let tests = row.tagged_tests.iter().map(|test| &test.code);
    let mut codes = row.code.iter().chain(tests);
    let mut design = row.design_items.iter();
    codes.any(|code| code.outdated && is_here(&code.file, code.line))
        || design.any(|edge| {
            let to = edge.to.as_ref();
            edge.resolution == Resolution::RevisionMismatch
                && to.is_some_and(|to| is_here(&to.file, to.line))
        })
}

/// What a number counts.
#[derive(PartialEq, Eq)]
enum Unit {
    Requirement,
    Finding,
}

/// The words for one and for several.
fn wording(code: &str) -> Option<(Unit, &'static str, &'static str)> {
    use Unit::{Finding, Requirement};
    Some(match code {
        "links.missing-design" => (
            Requirement,
            "requirement without its design",
            "requirements without their design",
        ),
        "links.outdated-design" => (
            Requirement,
            "requirement with an outdated design",
            "requirements with an outdated design",
        ),
        "links.missing-implementation" => (
            Requirement,
            "requirement without implementation",
            "requirements without implementation",
        ),
        "links.outdated-implementation" => (
            Requirement,
            "requirement with an outdated implementation",
            "requirements with an outdated implementation",
        ),
        "links.missing-test" => (
            Requirement,
            "requirement without a test",
            "requirements without a test",
        ),
        "links.outdated-test" => (
            Requirement,
            "requirement with an outdated test",
            "requirements with an outdated test",
        ),
        "links.broken-dependency" => (
            Requirement,
            "requirement with a broken dependency",
            "requirements with a broken dependency",
        ),
        "text.edited" => (
            Requirement,
            "requirement with a changed text at the same revision",
            "requirements with a changed text at the same revision",
        ),
        "tests.failed" => (
            Requirement,
            "requirement with a failed test",
            "requirements with a failed test",
        ),
        "tests.skipped" => (
            Requirement,
            "requirement with a skipped test",
            "requirements with a skipped test",
        ),
        "tests.outdated" => (
            Requirement,
            "requirement with an outdated test result",
            "requirements with an outdated test result",
        ),
        "tests.no_result" => (
            Requirement,
            "requirement with a test that has no result",
            "requirements with a test that has no result",
        ),
        "tests.unproven" | "tests.unresolved" => (
            Requirement,
            "requirement with a test that the results do not prove",
            "requirements with a test that the results do not prove",
        ),
        "tests.flaky" => (
            Requirement,
            "requirement with a flaky test",
            "requirements with a flaky test",
        ),
        "tests.too_many_flaky" => (
            Finding,
            "run with too many flaky tests",
            "runs with too many flaky tests",
        ),
        "tests.attempts_unknown" => (
            Finding,
            "run that does not tell which tests were repeated",
            "runs that do not tell which tests were repeated",
        ),
        "trace.unwanted-item" => (
            Finding,
            "tag that no requirement needs",
            "tags that no requirement needs",
        ),
        "trace.duplicate-id" => (Finding, "duplicate definition", "duplicate definitions"),
        "reports.missing" => (
            Finding,
            "missing report of a test run",
            "missing reports of a test run",
        ),
        "reports.unusable" => (
            Finding,
            "report of a test run that cannot be read",
            "reports of a test run that cannot be read",
        ),
        "scenarios.open" => (
            Finding,
            "outcome without enough evidence",
            "outcomes without enough evidence",
        ),
        "scenarios.unclear" => (
            Finding,
            "outcome that does not fit the spec",
            "outcomes that do not fit the spec",
        ),
        "scenarios.undecided" => (Finding, "undecided outcome", "undecided outcomes"),
        "edges.missing" => (
            Finding,
            "edge case without a scenario",
            "edge cases without a scenario",
        ),
        "edges.unresolved" => (Finding, "undecided edge case", "undecided edge cases"),
        "edges.outdated" => (
            Finding,
            "edge case that needs another look",
            "edge cases that need another look",
        ),
        "review.stale" => (Finding, "outdated review", "outdated reviews"),
        "review.missing" => (Finding, "missing review", "missing reviews"),
        "review.unverifiable" => (
            Finding,
            "review that cannot be compared",
            "reviews that cannot be compared",
        ),
        "approval.missing" => (Finding, "missing approval", "missing approvals"),
        "adoption.untraced" => (
            Finding,
            "file without a requirement that is no recorded gap",
            "files without a requirement that are no recorded gaps",
        ),
        "policy.tests" => (
            Requirement,
            "requirement that needs no test, although the policy demands one",
            "requirements that need no test, although the policy demands one",
        ),
        "policy.scenarios" => (
            Requirement,
            "requirement without a scenario",
            "requirements without a scenario",
        ),
        "policy.edges" => (
            Requirement,
            "requirement without an edge case",
            "requirements without an edge case",
        ),
        "policy.review" => (
            Requirement,
            "requirement without a review",
            "requirements without a review",
        ),
        "policy.dependencies" => (
            Requirement,
            "requirement whose tests rely on something unknown",
            "requirements whose tests rely on something unknown",
        ),
        "policy.exemption_unknown" => (
            Finding,
            "exemption of a requirement that does not exist",
            "exemptions of requirements that do not exist",
        ),
        "policy.exemption_unnecessary" => (
            Finding,
            "exemption that is not needed",
            "exemptions that are not needed",
        ),
        "policy.exemption_without_reason" => (
            Finding,
            "exemption without a reason",
            "exemptions without a reason",
        ),
        _ => return None,
    })
}

fn counted(code: &str, count: usize) -> String {
    match (wording(code), count) {
        (Some((_, one, _)), 1) => format!("1 {one}"),
        (Some((_, _, several)), _) => format!("{count} {several}"),
        (None, 1) => format!("1 finding {code}"),
        (None, _) => format!("{count} findings {code}"),
    }
}

/// The arguments of the command that shows the findings. The gate shows
/// everything, so it is the answer if no other one does.
fn details(code: &str, findings: &[&Finding]) -> String {
    let of_feature = |command: &str| {
        let directories = findings.iter().map(|finding| {
            let file = Path::new(finding.file.as_deref()?);
            Some(file.parent()?.file_name()?.to_str()?.to_string())
        });
        let directories: BTreeSet<Option<String>> = directories.collect();
        match directories.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(feature)] => format!("{command} --feature {feature}"),
            _ => "gate".to_string(),
        }
    };
    match code {
        code if code.starts_with("trace.") => "trace".to_string(),
        "approval.missing" => "check".to_string(),
        "adoption.untraced" => "adoption".to_string(),
        "adoption.closed" | "adoption.unusable" => "adoption record".to_string(),
        "tests.failed"
        | "tests.skipped"
        | "tests.flaky"
        | "tests.too_many_flaky"
        | "tests.attempts_unknown"
        | "tests.unproven"
        | "tests.unresolved" => "verify".to_string(),
        "scenarios.open"
        | "scenarios.unclear"
        | "scenarios.undecided"
        | "review.stale"
        | "review.missing"
        | "review.unverifiable"
        | "review.obsolete" => of_feature("scenarios"),
        "edges.missing" | "edges.unresolved" | "edges.outdated" => of_feature("edges"),
        _ => "gate".to_string(),
    }
}

// [impl:status/fr-005#1]
pub(super) fn next_steps(
    request: &Request,
    gate: &GateReport,
    problems: &[Problem],
) -> Vec<String> {
    if !request.snapshot.project.specify_dir().is_dir() {
        return vec![request.command("init")];
    }
    if gate.summary.requirements == 0 {
        return vec!["/specknit-specify <what you want to build>, in Claude Code".to_string()];
    }
    if problems.is_empty() {
        return vec![request.command("gate")];
    }
    let needs_a_run = |problem: &Problem| {
        matches!(
            problem.code.as_str(),
            "reports.missing"
                | "reports.unusable"
                | "reports.mixed_runs"
                | "tests.outdated"
                | "tests.no_result"
                | "tests.partial_run"
        )
    };
    let mut steps = Vec::new();
    for problem in problems {
        if needs_a_run(problem) {
            steps.push("run the tests, so that there is a current report".to_string());
        }
        steps.push(problem.command.clone());
    }
    let mut known = BTreeSet::new();
    steps.retain(|step| known.insert(step.clone()));
    steps
}
