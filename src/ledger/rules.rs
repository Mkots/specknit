//! Who may claim what. The callers decide with the newest ledger, and again if
//! somebody else was faster.

use std::collections::BTreeSet;

use serde::Serialize;

use super::state::{Held, Ledger, Owner, State};
use crate::files::{covers, overlap};

/// A task that somebody wants, as the main branch has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// See [`super::task_key`].
    pub key: String,
    /// From the root of the repository. Empty if nobody can tell what it
    /// changes: then it is claimed alone.
    pub paths: Vec<String>,
}

/// Why a claim is not possible, or cannot end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum Refusal {
    /// The plan on the main branch does not allow it.
    NotReady {
        message: String,
    },
    #[serde(rename = "already-claimed")]
    Claimed {
        by: Box<Held>,
    },
    Overlap {
        path: String,
        with: Holder,
    },
    /// This task or the other one names no files.
    Alone {
        with: Holder,
    },
    Limit {
        max_active: usize,
        active: usize,
    },
    /// Another task of the same request was refused.
    NotAll,
    /// The request was carried out before, without this task.
    RefusedBefore,
    NotClaimed,
    UnknownClaim {
        claim: String,
    },
    Ended {
        claim: Box<Held>,
    },
    OtherOwner {
        owner: Owner,
    },
    /// It is about a task of another project in the repository.
    OtherProject {
        project: String,
    },
    /// The claim has no paths, so it may change anything.
    Everything,
    /// The claim that was to be replaced is no longer the current one.
    Changed {
        by: Box<Held>,
    },
}

/// Who is in the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Holder {
    pub task: String,
    /// `None` for another task of the same request.
    pub owner: Option<Owner>,
}

impl Holder {
    fn text(&self) -> String {
        match &self.owner {
            Some(owner) => format!("{} of {}", self.task, owner.name),
            None => format!("{} in the same request", self.task),
        }
    }
}

impl Refusal {
    pub fn text(&self) -> String {
        match self {
            Self::NotReady { message } => message.clone(),
            Self::Claimed { by } => {
                let (owner, claim) = (&by.owner.name, &by.claim);
                format!("claimed by {owner} since {}, as {}", by.at, claim.id)
            }
            Self::Overlap { path, with } => format!("shares {path} with {}", with.text()),
            Self::Alone { with } => format!(
                "one of the tasks names no files, so it cannot run next to {}",
                with.text()
            ),
            Self::Limit { max_active, active } => format!(
                "you have {active} active claims, and coordination.max_active is {max_active}"
            ),
            Self::NotAll => "another task was refused, and --all-or-nothing is set".to_string(),
            Self::RefusedBefore => {
                "it was refused when the request was carried out; ask again with a new request"
                    .to_string()
            }
            Self::NotClaimed => "nobody has it; use `specknit claim take`".to_string(),
            Self::UnknownClaim { claim } => format!("the ledger has no claim {claim}"),
            Self::Ended { claim } => {
                let id = &claim.claim.id;
                match &claim.superseded_by {
                    Some(new) => format!("{id} was taken over, the task belongs to {new} now"),
                    None => format!("{id} was released"),
                }
            }
            Self::OtherOwner { owner } => {
                let name = &owner.name;
                format!("it belongs to {name}; use `specknit claim takeover`")
            }
            Self::OtherProject { project } => {
                let place = if project.is_empty() {
                    "the root of the repository"
                } else {
                    project
                };
                format!("its project is in {place}; run the command there")
            }
            Self::Everything => {
                "its task names no files, so the claim may change any file already".to_string()
            }
            Self::Changed { by } => {
                format!("{} was faster and has it as {}", by.owner.name, by.claim.id)
            }
        }
    }
}

/// The settings and facts that are the same for all tasks of a request.
pub struct Terms<'a> {
    pub owner: &'a Owner,
    pub max_active: Option<usize>,
    /// Keys of tasks that are finished on the main branch. Their claims hold
    /// nothing any more.
    pub done: &'a BTreeSet<String>,
}

// [impl:claims/fr-003#1]
// [impl:claims/fr-004#1]
// [impl:claims/fr-005#1]
/// Which of the tasks can be claimed now, in the order in which they are asked for.
/// A task that is taken here stands in the way of the next ones.
pub fn take(
    ledger: &Ledger,
    wanted: &[Result<Wanted, Refusal>],
    terms: &Terms,
    all_or_nothing: bool,
) -> Vec<Result<(), Refusal>> {
    let mut taken: Vec<&Wanted> = Vec::new();
    let holding: Vec<&Held> = holding(ledger, terms.done).collect();
    let own = holding.iter();
    let mut active = own
        .filter(|held| held.owner.name == terms.owner.name)
        .count();
    let answers = wanted.iter().map(|wanted| {
        let wanted = wanted.as_ref().map_err(Refusal::clone)?;
        if let Some(held) = ledger.active(&wanted.key) {
            let by = Box::new(held.clone());
            return Err(Refusal::Claimed { by });
        }
        free_beside(wanted, &holding, &taken)?;
        if let Some(max_active) = terms.max_active.filter(|max| active >= *max) {
            return Err(Refusal::Limit { max_active, active });
        }
        active += 1;
        taken.push(wanted);
        Ok(())
    });
    let mut answers: Vec<Result<(), Refusal>> = answers.collect();
    if all_or_nothing && answers.iter().any(Result::is_err) {
        for answer in answers.iter_mut().filter(|answer| answer.is_ok()) {
            *answer = Err(Refusal::NotAll);
        }
    }
    answers
}

/// The claims that keep others away.
fn holding<'a>(ledger: &'a Ledger, done: &BTreeSet<String>) -> impl Iterator<Item = &'a Held> {
    ledger
        .all_active()
        .filter(|held| !done.contains(&held.key()))
}

