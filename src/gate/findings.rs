//! From what the evaluators say to findings and to the state of each check.

use std::collections::BTreeMap;

use super::report::{Check, Checked, Finding, Kind, State};
use crate::edges::{Case, State as EdgeState};
use crate::policy::Strength;
use crate::scenarios::{Evidence, Review, ReviewState, Scenario};
use crate::trace::{Defect, Requirement};
use crate::verify::{InspectedTag, TestState};

/// The states of the selected requirements by ID, and every finding.
#[derive(Default)]
pub struct Results {
    pub states: BTreeMap<String, BTreeMap<Check, Checked>>,
    pub findings: Vec<Finding>,
    pub warnings: Vec<Finding>,
}

impl Results {
    pub fn select(&mut self, id: &str) {
        let states = Check::ALL.map(|check| (check, Checked::of(State::NotConfigured)));
        self.states.insert(id.to_string(), states.into());
    }

    pub fn state(&self, id: &str, check: Check) -> Option<State> {
        Some(self.states.get(id)?.get(&check)?.state)
    }

    /// The worst state of a check counts.
    pub fn mark(&mut self, id: &str, check: Check, state: State, detail: Option<&'static str>) {
        let Some(states) = self.states.get_mut(id) else {
            return;
        };
        let now = states.entry(check).or_insert(Checked::of(state));
        if state > now.state || (state == now.state && now.detail.is_none()) {
            *now = Checked { state, detail };
        }
    }

    /// Add a finding, which also decides about the check of its requirement.
    pub fn add(&mut self, finding: Finding, detail: Option<&'static str>) {
        if let Some(id) = finding.requirement.clone() {
            let state = match finding.kind {
                Kind::Defect | Kind::Warning => State::Fail,
                Kind::Error => State::Error,
            };
            self.mark(&id, finding.check, state, detail);
        }
        self.findings.push(finding);
    }

    // [impl:policy/fr-005#1]
    /// Add something that a rule of the policy misses.
    pub fn demand(&mut self, mut finding: Finding, strength: Strength, detail: &'static str) {
        match strength {
            Strength::Off => {}
            Strength::Warning => {
                finding.kind = Kind::Warning;
                self.warnings.push(finding);
            }
            Strength::Error => self.add(finding, Some(detail)),
        }
    }

    // [impl:policy/fr-006#1]
    /// The requirement goes without what a rule demands.
    pub fn exempt(&mut self, id: &str, check: Check) {
        self.mark(id, check, State::NotApplicable, Some("exempt"));
    }

    /// What a rule demands was missing before the project adopted specknit.
    pub fn recorded(&mut self, id: &str, check: Check) {
        self.mark(id, check, State::NotApplicable, Some("recorded"));
    }

    pub fn trace(&mut self, defects: &[Defect]) {
        for defect in defects {
            let message = match &defect.item {
                Some(item) => format!("{item} is {}", defect.message),
                None => defect.message.clone(),
            };
            let finding = Finding::new(format!("trace.{}", defect.kind), Check::Trace, message)
                .at(&defect.file, Some(defect.line))
                .about(defect.requirement.as_deref());
            self.add(finding, None);
        }
    }

    // [impl:gate/fr-004#1]
    /// The tests of a requirement. `lost` says why there may be a result that
    /// nobody can see, and `outdated` why one does not count.
    pub fn tests(
        &mut self,
        requirement: &Requirement,
        tags: &[&InspectedTag],
        lost: impl Fn(&InspectedTag) -> bool,
        outdated: impl Fn(&InspectedTag) -> Option<String>,
    ) {
        let id = requirement.id.as_str();
        if requirement
            .missing
            .iter()
            .any(|need| need.starts_with("test:"))
        {
            // the trace has a finding for it
            self.mark(id, Check::Tests, State::Fail, Some("missing"));
        } else if tags.is_empty() {
            self.mark(id, Check::Tests, State::NotApplicable, None);
        }
        for found in tags {
            let tag = &found.tag;
            let old = outdated(found);
            let (code, detail) = match found.state {
                TestState::Passed if old.is_some() => ("outdated", "outdated"),
                TestState::Passed if found.reason.is_none() => {
                    self.mark(id, Check::Tests, State::Pass, None);
                    continue;
                }
                TestState::Passed => ("unproven", "unproven"),
                TestState::Failed => ("failed", "failed"),
                TestState::Flaky => ("flaky", "flaky"),
                TestState::Skipped => ("skipped", "skipped"),
                TestState::Outdated => ("outdated", "outdated"),
                TestState::NoResult => ("no_result", "no_result"),
                TestState::Unresolved => ("unresolved", "unresolved"),
            };
            if matches!(found.state, TestState::NoResult | TestState::Unresolved) && lost(found) {
                // one finding about the report is enough
                self.mark(id, Check::Tests, State::Error, Some("unknown"));
                continue;
            }
            let state = match detail {
                "no_result" => "has no result",
                "unproven" | "unresolved" => "is not proven by the results",
                "outdated" => "has only an outdated result",
                "skipped" => "was skipped",
                "flaky" => "passed only when it was repeated",
                _ => "failed",
            };
            let mut finding = Finding::new(
                format!("tests.{code}"),
                Check::Tests,
                format!("{} {state}", tag.id),
            )
            .at(&tag.file, Some(tag.line))
            .about(Some(id));
            finding.notes.extend(found.reason.clone());
            finding.notes.extend(old);
            if detail != "outdated" {
                let tests = found.tests.iter().filter(|test| !test.passed());
                finding.notes.extend(tests.map(|test| test.line()));
            }
            self.add(finding, Some(detail));
        }
    }

