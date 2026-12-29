//! `specknit claim audit`: what got to the main branch without an entry.

use std::collections::HashSet;

use serde::Serialize;

use super::Options;
use super::base::Base;
use super::reading::Reading;
use super::report::short;
use crate::error::{Error, Outcome, Result};
use crate::ledger::NotCounted;
use crate::output::Report;
use crate::project::Project;
use crate::remote::{History, Remote};

#[derive(Debug, Serialize)]
pub struct AuditReport {
    pub ok: bool,
    pub remote: String,
    pub branch: String,
    /// The commit of the main branch.
    pub tip: String,
    /// Older commits are not looked at. `None` if nobody claimed anything yet.
    pub since: Option<String>,
    pub integrated: Vec<Entry>,
    /// A merge stands for everything that it brought.
    pub without_entry: Vec<Commit>,
    /// Entries about the main branch that do not count.
    pub not_counted: Vec<NotCounted>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub commit: String,
    pub by: String,
    /// Whether a verifier signed the verdict.
    pub attested: bool,
    /// Whether the main branch had the work before the verdict.
    pub merged: bool,
    pub tasks: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Commit {
    pub commit: String,
    pub author: String,
    pub title: String,
}

// [impl:integration/fr-008#1]
/// Hold the main branch against the ledger.
pub fn audit(project: &Project, options: &Options, since: Option<&str>) -> Result<AuditReport> {
    let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
    let tips = remote.ask()?;
    let base = Base::load(project, &tips.main, &tips.branch)?;
    let mut reading = Reading::default();
    reading.update(&remote, &tips, &base.settings, &base.project)?;
    let history = remote.history(&tips.main)?;
    let ledger = &reading.ledger;
    let since = match since {
        Some(since) => {
            let since = remote.commit_named(since)?;
            if !history.has(&since) {
                let branch = &tips.branch;
                return Err(Error::usage(format!("{since} is not on {branch}")));
            }
            Some(since)
        }
        None => {
            let claimed = ledger.claims().iter().map(|held| held.first_base.as_str());
            let integrated = ledger.integrated().iter();
            let integrated = integrated.map(|entry| entry.finish.base.as_str());
            let known = claimed.chain(integrated).filter(|base| history.has(base));
            // The one that all others continue.
            let first = known.reduce(|a, b| if history.continues(b, a) { b } else { a });
            first.map(str::to_string)
        }
    };
    let mut open = match &since {
        Some(since) => history.between(Some(since), &tips.main),
        None => HashSet::new(),
    };
    for entry in ledger
        .integrated()
        .iter()
        .filter(|entry| reading.covers(entry))
    {
        let finish = &entry.finish;
        for commit in history.between(Some(&finish.base), &finish.candidate) {
            open.remove(commit);
        }
    }
    let open = steps(&history, &open);
    let titles = remote.titles(&open)?;
    let without_entry = open
        .iter()
        .zip(titles)
        .map(|(commit, [author, title])| Commit {
            commit: (*commit).to_string(),
            author,
            title,
        });
    let without_entry: Vec<Commit> = without_entry.collect();
    let integrated = ledger.integrated().iter().map(|entry| Entry {
        commit: entry.finish.candidate.clone(),
        by: entry.by.name.clone(),
        attested: entry.by.verifier,
        merged: entry.finish.merged,
        tasks: entry.tasks.clone(),
        reason: entry.finish.reason.clone(),
    });
    Ok(AuditReport {
        ok: without_entry.is_empty(),
        remote: remote.name.clone(),
        branch: tips.branch.clone(),
        tip: tips.main.clone(),
        since,
        integrated: integrated.collect(),
        without_entry,
        not_counted: ledger.not_counted.clone(),
    })
}

/// The commits of `open`, from the newest, without those that only a merge of them
/// brought.
fn steps<'a>(history: &'a History, open: &HashSet<&str>) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut brought: HashSet<&str> = HashSet::new();
    // What the main branch itself went through is a step, even if a merge has it too.
    let mut own: HashSet<&str> = HashSet::new();
    let mut next = history.newest_first().next();
    while let Some(commit) = next {
        own.insert(commit);
        next = history.parents(commit).first().map(String::as_str);
    }
    for commit in history.newest_first() {
        if !open.contains(commit) {
            continue;
        }
        let is_brought = brought.contains(commit) && !own.contains(commit);
        if !is_brought {
            found.push(commit);
        }
        let parents = history.parents(commit).iter().enumerate();
        for (number, parent) in parents {
            if number > 0 || is_brought {
                brought.insert(parent);
            }
        }
    }
    found
}

impl Report for AuditReport {
    fn text(&self) -> String {
        let Some(since) = &self.since else {
            return "Nobody claimed or integrated anything yet, so there is nothing to compare"
                .into();
        };
        let mut lines = vec![format!(
            "{} of {} from {} to {}",
            self.branch,
            self.remote,
            short(since),
            short(&self.tip)
        )];
        for entry in &self.integrated {
            let what = match (&entry.reason, entry.tasks.is_empty()) {
                (Some(reason), true) => format!("without a claim: {reason}"),
                _ => entry.tasks.join(", "),
            };
            let verdict = match entry.attested {
                true => "attested",
                false => "reported",
            };
            let merged = match entry.merged {
                true => ", after it was merged",
                false => "",
            };
            let (commit, by) = (short(&entry.commit), &entry.by);
            lines.push(format!("  {commit}  {what}  ({verdict} by {by}{merged})"));
        }
        lines.push(String::new());
        for commit in &self.without_entry {
            let id = short(&commit.commit);
            lines.push(format!(
                "✘ {id} has no finish entry: {} ({})",
                commit.title, commit.author
            ));
        }
        for entry in &self.not_counted {
            let place = short(&entry.place);
            lines.push(format!(
                "⚠ the entry {place} does not count: {}",
                entry.reason
            ));
        }
        if self.ok {
            lines.push("✔ every commit has a finish entry".to_string());
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
