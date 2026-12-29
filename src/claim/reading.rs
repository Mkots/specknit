//! The ledger as it is on the remote, with only the entries that count.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::config::{Config, Coordination, Enforcement, Profile};
use crate::error::{Error, Result};
use crate::ledger::{Action, Entry, Finish, Integrated, Ledger, Owner, ParseError};
use crate::project::CONFIG_FILE;
use crate::remote::{History, Members, Record, Remote, Signer, Tips};

/// The ledger as far as it was read.
#[derive(Clone, Default)]
pub struct Reading {
    pub ledger: Ledger,
    /// The last commit in `ledger`.
    pub tip: Option<String>,
    settings: Coordination,
    /// The main branch, once an entry is about it.
    main: Option<(String, History)>,
    /// Whether an entry did not count because the main branch does not have its commit.
    /// Both branches are read one after the other, so that can change.
    is_behind: bool,
    /// The settings of commits that entries name, by commit and project.
    policies: HashMap<(String, String), Policy>,
    project: String,
    /// Commits that were on the main branch before the next entry, as members with a
    /// key say.
    known: BTreeSet<String>,
    /// Finish entries of other projects that do not reach the level of this one.
    partial: BTreeSet<String>,
}

/// The settings that a verdict was made with.
#[derive(Clone)]
struct Policy {
    digest: String,
    settings: std::result::Result<Coordination, String>,
}

/// The keys of everybody whose entries can count.
pub fn keys(settings: &Coordination) -> Members {
    let all = settings.members.iter().chain(&settings.verifiers);
    all.map(|(name, keys)| (name.clone(), keys.clone()))
        .collect()
}

/// Where the settings are, from the root of the repository.
pub fn config_file(project: &str) -> String {
    match project {
        "" => CONFIG_FILE.to_string(),
        project => format!("{project}/{CONFIG_FILE}"),
    }
}

/// What tells two versions of the settings apart.
pub fn policy_digest(text: Option<&[u8]>) -> String {
    let Some(text) = text else {
        return "none".to_string();
    };
    let hash = Sha256::digest(text);
    let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}

impl Reading {
    pub fn is_of(&self, settings: &Coordination) -> bool {
        self.settings == *settings
    }

    /// Read what is new. `project` is where the settings are. Other settings can
    /// change what counted before.
    pub fn update(
        &mut self,
        remote: &Remote,
        tips: &Tips,
        settings: &Coordination,
        project: &str,
    ) -> Result<()> {
        let is_moved = self
            .main
            .as_ref()
            .is_some_and(|(main, _)| *main != tips.main);
        if self.settings != *settings || self.project != project || (self.is_behind && is_moved) {
            *self = Self {
                settings: settings.clone(),
                project: project.to_string(),
                ..Self::default()
            };
        }
        if is_moved {
            self.main = None;
        }
        let Some(tip) = &tips.ledger else {
            return Ok(());
        };
        if self.tip.as_ref() == Some(tip) {
            return Ok(());
        }
        let records = remote.records(self.tip.as_deref(), tip, &keys(settings))?;
        let mut entries = Vec::new();
        for record in &records {
            entries.push(self.parse(record)?);
        }
        let finishes = entries.iter().flatten();
        let finishes = finishes.filter_map(|entry| match &entry.action {
            Action::Finish(finish) => Some((finish.base.as_str(), entry.project.as_str())),
            _ => None,
        });
        let bases: Vec<(&str, &str)> = finishes.collect();
        if !bases.is_empty() {
            if self.main.is_none() {
                self.main = Some((tips.main.clone(), remote.history(&tips.main)?));
            }
            self.read_policies(remote, &bases)?;
        }
        for (record, entry) in records.iter().zip(entries) {
            let Some(entry) = entry else {
                continue;
            };
            let writer = match &entry.action {
                Action::Finish(finish) => self.judge(remote, record, &entry, finish)?,
                _ => writer(&record.signer, &entry.owner, &self.settings),
            };
            let is_known = writer.as_ref().is_ok_and(|owner| owner.confirmed);
            self.ledger.apply(&record.commit, &entry, writer);
            if is_known {
                self.remember(&entry);
            }
        }
        self.tip = Some(tip.clone());
        Ok(())
    }

    /// `None` if this is no entry, which the ledger lists.
    fn parse(&mut self, record: &Record) -> Result<Option<Entry>> {
        let place = &record.commit;
        let Some(text) = &record.text else {
            let reason = "it is not a commit of `specknit claim`".to_string();
            self.ledger.skip(place, reason);
            return Ok(None);
        };
        match Entry::parse(&String::from_utf8_lossy(text)) {
            Ok(entry) => Ok(Some(entry)),
            // [impl:claims/fr-001#1]
            Err(ParseError::Newer(what)) => Err(Error::usage(format!(
                "the ledger has an entry that this version of specknit does not know ({what}, in {place}); \
                 install a newer one"
            ))),
            Err(ParseError::Broken(error)) => {
                let reason = format!("it cannot be read: {error}");
                self.ledger.skip(place, reason);
                Ok(None)
            }
        }
    }

