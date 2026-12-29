//! The ledger of claims: who works on which task, and the rules for that.
//!
//! The ledger is a list of entries, and an entry is one change that somebody
//! wrote at once. It is only read from its start and only gets longer. Where it
//! is kept, how it is signed and who was first is decided elsewhere: nothing here
//! knows Git, and `tests/claims.rs` checks that.

mod finish;
mod rules;
mod stale;
mod state;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use finish::{
    Closed, Finish, Integrated, Passed, Verdict, can_finish, can_submit, can_withdraw,
};
pub use rules::{
    Holder, Refusal, Terms, Wanted, can_release, can_take_over, can_widen, own, own_active, renew,
    take,
};
pub use stale::Changed;
pub use state::{Held, Ledger, NotCounted, Owner, State};

/// The format of an entry. A reader refuses every other one, because it cannot
/// know what an unknown entry gives away.
pub const VERSION: u64 = 1;

// [impl:claims/fr-001-entry#1]
/// One change of the ledger, as it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub version: u64,
    /// Chosen by who asks. The same request never has a second entry.
    pub request: String,
    /// Who says so. Whether that is true depends on the signature.
    pub owner: String,
    /// The clock of the writer, which nobody checked.
    pub at: String,
    /// The program that works for the owner, a statement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Where the project is in its repository. Left out for the root.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    #[serde(flatten)]
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Action {
    Take {
        /// The commit of the main branch that the claims were checked against.
        base: String,
        claims: Vec<Claim>,
    },
    /// A claim for a task that somebody has.
    Takeover {
        base: String,
        reason: String,
        /// The ID of the claim that ends.
        replaces: String,
        claim: Claim,
    },
    Release {
        /// IDs.
        claims: Vec<String>,
    },
    /// The owner looked at what changed since, and goes on.
    Renew {
        /// The commit of the main branch that the new inputs are from.
        base: String,
        claims: Vec<Renewal>,
    },
    /// The task needs files that it does not name.
    Widen {
        /// The ID.
        claim: String,
        /// From the root of the repository.
        paths: Vec<String>,
        reason: String,
    },
    /// The work is ready, and somebody else checks and integrates it.
    Submit {
        /// IDs.
        claims: Vec<String>,
        /// The commit with the work.
        candidate: String,
    },
    /// Work that was handed over goes on.
    Withdraw {
        claims: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// The work is on the main branch.
    Finish(Box<Finish>),
}

/// What a claim has instead from now on. Its ID and generation stay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renewal {
    /// The ID of the claim.
    pub id: String,
    /// What the task names now, without what was added to the claim.
    pub paths: Vec<String>,
    pub inputs: Inputs,
}

/// The right to work on one task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub id: String,
    /// `login/T001`: the ID group of the feature and the ID of the task.
    pub task: String,
    /// The first claim of a task has 1, each further one has one more.
    pub generation: u64,
    /// What it may change, from the root of the repository. Empty if the task
    /// does not say it.
    pub paths: Vec<String>,
    pub inputs: Inputs,
}

/// What the work relies on, as it was on the main branch. Who compares it with a
/// later state finds out whether the claim is stale.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    /// A digest of the text of the task.
    pub task: String,
    /// The tasks that it needs, as `login/T001`.
    pub prerequisites: Vec<String>,
    /// The requirements that the task names, and all that these rely on: the ID
    /// without its revision, and the revision with a digest of the text.
    pub requirements: BTreeMap<String, String>,
    /// The files that are bound to one of them, with a digest of the content.
    pub files: BTreeMap<String, String>,
}

impl Entry {
    pub fn to_json(&self) -> String {
        let text = serde_json::to_string_pretty(self);
        text.expect("an entry has only texts and numbers") + "\n"
    }

    /// The error says what is wrong with the text.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        #[derive(Deserialize)]
        struct Head {
            version: u64,
            kind: String,
        }
        let broken = |error: serde_json::Error| ParseError::Broken(error.to_string());
        let head: Head = serde_json::from_str(text).map_err(broken)?;
        let known = [
            "take", "takeover", "release", "renew", "widen", "submit", "withdraw", "finish",
        ];
        if head.version != VERSION || !known.contains(&head.kind.as_str()) {
            return Err(ParseError::Newer(format!(
                "`{}` in version {}",
                head.kind, head.version
            )));
        }
        serde_json::from_str(text).map_err(broken)
    }

    /// The claims that it makes.
    pub fn claims(&self) -> &[Claim] {
        match &self.action {
            Action::Take { claims, .. } => claims,
            Action::Takeover { claim, .. } => std::slice::from_ref(claim),
            Action::Release { .. }
            | Action::Renew { .. }
            | Action::Widen { .. }
            | Action::Submit { .. }
            | Action::Withdraw { .. }
            | Action::Finish(_) => &[],
        }
    }

    /// One line for people.
    pub fn title(&self) -> String {
        let tasks = |claims: &[Claim]| {
            let tasks: Vec<_> = claims.iter().map(|claim| claim.task.as_str()).collect();
            tasks.join(", ")
        };
        let what = match &self.action {
            Action::Take { claims, .. } => format!("take {}", tasks(claims)),
            Action::Takeover { claim, reason, .. } => {
                format!("take over {}: {}", claim.task, one_line(reason))
            }
            Action::Release { claims } => format!("release {}", claims.join(", ")),
            Action::Renew { claims, .. } => {
                let ids: Vec<_> = claims.iter().map(|renewal| renewal.id.as_str()).collect();
                format!("renew {}", ids.join(", "))
            }
            Action::Widen { claim, reason, .. } => format!("widen {claim}: {}", one_line(reason)),
            Action::Submit { claims, .. } => format!("submit {}", claims.join(", ")),
            Action::Withdraw { claims, reason } => {
                let reason = reason.as_deref().map(one_line);
                let reason = reason.map_or(String::new(), |reason| format!(": {reason}"));
                format!("withdraw {}{reason}", claims.join(", "))
            }
            Action::Finish(finish) => finish.title(),
        };
        format!("{}: {what}", self.owner)
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Nobody could have meant it as an entry.
    Broken(String),
    /// Written by another version of specknit, so its meaning is not known.
    Newer(String),
}

/// The name of a task in the whole repository.
pub fn task_key(project: &str, task: &str) -> String {
    if project.is_empty() {
        task.to_string()
    } else {
        format!("{project}:{task}")
    }
}
