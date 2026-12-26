//! `specknit status` and `specknit explain`: where the project stands, and why
//! one requirement has its state.
//!
//! Both only show what the gate, the matrix, the review and the query say, and
//! have no opinion of their own. `problems` counts the findings and derives
//! the next steps, `explain` picks one requirement with its reasons, and
//! `report` shows both.

mod explain;
mod problems;
mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::gate::{self, Check, GateReport, State};
use crate::git::Comparison;
use crate::matrix::{self, Column, Gap, Row};
use crate::project::Project;
use crate::review::{self, Kind, RequirementChange};
use crate::runners::Registry;
use crate::trace::{Requirements, can_be_traced};
use crate::verify::{Input, execution};

pub use explain::{ExplainReport, Explained, Why, explain};
pub use problems::Problem;
pub use report::{Compared, Progress, StatusReport, VERSION};

/// What is compared with if the user names nothing.
pub const DEFAULT_BASE: &str = "origin/main";

pub struct Request<'a> {
    pub project: &'a Project,
    /// Where the project was looked for.
    pub cwd: &'a Path,
    pub config: &'a Config,
    pub runners: &'a Registry,
    pub inputs: &'a [Input],
    /// Set if what the tests executed counts as well.
    pub execution: Option<execution::Settings>,
    /// The revision that the user named.
    pub base: Option<&'a str>,
}

impl Request<'_> {
    /// The report of the gate for the whole project.
    fn gate(&self) -> Result<GateReport> {
        let mut report = gate::gate(&gate::Request {
            project: self.project,
            cwd: self.cwd,
            config: self.config,
            runners: self.runners,
            inputs: self.inputs,
            execution: self.execution.clone(),
            trusted_base: None,
            base: None,
            revision_base: None,
        });
        // `changes` compares the texts, whatever the policy demands. Weaker
        // checks are a matter of the gate of a pull request.
        let is_known = |finding: &gate::Finding| {
            !matches!(finding.code.as_str(), "revision.no_base" | "policy.no_base")
        };
        report.findings.retain(is_known);
        report.warnings.retain(is_known);
        let mut findings = report.findings.iter();
        match findings.find(|finding| finding.code == "project.unusable") {
            Some(finding) => {
                let lines = std::iter::once(&finding.message).chain(&finding.notes);
                let lines: Vec<&str> = lines.map(String::as_str).collect();
                Err(Error::usage(lines.join("\n")))
            }
            None => Ok(report),
        }
    }

    // [impl:status/fr-004#1]
    /// The changes since the base. The default one need not exist, and then
    /// the result says why nothing is known.
    fn changes(&self, after: &Requirements) -> Result<(Compared, Vec<RequirementChange>)> {
        let base = self.base.unwrap_or(DEFAULT_BASE);
        let compared = Comparison::new(self.project, base)
            .and_then(|comparison| review::compare(self.project, comparison, after, can_be_traced));
        let unknown = match compared {
            Ok(compared) => {
                let known = Compared {
                    base: base.to_string(),
                    unknown: None,
                };
                return Ok((known, compared.review.changes));
            }
            Err(error) if self.base.is_some() => return Err(error),
            Err(error) => error.to_string(),
        };
        let unknown = Compared {
            base: base.to_string(),
            unknown: Some(unknown),
        };
        Ok((unknown, Vec::new()))
    }

    /// `specknit` with these arguments and the profile in use.
    fn command(&self, args: &str) -> String {
        match self.config.profile {
            crate::config::Profile::Local => format!("specknit {args}"),
            profile => format!("specknit --profile {} {args}", profile.as_str()),
        }
    }
}

/// Put together what the other commands say about the whole project.
pub fn status(request: &Request) -> Result<StatusReport> {
    let gate = request.gate()?;
    let requirements = Requirements::load(request.project)?;
    let all = (0..requirements.items.len()).collect();
    // The gate knows the results. The rows are only about the links.
    let (project, cwd) = (request.project, request.cwd);
    let (rows, _) = matrix::rows(project, cwd, &requirements, all, request.runners, &[], None)?;
    let (compared, changes) = request.changes(&requirements)?;
    let edited: BTreeSet<String> = changes
        .iter()
        .filter(|change| change.kind == Kind::Edited)
        .map(|change| change.current().id.clone())
        .collect();
    let problems = problems::problems(request, &gate, &rows, &edited, &compared.base);
    let next_steps = problems::next_steps(request, &gate, &problems);
    Ok(StatusReport {
        version: VERSION,
        profile: request.config.profile,
        requirements: gate.summary.requirements,
        implemented: implemented(&rows),
        verified: checked(&gate, Check::Tests),
        reviewed: checked(&gate, Check::Review),
        compared,
        problems,
        warnings: gate.warnings.len(),
        next_steps,
    })
}

const NOT_IMPLEMENTED: [Gap; 4] = [
    Gap::MissingDesign,
    Gap::OutdatedDesign,
    Gap::MissingImplementation,
    Gap::OutdatedImplementation,
];

// [impl:status/fr-001#1]
/// By ID, because one can be defined twice.
fn implemented(rows: &[Row]) -> Progress {
    let mut by_id: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
    for row in rows {
        let is_open = NOT_IMPLEMENTED.iter().any(|gap| row.gaps.contains(gap));
        let is_needed = is_open || row.implementation != Column::NotNeeded;
        let (open, needed) = by_id.entry(&row.id).or_default();
        *open |= is_open;
        *needed |= is_needed;
    }
    let count = |wanted: fn(&(bool, bool)) -> bool| by_id.values().filter(|r| wanted(r)).count();
    Progress {
        done: Some(count(|(open, needed)| *needed && !open)),
        open: count(|(open, _)| *open),
        not_needed: count(|(_, needed)| !needed),
        unknown: 0,
    }
}

// [impl:status/fr-002#1]
/// How far a check of the gate is. If it knows nothing, there is no number.
fn checked(gate: &GateReport, check: Check) -> Progress {
    let states = gate.summary.checks.get(&check);
    let count = |state| {
        let count = states.and_then(|states| states.get(&state));
        count.copied().unwrap_or_default()
    };
    let (done, unknown) = (count(State::Pass), count(State::Error));
    Progress {
        done: (done > 0 || unknown == 0).then_some(done),
        open: count(State::Fail) + count(State::NotConfigured),
        not_needed: count(State::NotApplicable),
        unknown,
    }
}
