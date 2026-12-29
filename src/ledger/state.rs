//! What the entries of a ledger say together.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;

use super::finish::{Integrated, can_finish, can_submit, can_withdraw};
use super::rules::own_active;
use super::{Action, Claim, Entry, task_key};
use crate::files::parts;

/// Who wrote an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Owner {
    pub name: String,
    /// Whether the signature is that of the member with this name. Otherwise it
    /// is what the writer says.
    pub confirmed: bool,
    /// Whether it is one of those who attest the work of others. They have no
    /// claims of their own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub verifier: bool,
}

impl Owner {
    /// Somebody whose signature is that of a member.
    pub fn member(name: &str) -> Self {
        Self {
            name: name.to_string(),
            confirmed: true,
            verifier: false,
        }
    }

    /// Somebody whose signature is that of a verifier.
    pub fn verifier(name: &str) -> Self {
        Self {
            verifier: true,
            ..Self::member(name)
        }
    }

    /// Who somebody says to be.
    pub fn unconfirmed(name: &str) -> Self {
        Self {
            confirmed: false,
            ..Self::member(name)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Somebody works on it.
    Active,
    /// Handed over, to be checked and integrated by somebody else.
    Submitted,
    /// Its work is on the main branch.
    Finished,
    /// Given back.
    Released,
    /// Somebody took it over.
    Superseded,
}

/// A claim with all that is known about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    #[serde(flatten)]
    pub claim: Claim,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub project: String,
    pub state: State,
    pub owner: Owner,
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The commit of the main branch that it was checked against.
    pub base: String,
    /// The same when it was new.
    #[serde(skip)]
    pub first_base: String,
    /// Why it was taken over from somebody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Files that the task does not name, with the reason why it needs them. They
    /// are among the paths, too.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub added: BTreeMap<String, String>,
    /// When its owner last accepted new inputs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renewed: Option<String>,
    /// The claim that took its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    /// The commit with the work, once it was handed over or integrated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<String>,
}

impl Held {
    fn new(claim: &Claim, entry: &Entry, owner: Owner, base: &str, reason: Option<String>) -> Self {
        Self {
            claim: claim.clone(),
            project: entry.project.clone(),
            state: State::Active,
            owner,
            at: entry.at.clone(),
            worker: entry.worker.clone(),
            session: entry.session.clone(),
            base: base.to_string(),
            first_base: base.to_string(),
            reason,
            added: BTreeMap::new(),
            renewed: None,
            superseded_by: None,
            candidate: None,
        }
    }

    /// Whether the claim still keeps others away.
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Active | State::Submitted)
    }

    pub fn key(&self) -> String {
        task_key(&self.project, &self.claim.task)
    }

    /// Whether somebody may speak for it. A name without a signature is not enough
    /// for a claim that has one.
    pub fn is_of(&self, owner: &Owner) -> bool {
        self.owner.name == owner.name && (owner.confirmed || !self.owner.confirmed)
    }

    /// The paths of the claim if its task names `paths`. None at all means that it
    /// may change anything, and that stays so.
    pub fn with_added(&self, paths: &[String]) -> Vec<String> {
        let mut paths = paths.to_vec();
        if !paths.is_empty() {
            let new = self.added.keys().filter(|path| !paths.contains(path));
            let new: Vec<String> = new.cloned().collect();
            paths.extend(new);
        }
        paths
    }

    /// The paths as the tasks of the project write them, without those outside of it.
    /// Empty if the claim may change anything.
    pub fn files(&self) -> Vec<String> {
        let project = parts(&self.project);
        let paths = self.claim.paths.iter();
        let inside = paths.filter(|path| parts(path).starts_with(&project));
        let files = inside.map(|path| {
            let names: Vec<&str> = path.split('/').skip(project.len()).collect();
            names.join("/")
        });
        files.collect()
    }
}

/// An entry that is in the ledger and has no effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotCounted {
    /// Where it is.
    pub place: String,
    pub owner: Option<String>,
    /// The tasks that it wanted to claim.
    pub tasks: Vec<String>,
    pub reason: String,
}

