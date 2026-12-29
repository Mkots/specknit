//! How work leaves the hands of its owner: it is handed over, taken back, or on
//! the main branch.

use serde::{Deserialize, Serialize};

use super::rules::{Refusal, own};
use super::state::{Held, Ledger, Owner, State};

// [impl:integration/fr-005-verdict#1]
/// What the main branch got, and who says that it is in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    /// Empty for a change without a task, such as a new specification.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<Closed>,
    /// Why there is no claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The commit of the main branch that the work was checked against. Policy,
    /// members and verifiers are those that it has.
    pub base: String,
    /// The commit that the main branch got.
    pub candidate: String,
    /// The main branch had it already, so nothing kept it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merged: bool,
    /// A digest of the settings of `base`.
    pub policy: String,
    /// A digest of all requirements of `candidate`.
    pub requirements: String,
    pub gate: Verdict,
}

/// A claim that ends with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    pub id: String,
    pub generation: u64,
}

/// The answer of `specknit gate`. There is no entry for any other than a pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    pub result: Passed,
    /// The version of specknit.
    pub specknit: String,
    pub profile: String,
    /// How many requirements were evaluated.
    pub requirements: usize,
    /// How many tests stand for them.
    pub tests: usize,
    /// The machine, a statement.
    pub environment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Passed {
    Pass,
}

/// An entry about the main branch that counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Integrated {
    /// Where the entry is.
    pub place: String,
    /// If this is a verifier, the verdict is attested.
    pub by: Owner,
    pub at: String,
    /// The keys of the tasks.
    pub tasks: Vec<String>,
    #[serde(flatten)]
    pub finish: Finish,
}

impl Finish {
    pub fn title(&self) -> String {
        let ids: Vec<_> = self.claims.iter().map(|claim| claim.id.as_str()).collect();
        match &self.reason {
            Some(reason) if ids.is_empty() => {
                let words: Vec<_> = reason.split_whitespace().collect();
                format!("integrate without a claim: {}", words.join(" "))
            }
            _ => format!("finish {}", ids.join(", ")),
        }
    }
}

// [impl:integration/fr-004#1]
/// Whether the owner can hand the work over. That is possible again with another
/// commit.
pub fn can_submit<'a>(ledger: &'a Ledger, id: &str, owner: &Owner) -> Result<&'a Held, Refusal> {
    own(ledger, id, std::slice::from_ref(owner))
}

// [impl:integration/fr-004-withdraw#1]
/// Whether work that was handed over can go back to its owner. Everybody may do that,
/// like a takeover, and others say why.
pub fn can_withdraw<'a>(
    ledger: &'a Ledger,
    id: &str,
    owner: &Owner,
    has_reason: bool,
) -> Result<&'a Held, Refusal> {
    let held = open(ledger, id)?;
    if held.state != State::Submitted {
        return Err(Refusal::NotSubmitted);
    }
    if !has_reason && !held.is_of(owner) {
        let owner = held.owner.clone();
        return Err(Refusal::NoReason { owner });
    }
    Ok(held)
}

/// Whether somebody can end a claim because its work is on the main branch: the
/// owner, or a verifier for them.
pub fn can_finish<'a>(ledger: &'a Ledger, id: &str, owner: &Owner) -> Result<&'a Held, Refusal> {
    match owner.verifier {
        true => open(ledger, id),
        false => own(ledger, id, std::slice::from_ref(owner)),
    }
}

fn open<'a>(ledger: &'a Ledger, id: &str) -> Result<&'a Held, Refusal> {
    let Some(held) = ledger.find(id) else {
        let claim = id.to_string();
        return Err(Refusal::UnknownClaim { claim });
    };
    match held.is_open() {
        true => Ok(held),
        false => Err(Refusal::Ended {
            claim: Box::new(held.clone()),
        }),
    }
}
