//! Signed verdicts about a change: whether somebody other than its authors looked at
//! it, as the settings of a trusted revision demand.
//!
//! `change` says what the change is and who made it, `record` is the form of a verdict,
//! `sign` makes one, and `report` shows the answer. This module decides which verdicts
//! count. The gate and `specknit review` ask it, so they agree. See ADR-0019.

mod change;
mod record;
mod report;
mod sign;

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use crate::config::{Config, Coordination, Profile, ReviewRule};
use crate::error::{Error, Result};
use crate::files;
use crate::git::{self, TrustedBase};
use crate::project::{CONFIG_FILE, Project};
use crate::snapshot::Snapshot;
use crate::ssh::{self, Members, Signer};
pub use change::{Author, Doubt};
use record::{DIR, NAMESPACE, SIGNATURE, Statement, Subject};
pub use record::{Verdict, is_record};
pub use sign::{confirm, prepare, record};

/// Where the reviews of a change stand.
#[derive(Debug, Clone, Serialize)]
pub struct Reviews {
    pub ok: bool,
    /// The revision whose settings count, as the user named it.
    pub trusted_base: String,
    pub merge_base: String,
    pub head: String,
    /// Everybody with a part in the change.
    pub authors: Vec<Author>,
    pub doubts: Vec<Doubt>,
    /// What needs a review, one entry for each rule that fits a changed file.
    pub demands: Vec<Demand>,
    pub verdicts: Vec<Seen>,
    /// Files that need a review and are not committed, so that nobody made them yet.
    pub uncommitted: Vec<String>,
    #[serde(skip)]
    subject: Subject,
    #[serde(skip)]
    settings: Coordination,
}

/// Files that need one review.
#[derive(Debug, Clone, Serialize)]
pub struct Demand {
    /// The patterns of the rule.
    pub paths: Vec<String>,
    pub files: Vec<String>,
    /// Who may review them, without the authors.
    pub reviewers: Vec<String>,
    pub require_person: bool,
    /// Who accepted them.
    pub accepted_by: Vec<String>,
}

/// A verdict, whether it counts or not.
#[derive(Debug, Clone, Serialize)]
pub struct Seen {
    pub file: String,
    pub state: State,
    /// Why it does not count.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Whom it names. Only confirmed if it counts or is outdated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<String>,
    /// The settings say that a program uses the key.
    pub is_agent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Counts,
    /// It is about something else than what is there now.
    Outdated,
    /// Its reviewer has a part in the change.
    ByAuthor,
    /// No rule for a changed file has its reviewer.
    NotAllowed,
    /// Nobody knows who made it.
    Unsigned,
    Unreadable,
}

/// `None` if the trusted revision demands no reviews.
pub fn assess(snapshot: &Snapshot, base: &TrustedBase) -> Result<Option<Reviews>> {
    let text = base.tip.read_text(CONFIG_FILE)?;
    let name = format!("{}:{CONFIG_FILE}", base.name);
    // It is the same in both profiles.
    let config = Config::of_text(Path::new(&name), text.as_deref(), Profile::Local)?;
    let settings = config.coordination;
    if settings.reviews.is_empty() {
        return Ok(None);
    }
    let project = &snapshot.project;
    let subject = change::subject(snapshot, base)?;
    let changed = git::working_tree(project)?.files.into_keys();
    let changed = changed.filter(|file| !is_record(file));
    let fits = |rule: &ReviewRule, file: &str| rule.paths.iter().any(|path| path.matches(file));
    let needs_review = |file: &String| settings.reviews.iter().any(|rule| fits(rule, file));
    let uncommitted: Vec<String> = changed.filter(needs_review).collect();
    let mut reviews = Reviews {
        ok: false,
        trusted_base: base.name.clone(),
        merge_base: base.merge_bases[0].commit.clone(),
        head: git::head(project)?,
        authors: Vec::new(),
        doubts: Vec::new(),
        demands: Vec::new(),
        verdicts: Vec::new(),
        uncommitted,
        subject,
        settings,
    };
    let settings = &reviews.settings;
    let files = &reviews.subject.files;
    let rules = settings.reviews.iter().filter_map(|rule| {
        let files = files.keys().filter(|file| fits(rule, file));
        let files: Vec<String> = files.cloned().collect();
        (!files.is_empty()).then_some((rule, files))
    });
    let rules: Vec<(&ReviewRule, Vec<String>)> = rules.collect();
    if rules.is_empty() {
        reviews.ok = reviews.uncommitted.is_empty();
        return Ok(Some(reviews));
    }
    (reviews.authors, reviews.doubts) = change::authors(project, base, settings)?;
    let is_author = |name: &str| reviews.authors.iter().any(|author| author.name == name);
    let allowed = rules.iter().flat_map(|(rule, _)| &rule.reviewers);
    let judge = Judge {
        project,
        people: change::people(settings),
        settings,
        subject: &reviews.subject,
        authors: &reviews.authors,
        allowed: allowed.map(String::as_str).collect(),
    };
    let mut verdicts = Vec::new();
    for file in records(project)? {
        // It was about a change that is over.
        if !base.tip.files.contains(&file) {
            verdicts.push(judge.look_at(&file)?);
        }
    }
    let demands = rules.into_iter().map(|(rule, files)| {
        let counts = |seen: &&Seen| {
            let reviewer = seen.reviewer.as_ref();
            seen.state == State::Counts
                && seen.verdict == Some(Verdict::Accepted)
                && reviewer.is_some_and(|name| rule.reviewers.contains(name))
        };
        let accepted = verdicts.iter().filter(counts);
        let reviewers = rule.reviewers.iter();
        Demand {
            paths: rule.paths.iter().map(|p| p.as_str().to_string()).collect(),
            files,
            reviewers: reviewers.filter(|name| !is_author(name)).cloned().collect(),
            require_person: rule.require_person,
            accepted_by: accepted.filter_map(|seen| seen.reviewer.clone()).collect(),
        }
    });
    reviews.demands = demands.collect();
    reviews.verdicts = verdicts;
    reviews.ok = reviews.uncommitted.is_empty()
        && reviews.doubts.is_empty()
        && reviews.rejections().next().is_none()
        && reviews.is_met();
    Ok(Some(reviews))
}