/// All entries, applied one after the other.
#[derive(Debug, Clone, Default)]
pub struct Ledger {
    /// In the order of the ledger.
    claims: Vec<Held>,
    by_id: HashMap<String, usize>,
    /// The active claim of each task.
    active: BTreeMap<String, usize>,
    /// How many claims each task ever had, also those that do not count. So a
    /// number is not given twice when a member leaves.
    generations: HashMap<String, u64>,
    requests: HashMap<String, Entry>,
    /// What came to the main branch, in the order of the ledger.
    integrated: Vec<Integrated>,
    /// The entries whose claims do not count, by the IDs of the claims.
    without_effect: HashMap<String, (String, Entry)>,
    pub not_counted: Vec<NotCounted>,
}

impl Ledger {
    // [impl:claims/fr-001-fold#1]
    /// Apply the next entry. `writer` is an error if its signature forbids that it
    /// counts. An entry that breaks a rule has no effect, whoever wrote it, and
    /// is listed.
    pub fn apply(&mut self, place: &str, entry: &Entry, writer: Result<Owner, String>) {
        let result = writer.and_then(|owner| self.check(entry, &owner).map(|()| owner));
        for claim in entry.claims() {
            let key = task_key(&entry.project, &claim.task);
            *self.generations.entry(key).or_default() += 1;
        }
        match result {
            Ok(owner) => self.add(place, entry, &owner),
            Err(reason) => {
                let tasks = entry.claims().iter().map(|claim| claim.task.clone());
                for claim in entry.claims() {
                    let entry = (place.to_string(), entry.clone());
                    self.without_effect.entry(claim.id.clone()).or_insert(entry);
                }
                self.not_counted.push(NotCounted {
                    place: place.to_string(),
                    owner: Some(entry.owner.clone()),
                    tasks: tasks.collect(),
                    reason,
                });
            }
        }
    }

    /// The entry with a claim that does not count, and where it is.
    pub fn without_effect(&self, id: &str) -> Option<&(String, Entry)> {
        self.without_effect
            .get(id)
            .filter(|_| self.find(id).is_none())
    }

    // [impl:integration/fr-006-settled#1]
    /// Let a claim count that a finish entry names, because it did when its work was
    /// judged. Otherwise a finished task would open again when a member leaves.
    pub fn settle(&mut self, id: &str, owner: Owner) {
        let Some((place, entry)) = self.without_effect(id).cloned() else {
            return;
        };
        let (Action::Take { base, .. } | Action::Takeover { base, .. }) = &entry.action else {
            return;
        };
        let claims = entry.claims().iter();
        for claim in claims.filter(|claim| claim.id == id) {
            let held = Held::new(claim, &entry, owner.clone(), base, None);
            if let Some(active) = self.active.get(&held.key()).copied() {
                // Somebody else has the task now, unless this one took it from them.
                if !self.replaced(&entry, &self.claims[active].claim.id) {
                    continue;
                }
                let old = &mut self.claims[active];
                old.state = State::Superseded;
                old.superseded_by = Some(claim.id.clone());
            }
            {
                self.hold(held);
                for other in &mut self.not_counted {
                    other
                        .tasks
                        .retain(|task| other.place != place || *task != claim.task);
                }
            }
        }
        let is_settled = |other: &NotCounted| other.place == place && other.tasks.is_empty();
        self.not_counted.retain(|other| !is_settled(other));
    }

    /// Whether a takeover replaces the claim `id`, also by others that do not count.
    fn replaced(&self, entry: &Entry, id: &str) -> bool {
        let mut entry = entry;
        // Nobody can write an endless chain, but one with a circle.
        for _ in 0..=self.without_effect.len() {
            let Action::Takeover { replaces, .. } = &entry.action else {
                return false;
            };
            if replaces == id {
                return true;
            }
            match self.without_effect(replaces) {
                Some((_, older)) => entry = older,
                None => return false,
            }
        }
        false
    }

    fn hold(&mut self, held: Held) {
        let index = self.claims.len();
        self.active.insert(held.key(), index);
        self.by_id.insert(held.claim.id.clone(), index);
        self.claims.push(held);
    }

