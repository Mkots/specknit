//! The ledger as it is on the remote, with only the entries that count.

use std::collections::HashMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::config::{Config, Coordination, Enforcement, Profile};
use crate::error::{Error, Result};
use crate::ledger::{Action, Entry, Finish, Ledger, Owner, ParseError};
use crate::project::CONFIG_FILE;
use crate::remote::{History, Members, Record, Remote, Signer, Tips};

/// The ledger as far as it was read.
#[derive(Default)]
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
    /// The settings of commits that entries name.
    policies: HashMap<String, Policy>,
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
        if self.settings != *settings || (self.is_behind && is_moved) {
            *self = Self {
                settings: settings.clone(),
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
            Action::Finish(finish) => Some(finish.base.as_str()),
            _ => None,
        });
        let bases: Vec<&str> = finishes.collect();
        if !bases.is_empty() {
            if self.main.is_none() {
                self.main = Some((tips.main.clone(), remote.history(&tips.main)?));
            }
            self.read_policies(remote, &bases, project)?;
        }
        for (record, entry) in records.iter().zip(entries) {
            let Some(entry) = entry else {
                continue;
            };
            let writer = match &entry.action {
                Action::Finish(finish) => self.judge(remote, record, &entry, finish)?,
                _ => writer(&record.signer, &entry.owner, &self.settings),
            };
            self.ledger.apply(&record.commit, &entry, writer);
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

    fn read_policies(&mut self, remote: &Remote, bases: &[&str], project: &str) -> Result<()> {
        let mut bases: Vec<&str> = bases.to_vec();
        bases.sort_unstable();
        bases.dedup();
        // The names of objects, and nothing that Git could read in another way.
        let is_id = |base: &&str| base.len() >= 40 && base.chars().all(|c| c.is_ascii_hexdigit());
        bases.retain(|base| is_id(base) && !self.policies.contains_key(*base));
        let texts = remote.files(&bases, &config_file(project))?;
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
            self.policies.insert((*base).to_string(), policy.clone());
        }
        Ok(())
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
        if !history.has(&finish.candidate) {
            self.is_behind = true;
            return refused(format!(
                "the main branch does not have its commit {}",
                finish.candidate
            ));
        }
        if finish.base == finish.candidate || !history.continues(&finish.base, &finish.candidate) {
            return refused("its commit does not continue the one that it names as base".into());
        }
        let Some(policy) = self.policies.get(&finish.base) else {
            return refused("its base is no commit".to_string());
        };
        if policy.digest != finish.policy {
            return refused("it names other settings than its base has".to_string());
        }
        let settings = match &policy.settings {
            Ok(settings) => settings,
            Err(reason) => {
                return refused(format!("the settings of its base are broken: {reason}"));
            }
        };
        let owner = if keys(settings) == keys(&self.settings) {
            writer(&record.signer, &entry.owner, settings)
        } else {
            let signer = remote.signer_of(&record.commit, &keys(settings))?;
            writer(&signer, &entry.owner, settings)
        };
        // The members can be others now, and then the claim does not count any more.
        let mut settled = Vec::new();
        for closed in &finish.claims {
            if let Some((place, entry)) = self.ledger.without_effect(&closed.id) {
                let signer = remote.signer_of(place, &keys(settings))?;
                if let Ok(owner) = writer(&signer, &entry.owner, settings) {
                    settled.push((&closed.id, owner));
                }
            }
        }
        let level = settings.minimum_enforcement;
        let owner =
            owner.and_then(
                |owner| match owner.verifier || level == Enforcement::Advisory {
                    true => Ok(owner),
                    false => Err(format!(
                        "{} is no verifier, and the level is `{}`",
                        owner.name,
                        level.as_str()
                    )),
                },
            );
        let owner = match owner {
            Ok(owner) => owner,
            Err(reason) => return refused(reason),
        };
        for (id, owner) in settled {
            self.ledger.settle(id, owner);
        }
        // Otherwise an old commit with weaker settings, or old work, would do.
        let claims = finish.claims.iter();
        for held in claims.filter_map(|closed| self.ledger.find(&closed.id)) {
            if !history.continues(&held.base, &finish.base) {
                return refused(format!(
                    "its base is older than the claim {}",
                    held.claim.id
                ));
            }
        }
        Ok(Ok(owner))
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
