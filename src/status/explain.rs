//! One requirement with the reasons for the state of each check.

use std::collections::BTreeSet;

use serde::Serialize;

use super::report::VERSION;
use super::{Compared, Request};
use crate::adoption::RECORD;
use crate::cli::review_settings;
use crate::config::Profile;
use crate::edges;
use crate::error::{Error, Result};
use crate::feature::{self, FeatureReport};
use crate::gate::{self, Check, Checked, Finding, GateReport, Kind, State};
use crate::memory::Decision;
use crate::project::CONFIG_FILE;
use crate::query::{self, Target};
use crate::review::RequirementChange;
use crate::scenarios::{self, Evidence, Review, Scenario, Settings};
use crate::trace::{Requirement, Requirements};
use crate::verify::{Shared, TestState};

/// The outcome is always clean, whatever the states are.
#[derive(Debug, Serialize)]
pub struct ExplainReport {
    pub version: u32,
    pub profile: Profile,
    pub requirement: Requirement,
    pub decisions: Vec<Decision>,
    pub checks: Vec<Explained>,
    pub compared: Compared,
    /// Since the base. `None` if there is none, or if nobody knows.
    pub change: Option<RequirementChange>,
}

#[derive(Debug, Serialize)]
pub struct Explained {
    pub check: Check,
    pub state: State,
    /// The word of the evaluator, as in the gate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<&'static str>,
    /// At least one.
    pub reasons: Vec<Why>,
}

/// Paths start at the root of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Why {
    pub message: String,
    pub file: String,
    /// `None` if it is about the whole file or directory.
    pub line: Option<usize>,
    /// More about it, one line each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl Why {
    fn new(message: impl Into<String>, file: &str, line: usize) -> Self {
        Self {
            message: message.into(),
            file: file.to_string(),
            line: Some(line),
            notes: Vec::new(),
        }
    }

    /// `other` is the place of the requirement, for a finding without one.
    fn of(finding: &Finding, other: &Requirement) -> Self {
        let changes = finding.changes.iter().flat_map(|change| change.lines());
        let (file, line) = match &finding.file {
            Some(file) => (file, finding.line),
            None => (&other.file, Some(other.line)),
        };
        Self {
            message: finding.message.clone(),
            file: file.clone(),
            line,
            notes: finding.notes.iter().cloned().chain(changes).collect(),
        }
    }

    pub(super) fn place(&self) -> String {
        match self.line {
            Some(line) => format!("{}:{line}", self.file),
            None => self.file.clone(),
        }
    }
}

// [impl:status/fr-007#1]
pub fn explain(request: &Request, name: &str) -> Result<ExplainReport> {
    let shared = Shared::new(request.project, request.runners, request.inputs);
    let requirements = shared.requirements()?;
    let item = one(requirements, name)?;
    let gate = request.gate()?;
    let mut evaluated = gate.requirements.iter();
    let evaluated = evaluated.find(|evaluated| evaluated.id == item.id);
    let evaluated = evaluated
        .ok_or_else(|| Error::usage(format!("{} changed while it was evaluated", item.id)))?;
    let evidence = Collected::load(request, &shared, item)?;
    let checks = evaluated.checks.iter().map(|(check, checked)| Explained {
        check: *check,
        state: checked.state,
        detail: checked.detail,
        reasons: evidence.reasons(&gate, *check, checked),
    });
    let checks = checks.collect();
    let (compared, changes) = request.changes(requirements)?;
    let mut changes = changes.into_iter();
    let change = changes.find(|change| {
        let after = change.after.as_ref();
        after.is_some_and(|after| after.id == item.id)
    });
    let target = Target::Name(item.id.clone());
    let query = query::query(
        request.project,
        request.cwd,
        &target,
        query::Options::default(),
    )?;
    Ok(ExplainReport {
        version: VERSION,
        profile: request.config.profile,
        requirement: item.clone(),
        decisions: query.decisions,
        checks,
        compared,
        change,
    })
}

