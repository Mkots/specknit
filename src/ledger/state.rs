//! What the entries of a ledger say together.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use super::rules::own;
use super::{Action, Claim, Entry, task_key};
use crate::files::parts;

/// Who wrote an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Owner {
    pub name: String,
    /// Whether the signature is that of the member with this name. Otherwise it
    /// is what the writer says.
    pub confirmed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Somebody works on it.
    Active,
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
}

impl Held {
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
            Ok(owner) => self.add(entry, &owner),
            Err(reason) => {
                let tasks = entry.claims().iter().map(|claim| claim.task.clone());
                self.not_counted.push(NotCounted {
                    place: place.to_string(),
                    owner: Some(entry.owner.clone()),
                    tasks: tasks.collect(),
                    reason,
                });
            }
        }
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

    /// What every program that writes entries keeps to. Whether a task was ready
    /// and its paths were free depends on the main branch of that time, so it is
    /// not checked again.
    fn check(&self, entry: &Entry, owner: &Owner) -> Result<(), String> {
        if self.requests.contains_key(&entry.request) {
            return Err("the request has an entry already".to_string());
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
            if current != replaces {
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
            Action::Take { .. } | Action::Takeover { .. } => Vec::new(),
        };
        for id in changed {
            own(self, id, std::slice::from_ref(owner)).map_err(|refusal| refusal.text())?;
        }
        Ok(())
    }

    fn add(&mut self, entry: &Entry, owner: &Owner) {
        let (base, reason) = match &entry.action {
            Action::Take { base, .. } => (base.clone(), None),
            Action::Takeover {
                base,
                reason,
                replaces,
                claim,
            } => {
                let old = &mut self.claims[self.by_id[replaces]];
                old.state = State::Superseded;
                old.superseded_by = Some(claim.id.clone());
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
        };
        for claim in entry.claims() {
            let held = Held {
                claim: claim.clone(),
                project: entry.project.clone(),
                state: State::Active,
                owner: owner.clone(),
                at: entry.at.clone(),
                worker: entry.worker.clone(),
                session: entry.session.clone(),
                base: base.clone(),
                reason: reason.clone(),
                added: BTreeMap::new(),
                renewed: None,
                superseded_by: None,
            };
            let index = self.claims.len();
            self.active.insert(held.key(), index);
            self.by_id.insert(claim.id.clone(), index);
            self.claims.push(held);
        }
        self.requests.insert(entry.request.clone(), entry.clone());
    }

    /// Every claim that counted, from the oldest.
    pub fn claims(&self) -> &[Held] {
        &self.claims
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
