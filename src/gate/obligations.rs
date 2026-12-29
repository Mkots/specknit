//! What the policy demands of each requirement, held against what was found.
//!
//! Only what is absent matters here. What is there and wrong has a finding
//! already, which no policy and no exemption changes.

use std::collections::{BTreeMap, BTreeSet};

use super::adoption::Recorded;
use super::findings::Results;
use super::report::{Check, Finding, Kind, State};
use crate::policy::{Exempt, Exemption, Policy, Rule, Strength};
use crate::project::CONFIG_FILE;
use crate::trace::Requirement;

/// What the evaluation saw that has no state of its own, by requirement.
#[derive(Default)]
pub struct Seen {
    /// What nobody knows about the tests.
    pub doubts: BTreeMap<String, BTreeSet<String>>,
    /// Scenarios that apply and have no recorded review.
    pub unreviewed: BTreeMap<String, Vec<String>>,
    /// Whether the reviews of all scenarios that name a test for a requirement
    /// are current, by the ID of the requirement and that of the test without a
    /// revision.
    pub reviews: BTreeMap<(String, String), bool>,
    /// Those with a test that ran their code. `None` without any evidence.
    pub executed: Option<BTreeSet<String>>,
    /// Those with a test that did not run their code.
    pub missed: BTreeSet<String>,
}

/// A rule that a requirement does not meet.
struct Gap {
    check: Exempt,
    message: String,
    notes: Vec<String>,
}

/// Add what is missing, and return the exemptions that were needed. `known` has
/// the IDs of the whole project.
pub fn apply(
    policy: &Policy,
    selected: &[&Requirement],
    known: &BTreeSet<String>,
    seen: &Seen,
    recorded: &mut Recorded,
    results: &mut Results,
) -> Vec<Exemption> {
    let mut used = BTreeSet::new();
    let demands_evidence = policy.strength(Rule::RequireExecutionEvidence) != Strength::Off;
    if demands_evidence && seen.executed.is_none() {
        let mut finding = Finding::new(
            "policy.execution",
            Check::Tests,
            "the policy demands execution evidence, and there is none that can be used; \
             verify.evidence.path names its directory",
        );
        finding.kind = Kind::Error;
        results.add(finding, None);
    }
    for item in selected {
        let id = item.id.as_str();
        for gap in gaps(id, seen, results) {
            let strength = policy.strength(gap.check.rule());
            if strength == Strength::Off {
                continue;
            }
            let mut exemptions = policy.exemptions.iter().enumerate();
            let exemption = exemptions
                .find(|(_, exemption)| exemption.check == gap.check && exemption.is_for(id));
            if let Some((index, _)) = exemption {
                used.insert(index);
                results.exempt(id, shown_as(gap.check));
                continue;
            }
            if recorded.excuses(id, gap.check) {
                results.recorded(id, shown_as(gap.check));
                continue;
            }
            let name = gap.check.as_str();
            let mut finding =
                Finding::new(format!("policy.{name}"), shown_as(gap.check), gap.message)
                    .at(&item.file, Some(item.line))
                    .about(Some(id));
            finding.notes = gap.notes;
            let detail = match gap.check {
                Exempt::Dependencies => "unresolved",
                Exempt::Execution => "not_executed",
                _ => "missing",
            };
            results.demand(finding, strength, detail);
        }
    }
    let is_selected =
        |exemption: &Exemption| selected.iter().any(|item| exemption.is_for(&item.id));
    for (index, exemption) in policy.exemptions.iter().enumerate() {
        let (name, check) = (&exemption.requirement, exemption.check);
        let is_active = policy.strength(check.rule()) != Strength::Off;
        let wrong = if !known.iter().any(|id| exemption.is_for(id)) {
            Some(("unknown", "is for a requirement that does not exist"))
        } else if is_active && is_selected(exemption) && !used.contains(&index) {
            Some(("unnecessary", "is not needed; remove it"))
        } else {
            None
        };
        // [impl:policy/fr-007#1]
        let finding = |code: &str, message: &str| {
            let message = format!("the exemption of {name} from {} {message}", check.as_str());
            Finding::new(format!("policy.exemption_{code}"), shown_as(check), message)
                .at(CONFIG_FILE, Some(exemption.line))
        };
        if let Some((code, message)) = wrong {
            results.add(finding(code, message), None);
        }
        if exemption.reason.is_none() {
            let strength = policy.strength(Rule::RequireExemptionReason);
            results.demand(
                finding("without_reason", "has no reason"),
                strength,
                "missing",
            );
        }
    }
    let exemptions = policy.exemptions.iter().enumerate();
    let exemptions = exemptions.filter(|(index, _)| used.contains(index));
    exemptions.map(|(_, exemption)| exemption.clone()).collect()
}

/// The check of the report that a rule belongs to.
pub fn shown_as(check: Exempt) -> Check {
    match check {
        Exempt::Tests | Exempt::Dependencies | Exempt::Execution => Check::Tests,
        Exempt::Scenarios => Check::Scenarios,
        Exempt::Edges => Check::Edges,
        Exempt::Review => Check::Review,
    }
}

// [impl:policy/fr-004#1]
/// What a requirement does not have, whatever the policy says about it.
fn gaps(id: &str, seen: &Seen, results: &Results) -> Vec<Gap> {
    let is_absent = |check| {
        let state = results.state(id, check);
        matches!(state, Some(State::NotConfigured | State::NotApplicable))
    };
    let mut gaps = Vec::new();
    let mut add = |check, message: &str, notes: Vec<String>| {
        gaps.push(Gap {
            check,
            message: message.to_string(),
            notes,
        });
    };
    if is_absent(Check::Tests) {
        add(Exempt::Tests, "it needs no test", Vec::new());
    }
    if let Some(executed) = &seen.executed
        && !executed.contains(id)
    {
        let message = "nothing proves that one of its tests ran its code";
        add(Exempt::Execution, message, Vec::new());
    }
    if let Some(doubts) = seen.doubts.get(id) {
        let message = "it is not known what its tests rely on";
        add(
            Exempt::Dependencies,
            message,
            doubts.iter().cloned().collect(),
        );
    }
    if is_absent(Check::Scenarios) {
        add(
            Exempt::Scenarios,
            "no scenario that applies names it",
            Vec::new(),
        );
    }
    if is_absent(Check::Edges) {
        add(Exempt::Edges, "no edge case names it", Vec::new());
    }
    if let Some(names) = seen.unreviewed.get(id) {
        let notes = names.iter().map(|name| format!("\"{name}\"")).collect();
        add(Exempt::Review, "scenarios have no recorded review", notes);
    } else if is_absent(Check::Review) {
        add(Exempt::Review, "no review is about it", Vec::new());
    }
    gaps
}