/// The only requirement with a name.
fn one<'a>(requirements: &'a Requirements, name: &str) -> Result<&'a Requirement> {
    let found = requirements.named(name)?;
    let item = &requirements.items[found[0]];
    if requirements.graph.is_design(found[0]) {
        let id = &item.id;
        return Err(Error::usage(format!(
            "{id} is a design item; explain the requirement that it belongs to, which \
             `specknit query {id} --downstream` shows"
        )));
    }
    let ids = found.iter().map(|&at| requirements.items[at].id.as_str());
    let ids: BTreeSet<&str> = ids.collect();
    if ids.len() > 1 {
        let ids: Vec<&str> = ids.into_iter().collect();
        return Err(Error::usage(format!(
            "\"{name}\" is defined at several revisions; name one of {}",
            ids.join(", ")
        )));
    }
    Ok(item)
}

/// What the evaluators say about the requirement, also if it is good.
struct Collected<'a> {
    item: &'a Requirement,
    /// Each tagged test with its state and the reports.
    tests: Vec<Why>,
    /// `None` if the requirement belongs to no feature.
    feature: Option<FeatureReport>,
    has_scenarios: bool,
    has_edges: bool,
    /// Empty if the document cannot be read, which is a finding.
    scenarios: Vec<Scenario>,
    cases: Vec<edges::Case>,
}

impl<'a> Collected<'a> {
    fn load(request: &Request, shared: &Shared, item: &'a Requirement) -> Result<Self> {
        let inspection = shared.inspection()?;
        let tests = item.links.iter().filter(|link| link.is_test());
        let tests = tests.filter_map(|link| {
            let place = link.place();
            let mut tags = inspection.tags.iter();
            let found = tags.find(|found| {
                let tag = &found.tag;
                (tag.id.as_str(), tag.file.as_str(), tag.line) == place
            })?;
            let state = match found.state {
                TestState::NoResult => "has no result",
                TestState::Unresolved => "leads to no result",
                TestState::Outdated => "has an outdated result",
                state => state.as_str(),
            };
            let mut why = Why::new(format!("{} {state}", link.id), &link.file, link.line);
            why.notes
                .extend(found.results.iter().map(|file| format!("in {file}")));
            Some(why)
        });
        let mut collected = Self {
            item,
            tests: tests.collect(),
            feature: None,
            has_scenarios: false,
            has_edges: false,
            scenarios: Vec::new(),
            cases: Vec::new(),
        };
        let Some(status) = feature_of(request, item) else {
            return Ok(collected);
        };
        let exists = |name: &str| {
            let dir = request.project.root().join(&status.feature_directory);
            dir.join(name).exists()
        };
        collected.has_scenarios = exists("scenarios.md");
        collected.has_edges = exists("edges.md");
        let only = BTreeSet::from([item.id.clone()]);
        let settings = Settings {
            only: Some(&only),
            ignore_records: scenarios::check_records(request.project, &status).is_err(),
            ..review_settings(request.config)
        };
        let is_own = |id: &str| id == item.id;
        // A document that cannot be read is a finding of the gate.
        if let Ok(found) = scenarios::of_feature(shared, &status, settings) {
            let mut found = found.map_or_else(Vec::new, |report| report.scenarios);
            found.retain(|scenario| scenario.requirement.as_ref().is_some_and(|r| is_own(&r.id)));
            collected.scenarios.clone_from(&found);
            let key = Some(item.key.as_str());
            if collected.has_edges
                && let Ok(report) = edges::of_feature(shared, status.clone(), key, found)
            {
                collected.cases = report.cases;
            }
        }
        collected.feature = Some(status);
        Ok(collected)
    }