    /// Whether the last entry is the finish entry at `place`, and counts. Otherwise
    /// why not.
    pub fn accepted(&self, place: &str) -> std::result::Result<(), String> {
        let last = self.ledger.integrated().last();
        if let Some(own) = last.filter(|own| own.place == place) {
            return match self.covers(own) {
                true => Ok(()),
                false => Err("its project has other rules than this one".to_string()),
            };
        }
        let mut others = self.ledger.not_counted.iter();
        let reason = others.find(|entry| entry.place == place);
        Err(
            reason.map_or("it is not the last one".to_string(), |entry| {
                entry.reason.clone()
            }),
        )
    }

    /// Whether an entry also stands for the commits, and not only for its tasks.
    pub fn covers(&self, entry: &Integrated) -> bool {
        !self.partial.contains(&entry.place)
    }

    fn remember(&mut self, entry: &Entry) {
        let commit = match &entry.action {
            Action::Take { base, .. }
            | Action::Takeover { base, .. }
            | Action::Renew { base, .. } => base,
            Action::Finish(finish) if self.ledger.answered(&entry.request) == Some(entry) => {
                &finish.candidate
            }
            _ => return,
        };
        self.known.insert(commit.clone());
    }

    fn read_policies(&mut self, remote: &Remote, bases: &[(&str, &str)]) -> Result<()> {
        // The names of objects, and nothing that Git could read in another way.
        let is_id = |base: &str| base.len() >= 40 && base.chars().all(|c| c.is_ascii_hexdigit());
        let is_place = |project: &str| !project.chars().any(char::is_control);
        let mut wanted: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (base, project) in bases {
            for project in [*project, &*self.project] {
                let key = ((*base).to_string(), project.to_string());
                if is_id(base) && is_place(project) && !self.policies.contains_key(&key) {
                    wanted.entry(key.1).or_default().insert(key.0);
                }
            }
        }
        for (project, bases) in wanted {
            let bases: Vec<&str> = bases.iter().map(String::as_str).collect();
            let texts = remote.files(&bases, &config_file(&project))?;
            let mut known: HashMap<String, Policy> = HashMap::new();
            for (base, text) in bases.iter().zip(texts) {
                let digest = policy_digest(text.as_deref());
                let policy = known.entry(digest.clone()).or_insert_with(|| {
                    let settings = settings_of(base, text.as_deref());
                    Policy {
                        digest,
                        settings: settings.map_err(|error| error.to_string()),
                    }
                });
                let key = ((*base).to_string(), project.clone());
                self.policies.insert(key, policy.clone());
            }
        }
        Ok(())
    }

    /// The settings of a project in a commit of the main branch.
    fn policy(&self, base: &str, project: &str) -> std::result::Result<&Policy, String> {
        let key = (base.to_string(), project.to_string());
        let policy = self.policies.get(&key);
        policy.ok_or_else(|| "its base is no commit".to_string())
    }

    /// Who wrote an entry, if `settings` let them judge.
    fn judge_of(
        &self,
        remote: &Remote,
        record: &Record,
        entry: &Entry,
        settings: &std::result::Result<Coordination, String>,
        merged: bool,
    ) -> Result<std::result::Result<Owner, String>> {
        let settings = match settings {
            Ok(settings) => settings,
            Err(reason) => {
                return Ok(Err(format!(
                    "the settings of its base are broken: {reason}"
                )));
            }
        };
        let owner = if keys(settings) == keys(&self.settings) {
            writer(&record.signer, &entry.owner, settings)
        } else {
            let signer = remote.signer_of(&record.commit, &keys(settings))?;
            writer(&signer, &entry.owner, settings)
        };
        let level = settings.minimum_enforcement;
        Ok(owner.and_then(|owner| {
            let name = level.as_str();
            if merged && level == Enforcement::Enforced {
                return Err(format!(
                    "the work got there without a verdict, and the level is `{name}`"
                ));
            }
            match owner.verifier || level == Enforcement::Advisory {
                true => Ok(owner),
                false => Err(format!(
                    "{} is no verifier, and the level is `{name}`",
                    owner.name
                )),
            }
        }))
    }