    /// Something in the ledger that is no entry at all.
    pub fn skip(&mut self, place: &str, reason: String) {
        self.not_counted.push(NotCounted {
            place: place.to_string(),
            owner: None,
            tasks: Vec::new(),
            reason,
        });
    }

    /// Whether the entry would count.
    pub fn accepts(&self, entry: &Entry, owner: &Owner) -> bool {
        self.check(entry, owner).is_ok()
    }

    /// What every program that writes entries keeps to. Whether a task was ready
    /// and its paths were free depends on the main branch of that time, so it is
    /// not checked again.
    fn check(&self, entry: &Entry, owner: &Owner) -> Result<(), String> {
        if self.requests.contains_key(&entry.request) {
            return Err("the request has an entry already".to_string());
        }
        let is_judge = matches!(entry.action, Action::Finish(_) | Action::Withdraw { .. });
        if owner.verifier && !is_judge {
            return Err(format!("{} is a verifier and has no claims", owner.name));
        }
        let mut seen: Vec<&str> = Vec::new();
        for claim in entry.claims() {
            let key = task_key(&entry.project, &claim.task);
            if self.by_id.contains_key(&claim.id) || seen.contains(&claim.id.as_str()) {
                return Err(format!("the ID {} is taken", claim.id));
            }
            let repeated = entry.claims().iter().filter(|c| c.task == claim.task);
            if repeated.count() > 1 {
                return Err(format!("{key} is claimed twice"));
            }
            seen.push(&claim.id);
            let expected = self.next_generation(&key);
            if claim.generation != expected {
                let found = claim.generation;
                return Err(format!(
                    "{key} has the generation {found}, expected {expected}"
                ));
            }
            let current = self.active(&key).map(|held| held.claim.id.as_str());
            let replaces = match &entry.action {
                Action::Takeover { replaces, .. } => Some(replaces.as_str()),
                _ => None,
            };
            if let Some(held) = replaces.and_then(|id| self.find(id))
                && held.state == State::Submitted
            {
                return Err(format!("{key} is submitted"));
            }
            // The one who had it before can be no member any more.
            let is_gone = |id| self.without_effect(id).is_some();
            if current != replaces && !(current.is_none() && replaces.is_some_and(is_gone)) {
                return Err(match current {
                    Some(id) => format!("{key} was claimed already, as {id}"),
                    None => format!("nobody had {key}"),
                });
            }
        }
        let changed: Vec<&String> = match &entry.action {
            Action::Release { claims } => claims.iter().collect(),
            Action::Renew { claims, .. } => claims.iter().map(|renewal| &renewal.id).collect(),
            Action::Widen { claim, .. } => vec![claim],
            Action::Submit { claims, .. } => {
                for id in claims {
                    can_submit(self, id, owner).map_err(|refusal| refusal.text())?;
                }
                Vec::new()
            }
            Action::Withdraw { claims, reason } => {
                for id in claims {
                    let has_reason = reason.is_some();
                    can_withdraw(self, id, owner, has_reason).map_err(|refusal| refusal.text())?;
                }
                Vec::new()
            }
            Action::Finish(finish) => {
                for closed in &finish.claims {
                    let held = can_finish(self, &closed.id, owner);
                    let held = held.map_err(|refusal| refusal.text())?;
                    if held.project != entry.project {
                        return Err(format!("{} is of another project", closed.id));
                    }
                    if held.claim.generation != closed.generation {
                        return Err(format!("{} has another generation", closed.id));
                    }
                }
                if finish.claims.is_empty() && finish.reason.is_none() {
                    return Err("it names neither a claim nor a reason".to_string());
                }
                Vec::new()
            }
            Action::Take { .. } | Action::Takeover { .. } => Vec::new(),
        };
        for id in changed {
            own_active(self, id, owner).map_err(|refusal| refusal.text())?;
        }
        Ok(())
    }