    // [impl:status/fr-008#1]
    fn reasons(&self, gate: &GateReport, check: Check, checked: &Checked) -> Vec<Why> {
        let id = Some(self.item.id.as_str());
        let own = |findings: &[Finding]| -> Vec<Why> {
            let own = findings
                .iter()
                .filter(|finding| finding.check == check && finding.requirement.as_deref() == id);
            own.map(|finding| Why::of(finding, self.item)).collect()
        };
        let mut reasons = own(&gate.findings);
        if reasons.is_empty() {
            reasons = self.of_policy(gate, check);
            reasons.extend(self.of_record(checked));
            reasons.extend(own(&gate.warnings));
            // What the policy says about something absent is the whole reason.
            let is_absent = matches!(checked.state, State::NotApplicable | State::NotConfigured);
            if reasons.is_empty() || !is_absent {
                reasons.extend(match checked.state {
                    State::Fail | State::Error => self.of_project(gate, check, checked.state),
                    _ => self.of_state(check, checked.state),
                });
            }
        }
        if reasons.is_empty() {
            let word = checked.detail.unwrap_or(checked.state.as_str());
            let check = check.as_str();
            reasons.push(self.here(format!("the gate says {word} for the check {check}")));
        }
        reasons
    }

    // [impl:status/fr-009#1]
    /// The exemptions of the requirement that the gate used.
    fn of_policy(&self, gate: &GateReport, check: Check) -> Vec<Why> {
        let exemptions = gate.exemptions.iter().filter(|exemption| {
            exemption.is_for(&self.item.id) && gate::shown_as(exemption.check) == check
        });
        let exemptions = exemptions.map(|exemption| {
            let reason = exemption.reason.as_deref().unwrap_or("no reason given");
            let message = format!("exempt from {}: {reason}", exemption.check.as_str());
            Why::new(message, CONFIG_FILE, exemption.line)
        });
        exemptions.collect()
    }

    /// The gap is older than specknit in this project.
    fn of_record(&self, checked: &Checked) -> Option<Why> {
        let is_recorded = checked.detail == Some("recorded");
        is_recorded.then(|| Why {
            message: "it was missing before, and is a recorded gap".to_string(),
            file: RECORD.to_string(),
            line: None,
            notes: Vec::new(),
        })
    }

    fn here(&self, message: impl Into<String>) -> Why {
        Why::new(message, &self.item.file, self.item.line)
    }

    /// Without a finding of its own, the reason is one about the feature or
    /// the whole project, or a link that is missing.
    fn of_project(&self, gate: &GateReport, check: Check, state: State) -> Vec<Why> {
        if check == Check::Tests && state == State::Fail {
            let missing = self.item.missing.iter();
            let missing = missing.filter(|need| need.starts_with("test:"));
            return missing
                .map(|need| self.here(format!("{need} does not exist")))
                .collect();
        }
        let feature = self.feature.as_ref();
        let feature = feature.map(|feature| feature.feature_directory.as_str());
        let is_reason = |finding: &&Finding| {
            let is_near = || {
                let file = finding.file.as_deref();
                file.zip(feature)
                    .is_some_and(|(file, dir)| std::path::Path::new(file).starts_with(dir))
            };
            finding.requirement.is_none()
                && match check {
                    Check::Tests => finding.check == check && finding.kind == Kind::Error,
                    // one broken document is in the way of several checks
                    _ => finding.check >= Check::Scenarios && is_near(),
                }
        };
        let findings = gate.findings.iter().filter(is_reason);
        let same = findings.clone().any(|finding| finding.check == check);
        let findings = findings.filter(|finding| !same || finding.check == check);
        findings
            .map(|finding| Why::of(finding, self.item))
            .collect()
    }