    // [impl:gate/fr-005#1]
    pub fn scenario(&mut self, file: &str, scenario: &Scenario) {
        let requirement = scenario.requirement.as_ref();
        let requirement = requirement.map(|requirement| requirement.id.as_str());
        let (code, state) = match scenario.evidence {
            Evidence::Passed => ("", State::Pass),
            Evidence::NotApplicable => ("", State::NotApplicable),
            Evidence::Open => ("open", State::Fail),
            Evidence::Unclear => ("unclear", State::Fail),
            Evidence::Undecided => ("undecided", State::Fail),
        };
        if state != State::Fail {
            if let Some(id) = requirement {
                self.mark(id, Check::Scenarios, state, None);
            }
            return;
        }
        let name = &scenario.name;
        let mut finding = Finding::new(
            format!("scenarios.{code}"),
            Check::Scenarios,
            format!("\"{name}\" is {code}"),
        )
        .at(file, Some(scenario.line))
        .about(requirement);
        finding.notes.clone_from(&scenario.notes);
        // Without its results, nobody knows whether it is a defect.
        if code == "open"
            && let Some(id) = requirement
            && self.state(id, Check::Tests) == Some(State::Error)
        {
            finding.kind = Kind::Error;
        }
        self.add(finding, Some(code));
    }

    pub fn edge(&mut self, file: &str, case: &Case) {
        let requirement = case.requirement.as_ref();
        let requirement = requirement.map(|requirement| requirement.id.as_str());
        let word = match case.state {
            EdgeState::Covered => "covered",
            EdgeState::Missing => "missing",
            EdgeState::Unresolved => "unresolved",
            EdgeState::Dismissed => "dismissed",
            EdgeState::NotApplicable => "not_applicable",
        };
        if case.is_settled() {
            if let Some(id) = requirement {
                self.settled(id, word);
            }
            return;
        }
        let settled = !matches!(case.state, EdgeState::Missing | EdgeState::Unresolved);
        let word = match settled {
            true if case.needs_another_look => "outdated",
            true => "unresolved",
            false => word,
        };
        let finding = Finding::new(
            format!("edges.{word}"),
            Check::Edges,
            format!("\"{}\" is {word}", case.name),
        );
        // A case can also come from the scenarios only.
        let finding = match (case.line, &case.scenario) {
            (Some(line), _) => finding.at(file, Some(line)),
            (None, Some(scenario)) => {
                let file = file.replace("edges.md", "scenarios.md");
                finding.at(&file, Some(scenario.line))
            }
            (None, None) => finding,
        };
        let mut finding = finding.about(requirement);
        finding.notes.clone_from(&case.notes);
        if case.needs_another_look {
            finding.notes.push(
                "the requirement is not the one that the decision was made for; look at it again"
                    .to_string(),
            );
        }
        self.add(finding, Some(word));
    }

    /// Of several settled cases, a covered one says the most.
    fn settled(&mut self, id: &str, word: &'static str) {
        self.mark(id, Check::Edges, State::Pass, Some(word));
        let edges = self.states.get_mut(id);
        let edges = edges.and_then(|states| states.get_mut(&Check::Edges));
        if let Some(edges) = edges.filter(|edges| edges.state == State::Pass)
            && word == "covered"
        {
            edges.detail = Some(word);
        }
    }

    // [impl:gate/fr-006#1]
    /// The review of a scenario, which counts if it is recorded or `required`.
    pub fn review(&mut self, file: &str, scenario: &Scenario, review: &Review, required: bool) {
        let requirement = scenario.requirement.as_ref();
        let requirement = requirement.map(|requirement| requirement.id.as_str());
        if review.is_current() {
            if let Some(id) = requirement {
                self.mark(id, Check::Review, State::Pass, Some("current"));
            }
            return;
        }
        if !review.recorded && !required {
            return;
        }
        let name = &scenario.name;
        let (word, message, advice) = match review.state {
            ReviewState::Missing => (
                "missing",
                format!("nobody recorded a review of \"{name}\""),
                "Review its tests with `specknit scenarios approve`.",
            ),
            ReviewState::Unverifiable => (
                "unverifiable",
                format!("nobody knows whether the review of \"{name}\" is current"),
                "",
            ),
            ReviewState::Stale | ReviewState::Current => (
                "stale",
                format!("the review of \"{name}\" is about something else than now"),
                "Look at the changes, and renew the review if the tests still check the outcome.",
            ),
        };
        let mut finding = Finding::new(format!("review.{word}"), Check::Review, message)
            .at(file, Some(scenario.line))
            .about(requirement);
        finding.changes.clone_from(&review.changes);
        finding.notes.clone_from(&review.reasons);
        if !advice.is_empty() {
            finding.notes.push(advice.to_string());
        }
        self.add(finding, Some(word));
    }
}