    // [impl:integration/fr-006-base#1]
    /// Who wrote an entry about the main branch, or why it does not count. Verifiers,
    /// members and the level are those of the commit that the work was checked
    /// against: a later change of the settings opens no finished task again.
    fn judge(
        &mut self,
        remote: &Remote,
        record: &Record,
        entry: &Entry,
        finish: &Finish,
    ) -> Result<std::result::Result<Owner, String>> {
        let Some((_, history)) = &self.main else {
            return Ok(Err("nobody knows the main branch".to_string()));
        };
        let refused = |reason: String| Ok(Err(reason));
        let (base, candidate) = (&finish.base, &finish.candidate);
        if !history.has(candidate) {
            self.is_behind = true;
            return refused(format!(
                "the main branch does not have its commit {candidate}"
            ));
        }
        if base == candidate || !history.continues(base, candidate) {
            return refused("its commit does not continue the one that it names as base".into());
        }
        // Otherwise an old commit with weaker settings, or old work, would do.
        for closed in &finish.claims {
            let held = self.ledger.find(&closed.id).map(|held| &held.base);
            let entry = self.ledger.without_effect(&closed.id);
            let taken = held.or_else(|| match &entry?.1.action {
                Action::Take { base, .. } | Action::Takeover { base, .. } => Some(base),
                _ => None,
            });
            if taken.is_some_and(|taken| !history.continues(taken, base)) {
                return refused(format!("its base is older than the claim {}", closed.id));
            }
        }
        let known = self.known.iter().map(String::as_str);
        let newest = known
            .filter(|commit| history.has(commit) && !history.continues(commit, base))
            .reduce(|a, b| if history.continues(a, b) { b } else { a });
        if let Some(newest) = newest.filter(|_| !finish.merged) {
            return refused(format!(
                "the main branch had {newest} already, which its base does not have"
            ));
        }
        let policy = match self.policy(base, &entry.project) {
            Ok(policy) => policy.clone(),
            Err(reason) => return refused(reason),
        };
        if policy.digest != finish.policy {
            return refused("it names other settings than its base has".to_string());
        }
        let owner = self.judge_of(remote, record, entry, &policy.settings, finish.merged)?;
        let owner = match owner {
            Ok(owner) => owner,
            Err(reason) => return refused(reason),
        };
        // Whoever adds a verdict later could choose a base from before the rules.
        if let Some(newest) = newest.map(str::to_string) {
            self.read_policies(remote, &[(&newest, &entry.project)])?;
            let newer = match self.policy(&newest, &entry.project) {
                Ok(policy) => policy.settings.clone(),
                Err(reason) => return refused(reason),
            };
            if let Err(reason) = self.judge_of(remote, record, entry, &newer, true)? {
                return refused(reason);
            }
        }
        if entry.project != self.project {
            let own = self
                .policy(base, &self.project)
                .map(|own| own.settings.clone());
            let own = match own {
                Ok(own) => self.judge_of(remote, record, entry, &own, finish.merged)?,
                Err(reason) => Err(reason),
            };
            if own.is_err() {
                self.partial.insert(record.commit.clone());
            }
        }
        if let Ok(settings) = &policy.settings {
            self.settle(remote, entry, finish, &owner, settings)?;
        }
        Ok(Ok(owner))
    }

    /// The members can be others now, and then the claims do not count any more. They
    /// did when the entry was written, or it does not count either.
    fn settle(
        &mut self,
        remote: &Remote,
        entry: &Entry,
        finish: &Finish,
        owner: &Owner,
        settings: &Coordination,
    ) -> Result<()> {
        let mut ledger = None;
        for closed in &finish.claims {
            let Some((place, taken)) = self.ledger.without_effect(&closed.id) else {
                continue;
            };
            let signer = remote.signer_of(place, &keys(settings))?;
            if let Ok(owner) = writer(&signer, &taken.owner, settings) {
                let ledger = ledger.get_or_insert_with(|| self.ledger.clone());
                ledger.settle(&closed.id, owner);
            }
        }
        if let Some(ledger) = ledger.filter(|ledger| ledger.accepts(entry, owner)) {
            self.ledger = ledger;
        }
        Ok(())
    }
}

/// `[coordination]` in the text of `specknit.toml` in a commit.
pub fn settings_of(commit: &str, text: Option<&[u8]>) -> Result<Coordination> {
    let name = format!("{commit}:{CONFIG_FILE}");
    let text = text.map(std::str::from_utf8).transpose();
    let text = text.map_err(|_| Error::usage(format!("{name} is not UTF-8")))?;
    // It is the same in both profiles.
    let config = Config::of_text(Path::new(&name), text, Profile::Local)?;
    Ok(config.coordination)
}

/// Who has a name, if their signature was good.
pub fn known(name: &str, settings: &Coordination) -> Owner {
    match settings.verifiers.contains_key(name) {
        true => Owner::verifier(name),
        false => Owner::member(name),
    }
}

// [impl:claims/fr-008#1]
/// Who wrote an entry, or why it does not count.
fn writer(
    signer: &Signer,
    claimed: &str,
    settings: &Coordination,
) -> std::result::Result<Owner, String> {
    let unconfirmed = |why: String| match settings.require_signatures {
        true => Err(why),
        false => Ok(Owner::unconfirmed(claimed)),
    };
    match signer {
        Signer::Member(name) if name == claimed => Ok(known(name, settings)),
        Signer::Member(name) => Err(format!("{name} signed it in the name of {claimed}")),
        Signer::Bad => Err("its signature is wrong".to_string()),
        Signer::Unknown(key) => unconfirmed(format!("no member has the key {key}")),
        Signer::None => unconfirmed("it is not signed".to_string()),
    }
}