    /// Why a check is good, or has nothing to say.
    fn of_state(&self, check: Check, state: State) -> Vec<Why> {
        let is_good = state == State::Pass;
        match check {
            Check::Trace => {
                let links = self.item.links.iter();
                let links = links
                    .map(|link| Why::new(format!("linked to {}", link.id), &link.file, link.line));
                let mut reasons: Vec<Why> = links.collect();
                if reasons.is_empty() {
                    reasons.push(self.here("everything that it needs exists"));
                }
                reasons
            }
            Check::Tests if is_good => self.tests.clone(),
            Check::Tests => vec![self.here("it needs no test")],
            Check::Scenarios => match self.document("scenarios.md", self.has_scenarios) {
                Ok(file) => self.of_scenarios(&file, is_good),
                Err(why) => vec![why],
            },
            Check::Edges => match self.document("edges.md", self.has_edges) {
                Ok(file) => self.of_cases(&file),
                Err(why) => vec![why],
            },
            Check::Review => match self.document("scenarios.md", self.has_scenarios) {
                Ok(file) => self.of_reviews(&file, is_good),
                Err(why) => vec![why],
            },
        }
    }

    /// The path of a document of the feature, or that there is none.
    fn document(&self, name: &str, exists: bool) -> std::result::Result<String, Why> {
        match &self.feature {
            Some(feature) if exists => Ok(format!("{}/{name}", feature.feature_directory)),
            Some(feature) => {
                let dir = &feature.feature_directory;
                Err(self.here(format!("{dir} has no {name}, and no setting demands it")))
            }
            None => Err(self.here(format!("it belongs to no feature that could have a {name}"))),
        }
    }

    fn of_scenarios(&self, file: &str, is_good: bool) -> Vec<Why> {
        let wanted = if is_good {
            Evidence::Passed
        } else {
            Evidence::NotApplicable
        };
        let scenarios = self.scenarios.iter().filter(|s| s.evidence == wanted);
        let scenarios = scenarios.map(|scenario| {
            let state = match is_good {
                true => "passed",
                false => "does not apply",
            };
            Why::new(
                format!("\"{}\" {state}", scenario.name),
                file,
                scenario.line,
            )
        });
        let mut reasons: Vec<Why> = scenarios.collect();
        if reasons.is_empty() {
            reasons.push(self.here(format!("{file} names no outcome of it")));
        }
        reasons
    }

    fn of_cases(&self, file: &str) -> Vec<Why> {
        let mut reasons = Vec::new();
        for case in &self.cases {
            let message = format!("\"{}\" is {}", case.name, case.state.as_str());
            // A case can also come from the scenarios only.
            match (case.line, &case.scenario) {
                (Some(line), _) => reasons.push(Why::new(message, file, line)),
                (None, Some(scenario)) => {
                    let file = file.replace("edges.md", "scenarios.md");
                    reasons.push(Why::new(message, &file, scenario.line));
                }
                (None, None) => {}
            }
        }
        if reasons.is_empty() {
            reasons.push(self.here(format!("{file} names no edge case of it")));
        }
        reasons
    }

    fn of_reviews(&self, file: &str, is_good: bool) -> Vec<Why> {
        let is_current = |review: &Option<Review>| review.as_ref().is_some_and(Review::is_current);
        let mut reasons = Vec::new();
        for scenario in &self.scenarios {
            let name = &scenario.name;
            if is_good && is_current(&scenario.review) {
                let message = format!("the review of \"{name}\" is current");
                reasons.push(Why::new(message, file, scenario.line));
            } else if !is_good && scenario.evidence != Evidence::NotApplicable {
                let message =
                    format!("nobody recorded a review of \"{name}\", and no setting demands it");
                reasons.push(Why::new(message, file, scenario.line));
            }
        }
        if reasons.is_empty() {
            reasons.push(self.here(format!("{file} names no outcome of it to review")));
        }
        reasons
    }
}

/// The feature whose ID group the requirement has.
fn feature_of(request: &Request, item: &Requirement) -> Option<FeatureReport> {
    let path = item.key.strip_prefix("req:")?;
    let (group, _) = path.split_once('/')?;
    let mut features = request.project.features().ok()?.into_iter();
    let found = features.find(|feature| feature.group.as_deref() == Ok(group))?;
    let name = request.project.relative(&found.dir);
    feature::status(request.project, Some(&name)).ok()
}