/// The records in the working tree, without their signatures.
fn records(project: &Project) -> Result<Vec<String>> {
    let dir = project.root().join(DIR);
    let failed = |error| Error::io("read", &dir)(error);
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed(error)),
    };
    let mut files = Vec::new();
    for entry in entries {
        let name = entry.map_err(|error| Error::io("read", &dir)(error))?;
        let name = name.file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") {
            files.push(format!("{DIR}/{name}"));
        }
    }
    files.sort();
    Ok(files)
}

/// Decides about single verdicts.
struct Judge<'a> {
    project: &'a Project,
    people: Members,
    settings: &'a Coordination,
    subject: &'a Subject,
    authors: &'a [Author],
    /// Who may review at least one of the changed files.
    allowed: BTreeSet<&'a str>,
}

impl Judge<'_> {
    // [impl:change-review/fr-007#1]
    fn look_at(&self, file: &str) -> Result<Seen> {
        let mut seen = Seen {
            file: file.to_string(),
            state: State::Unreadable,
            notes: Vec::new(),
            reviewer: None,
            is_agent: false,
            verdict: None,
            reason: None,
        };
        let path = self.project.root().join(file);
        let text = files::read_optional(&path)?.unwrap_or_default();
        // Another text than the signed one must not be shown.
        let Ok(text) = String::from_utf8(text) else {
            seen.notes.push("it is not UTF-8".to_string());
            return Ok(seen);
        };
        let statement = match Statement::parse(&text) {
            Ok(statement) => statement,
            Err(why) => {
                seen.notes.push(why);
                return Ok(seen);
            }
        };
        let name = statement.reviewer.clone();
        seen.is_agent = self.settings.agents.contains(&name);
        seen.reviewer = Some(name.clone());
        seen.verdict = Some(statement.verdict);
        seen.reason.clone_from(&statement.reason);

        seen.state = State::Unsigned;
        let signature = self.project.root().join(format!("{file}{SIGNATURE}"));
        let signature = files::read_optional(&signature)?;
        let signature = signature.and_then(|signature| String::from_utf8(signature).ok());
        let signer = match &signature {
            Some(signature) => ssh::verify(&self.people, NAMESPACE, &text, signature)?,
            None => Signer::None,
        };
        let why = match signer {
            Signer::Member(signer) if signer == name => None,
            Signer::Member(signer) => Some(format!("{signer} signed it in the name of {name}")),
            Signer::Unknown(key) => Some(format!(
                "nobody in [coordination] of the trusted base has the key {key}"
            )),
            Signer::Bad => Some("its signature is wrong".to_string()),
            Signer::None => Some(format!("there is no signature {file}{SIGNATURE}")),
        };
        if let Some(why) = why {
            seen.notes.push(why);
            return Ok(seen);
        }
        if self.authors.iter().any(|author| author.name == name) {
            seen.state = State::ByAuthor;
            seen.notes.push(format!("{name} has a part in the change"));
            return Ok(seen);
        }
        seen.notes = statement.about.differences(self.subject);
        if !seen.notes.is_empty() {
            seen.state = State::Outdated;
            return Ok(seen);
        }
        if !self.allowed.contains(name.as_str()) {
            seen.state = State::NotAllowed;
            seen.notes.push(match seen.is_agent {
                true => format!("{name} is an agent, and may review none of the files"),
                false => format!("{name} may review none of the files"),
            });
            return Ok(seen);
        }
        seen.state = State::Counts;
        Ok(seen)
    }
}

impl Demand {
    pub fn is_met(&self) -> bool {
        !self.accepted_by.is_empty()
    }
}

impl Reviews {
    /// Whether every file has the reviews that it needs.
    pub fn is_met(&self) -> bool {
        self.demands.iter().all(Demand::is_met)
    }

    /// The verdicts that count and reject the change.
    pub fn rejections(&self) -> impl Iterator<Item = &Seen> {
        let verdicts = self.verdicts.iter();
        verdicts
            .filter(|seen| seen.state == State::Counts && seen.verdict == Some(Verdict::Rejected))
    }
}