fn free_beside(wanted: &Wanted, holding: &[&Held], taken: &[&Wanted]) -> Result<(), Refusal> {
    let holding = holding.iter().map(|held| {
        let task = held.key();
        let owner = Some(held.owner.clone());
        (Holder { task, owner }, &held.claim.paths)
    });
    let taken = taken.iter().map(|taken| {
        let task = taken.key.clone();
        (Holder { task, owner: None }, &taken.paths)
    });
    for (with, paths) in holding.chain(taken) {
        if wanted.paths.is_empty() || paths.is_empty() {
            return Err(Refusal::Alone { with });
        }
        if let Some(path) = shared(&wanted.paths, paths) {
            return Err(Refusal::Overlap { path, with });
        }
    }
    Ok(())
}

/// A path that is in both lists, or inside of a directory of the other one.
fn shared(own: &[String], others: &[String]) -> Option<String> {
    let mut own = own.iter();
    own.find(|own| others.iter().any(|other| overlap(own, other)))
        .cloned()
}

// [impl:claims/fr-007#1]
/// Whether the owner may give a claim back. The ID is what tells the agents of
/// one owner apart: the one whose claim was taken over has an old one.
pub fn can_release<'a>(ledger: &'a Ledger, id: &str, owner: &Owner) -> Result<&'a Held, Refusal> {
    own(ledger, id, std::slice::from_ref(owner))
}

/// The claim with this ID, if it is the current one of its task and belongs to one
/// of the owners.
pub fn own<'a>(ledger: &'a Ledger, id: &str, owners: &[Owner]) -> Result<&'a Held, Refusal> {
    let Some(held) = ledger.find(id) else {
        let claim = id.to_string();
        return Err(Refusal::UnknownClaim { claim });
    };
    if held.state != State::Active {
        let claim = Box::new(held.clone());
        return Err(Refusal::Ended { claim });
    }
    if !owners.iter().any(|owner| held.is_of(owner)) {
        let owner = held.owner.clone();
        return Err(Refusal::OtherOwner { owner });
    }
    Ok(held)
}

// [impl:claims/fr-007-takeover#1]
/// Whether the claim of the task can be replaced, and which one that is.
/// `expected` is the claim that was there when the command began: whoever wants
/// the task of one person must not get it from the next.
pub fn can_take_over<'a>(
    ledger: &'a Ledger,
    wanted: &Wanted,
    expected: Option<&str>,
    terms: &Terms,
) -> Result<&'a Held, Refusal> {
    let Some(old) = ledger.active(&wanted.key) else {
        return Err(Refusal::NotClaimed);
    };
    if expected.is_some_and(|expected| expected != old.claim.id) {
        let by = Box::new(old.clone());
        return Err(Refusal::Changed { by });
    }
    let others = holding(ledger, terms.done).filter(|held| held.claim.id != old.claim.id);
    let others: Vec<&Held> = others.collect();
    free_beside(wanted, &others, &[])?;
    let own = others.iter();
    let active = own
        .filter(|held| held.owner.name == terms.owner.name)
        .count();
    if let Some(max_active) = terms.max_active.filter(|max| active >= *max) {
        return Err(Refusal::Limit { max_active, active });
    }
    Ok(old)
}

// [impl:stale-claims/fr-004#1]
/// Which of the claims can go on with the paths that their tasks have now, in the
/// order in which they are asked for.
pub fn renew(
    ledger: &Ledger,
    wanted: &[Result<(&Held, Wanted), Refusal>],
    terms: &Terms,
) -> Vec<Result<(), Refusal>> {
    let own = |id: &str| {
        let mut own = wanted.iter().flatten();
        own.any(|(held, _)| held.claim.id == id)
    };
    let (mine, others): (Vec<&Held>, _) =
        holding(ledger, terms.done).partition(|held| own(&held.claim.id));
    let mut renewed: Vec<&Wanted> = Vec::new();
    let answers = wanted.iter().map(|wanted| {
        let (held, wanted) = wanted.as_ref().map_err(Refusal::clone)?;
        // The others of the request count with what they have, until it is their turn.
        let is_renewed = |held: &&Held| renewed.iter().any(|renewed| renewed.key == held.key());
        let mine = mine.iter().copied();
        let mine = mine.filter(|other| other.claim.id != held.claim.id && !is_renewed(other));
        let beside: Vec<&Held> = others.iter().copied().chain(mine).collect();
        free_beside(wanted, &beside, &renewed)?;
        renewed.push(wanted);
        Ok(())
    });
    answers.collect()
}

// [impl:stale-claims/fr-008#1]
/// Whether files can be added to a claim, and which of them it does not have yet.
pub fn can_widen(
    ledger: &Ledger,
    held: &Held,
    paths: &[String],
    done: &BTreeSet<String>,
) -> Result<Vec<String>, Refusal> {
    if held.claim.paths.is_empty() {
        return Err(Refusal::Everything);
    }
    if done.contains(&held.key()) {
        let message = "it is done already".to_string();
        return Err(Refusal::NotReady { message });
    }
    let has = |path: &&String| held.claim.paths.iter().any(|own| covers(own, path));
    let new: Vec<String> = paths.iter().filter(|path| !has(path)).cloned().collect();
    if !new.is_empty() {
        let others = holding(ledger, done).filter(|other| other.claim.id != held.claim.id);
        let others: Vec<&Held> = others.collect();
        let wanted = Wanted {
            key: held.key(),
            paths: new.clone(),
        };
        free_beside(&wanted, &others, &[])?;
    }
    Ok(new)
}