    fn add(&mut self, place: &str, entry: &Entry, owner: &Owner) {
        let (base, reason) = match &entry.action {
            Action::Take { base, .. } => (base.clone(), None),
            Action::Takeover {
                base,
                reason,
                replaces,
                claim,
            } => {
                if let Some(&old) = self.by_id.get(replaces) {
                    let old = &mut self.claims[old];
                    old.state = State::Superseded;
                    old.superseded_by = Some(claim.id.clone());
                }
                (base.clone(), Some(reason.clone()))
            }
            Action::Release { claims } => {
                for id in claims {
                    let held = &mut self.claims[self.by_id[id]];
                    held.state = State::Released;
                    self.active.remove(&held.key());
                }
                (String::new(), None)
            }
            Action::Renew { base, claims } => {
                for renewal in claims {
                    let held = &mut self.claims[self.by_id[&renewal.id]];
                    held.claim.paths = held.with_added(&renewal.paths);
                    held.claim.inputs = renewal.inputs.clone();
                    held.base.clone_from(base);
                    held.renewed = Some(entry.at.clone());
                }
                (String::new(), None)
            }
            Action::Widen {
                claim,
                paths,
                reason,
            } => {
                let held = &mut self.claims[self.by_id[claim]];
                let added = paths.iter().map(|path| (path.clone(), reason.clone()));
                held.added.extend(added);
                held.claim.paths = held.with_added(&held.claim.paths);
                (String::new(), None)
            }
            Action::Submit { claims, candidate } => {
                for id in claims {
                    let held = &mut self.claims[self.by_id[id]];
                    held.state = State::Submitted;
                    held.candidate = Some(candidate.clone());
                }
                (String::new(), None)
            }
            Action::Withdraw { claims, .. } => {
                for id in claims {
                    let held = &mut self.claims[self.by_id[id]];
                    held.state = State::Active;
                    held.candidate = None;
                }
                (String::new(), None)
            }
            Action::Finish(finish) => {
                let mut tasks = Vec::new();
                for closed in &finish.claims {
                    let held = &mut self.claims[self.by_id[&closed.id]];
                    held.state = State::Finished;
                    held.candidate = Some(finish.candidate.clone());
                    tasks.push(held.key());
                    self.active.remove(&held.key());
                }
                self.integrated.push(Integrated {
                    place: place.to_string(),
                    by: owner.clone(),
                    at: entry.at.clone(),
                    tasks,
                    finish: (**finish).clone(),
                });
                (String::new(), None)
            }
        };
        self.requests.insert(entry.request.clone(), entry.clone());
        for claim in entry.claims() {
            self.hold(Held::new(
                claim,
                entry,
                owner.clone(),
                &base,
                reason.clone(),
            ));
        }
    }

    /// Every claim that counted, from the oldest.
    pub fn claims(&self) -> &[Held] {
        &self.claims
    }

    /// Everything that came to the main branch with an entry, from the oldest.
    pub fn integrated(&self) -> &[Integrated] {
        &self.integrated
    }

    // [impl:integration/fr-009#1]
    /// The keys of the tasks whose work was integrated, whatever their box says.
    pub fn finished(&self) -> BTreeSet<String> {
        let finished = self.claims.iter();
        let finished = finished.filter(|held| held.state == State::Finished);
        finished.map(Held::key).collect()
    }

    /// The claim of a task that somebody works on, by its [`task_key`].
    pub fn active(&self, key: &str) -> Option<&Held> {
        self.active.get(key).map(|&index| &self.claims[index])
    }

    /// All that somebody works on, sorted by task.
    pub fn all_active(&self) -> impl Iterator<Item = &Held> {
        self.active.values().map(|&index| &self.claims[index])
    }

    pub fn find(&self, id: &str) -> Option<&Held> {
        self.by_id.get(id).map(|&index| &self.claims[index])
    }

    pub fn next_generation(&self, key: &str) -> u64 {
        self.generations.get(key).map_or(1, |last| last + 1)
    }

    // [impl:claims/fr-006-request#1]
    /// The entry that a request already has.
    pub fn answered(&self, request: &str) -> Option<&Entry> {
        self.requests.get(request)
    }
}
