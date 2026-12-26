//! What is known about a requirement, one kind of evidence at a time.
//!
//! The kinds are no steps: a review is possible without knowing what the test
//! executed. So each one is shown, and none hides a gap in another.

use std::collections::BTreeMap;

use serde::Serialize;

use super::findings::Results;
use super::obligations::Seen;
use super::report::{Check, State};

/// One kind of evidence for one requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    Yes,
    No,
    /// The requirement needs none, such as a test.
    NotNeeded,
    /// Nobody looked, so this is no `No`.
    NotMeasured,
    /// Something kept the gate from finding out.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Evidence {
    /// It is linked to all that it needs.
    pub traced: Proof,
    /// The linked tests passed.
    pub tested: Proof,
    /// One of the tests ran the linked code.
    pub executed: Proof,
    /// A person confirmed that the tests check its scenarios, and nothing
    /// changed since.
    pub reviewed: Proof,
}

/// How many requirements have each answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Proven {
    pub traced: BTreeMap<Proof, usize>,
    pub tested: BTreeMap<Proof, usize>,
    pub executed: BTreeMap<Proof, usize>,
    pub reviewed: BTreeMap<Proof, usize>,
}

impl Proof {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::NotNeeded => "-",
            Self::NotMeasured => "not measured",
            Self::Unknown => "unknown",
        }
    }
}

impl Evidence {
    // [impl:gate/fr-012#1]
    /// What the evaluators found, before a policy demands anything.
    pub(super) fn of(id: &str, results: &Results, seen: &Seen) -> Self {
        let proof = |check| match results.state(id, check) {
            Some(State::Pass) => Proof::Yes,
            Some(State::Error) => Proof::Unknown,
            Some(State::NotApplicable) => Proof::NotNeeded,
            Some(State::Fail | State::NotConfigured) | None => Proof::No,
        };
        let tested = proof(Check::Tests);
        let executed = match &seen.executed {
            _ if tested == Proof::NotNeeded => Proof::NotNeeded,
            Some(executed) if executed.contains(id) => Proof::Yes,
            Some(_) if seen.missed.contains(id) => Proof::No,
            _ => Proof::NotMeasured,
        };
        let reviewed = match proof(Check::Review) {
            Proof::Yes if seen.unreviewed.contains_key(id) => Proof::No,
            // Nobody has to ask for a review, but it is not there.
            Proof::NotNeeded => Proof::No,
            reviewed => reviewed,
        };
        Self {
            traced: proof(Check::Trace),
            tested,
            executed,
            reviewed,
        }
    }
}

impl Proven {
    pub fn count<'a>(evidence: impl Iterator<Item = &'a Evidence>) -> Self {
        let mut proven = Self::default();
        for one in evidence {
            for (counts, proof) in [
                (&mut proven.traced, one.traced),
                (&mut proven.tested, one.tested),
                (&mut proven.executed, one.executed),
                (&mut proven.reviewed, one.reviewed),
            ] {
                *counts.entry(proof).or_default() += 1;
            }
        }
        proven
    }

    /// Each kind with its counts, the same in every output.
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let kinds = [
            ("traced", &self.traced),
            ("tests passed", &self.tested),
            ("execution confirmed", &self.executed),
            ("reviewed", &self.reviewed),
        ];
        let line = |counts: &BTreeMap<Proof, usize>| {
            let is_known = |proof: &Proof| !matches!(proof, Proof::NotMeasured | Proof::NotNeeded);
            if counts.contains_key(&Proof::NotMeasured) && !counts.keys().any(is_known) {
                return Proof::NotMeasured.as_str().to_string();
            }
            let yes = counts.get(&Proof::Yes).copied().unwrap_or_default();
            let others = counts.iter().filter(|(proof, _)| **proof != Proof::Yes);
            let others = others.map(|(proof, count)| {
                let word = match proof {
                    Proof::Yes | Proof::No => "not",
                    Proof::NotNeeded => "need none",
                    Proof::NotMeasured | Proof::Unknown => proof.as_str(),
                };
                format!(", {count} {word}")
            });
            yes.to_string() + &others.collect::<String>()
        };
        kinds.map(|(name, counts)| (name, line(counts))).to_vec()
    }
}
