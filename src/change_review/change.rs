//! What a change is, and who made it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::record::{DIR, SIGNATURE, Sides, Subject, digest, is_record};
use crate::bindings::Bindings;
use crate::config::Coordination;
use crate::error::{Error, Result};
use crate::git::{self, TrustedBase};
use crate::project::{CONFIG_FILE, Project};
use crate::snapshot::Snapshot;
use crate::ssh::{self, Commit, Members, Signer};
use crate::trace::Direction;

/// Somebody with a part in the commits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Author {
    pub name: String,
    /// Whether a key of this name signed a commit.
    pub confirmed: bool,
}

/// A commit whose author nobody knows for sure, although that matters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Doubt {
    pub commit: String,
    pub reason: String,
}

/// Everybody with a key. No name and no key is in both lists.
pub fn people(settings: &Coordination) -> Members {
    let lists = settings.members.iter().chain(&settings.verifiers);
    lists
        .map(|(name, keys)| (name.clone(), keys.clone()))
        .collect()
}

/// What `HEAD` changes since the merge base with the trusted revision.
pub fn subject(snapshot: &Snapshot, base: &TrustedBase) -> Result<Subject> {
    let project = &snapshot.project;
    let [merge_base] = &base.merge_bases[..] else {
        let name = &base.name;
        return Err(Error::usage(format!(
            "HEAD has several merge bases with {name}, so nobody can say what the change is; merge {name} into the branch"
        )));
    };
    let files = git::sides(project, &merge_base.commit, &git::head(project)?)?;
    let files = files.into_iter().filter(|(file, _)| !is_record(file));
    let files: BTreeMap<String, Sides> = files
        .map(|(file, [before, after])| (file, Sides { before, after }))
        .collect();
    Ok(Subject {
        project: git::prefix(project)?,
        requirements: requirements(snapshot, &files)?,
        settings: settings(&base.tip.read_text(CONFIG_FILE)?.unwrap_or_default())?,
        files,
    })
}

/// A digest that comments and the order of the tables do not change.
fn settings(text: &str) -> Result<String> {
    let table: toml::Table = toml::from_str(text)
        .map_err(|error| Error::usage(format!("{CONFIG_FILE} cannot be read: {error}")))?;
    let text = serde_json::to_string(&table).map_err(Error::Json)?;
    Ok(digest(&text))
}

// [impl:change-review/fr-003-requirements#1]
/// The requirements that the files define, are linked to or are bound to, with
/// what these rely on.
fn requirements(
    snapshot: &Snapshot,
    files: &BTreeMap<String, Sides>,
) -> Result<BTreeMap<String, String>> {
    let requirements = snapshot.requirements()?;
    let bindings = Bindings::load(&snapshot.project)?;
    let bound = files.keys().flat_map(|file| bindings.of_file(file));
    let bound: BTreeSet<&str> = bound.collect();
    let items = requirements.items.iter().enumerate();
    let origins = items.filter(|(_, item)| {
        files.contains_key(&item.file)
            || bound.contains(item.key.as_str())
            || item.links.iter().any(|link| files.contains_key(&link.file))
    });
    let origins: Vec<usize> = origins.map(|(index, _)| index).collect();
    let graph = &requirements.graph;
    let reached = graph.traverse(&origins, Direction::Upstream, None);
    let reached = reached.nodes.iter().map(|node| node.index);
    let all: BTreeSet<usize> = origins.iter().copied().chain(reached).collect();
    let all = all
        .into_iter()
        .filter_map(|index| requirements.items.get(index));
    let states = all.map(|item| {
        let revision = item.id.split_once('#').map_or("", |(_, revision)| revision);
        let title = item.title.as_deref().unwrap_or_default();
        let words = title.split_whitespace().chain(["\n"]);
        let words: Vec<&str> = words.chain(item.statement.split_whitespace()).collect();
        let text = digest(&words.join(" "));
        (item.key.clone(), format!("{revision} {text}"))
    });
    Ok(states.collect())
}

// [impl:change-review/fr-006#1]
/// Who has a part in the commits that the trusted revision does not have.
pub fn authors(
    project: &Project,
    base: &TrustedBase,
    settings: &Coordination,
) -> Result<(Vec<Author>, Vec<Doubt>)> {
    if git::is_shallow(project)? {
        return Err(Error::usage(
            "this clone has only a part of the history, so nobody can say who made the change; run `git fetch --unshallow`",
        ));
    }
    let git = git::runner(project);
    let people = people(settings);
    let since = format!("^{}", base.tip.commit);
    let dir = format!("{}{DIR}", git::prefix(project)?);
    let records = [".json".to_string(), format!(".json{SIGNATURE}")];
    let records = records.map(|end| format!(":(top,exclude,glob){dir}/*{end}"));
    // Git leaves out what does not matter for the result, such as a commit that was
    // reverted. Its author still had a part.
    let selection = [
        "--full-history",
        "--no-merges",
        "HEAD",
        &since,
        "--",
        ":(top)",
        &records[0],
        &records[1],
    ];
    let mut commits = ssh::signers(&git, &selection, &people)?;
    let merges = merges(&git, &since, &dir)?;
    if !merges.is_empty() {
        let merges = merges.iter().map(String::as_str);
        let selection: Vec<&str> = ["--no-walk"].into_iter().chain(merges).collect();
        commits.extend(ssh::signers(&git, &selection, &people)?);
    }
    let mut authors: BTreeMap<String, bool> = BTreeMap::new();
    let mut doubts = Vec::new();
    for commit in commits {
        let signer = match &commit.signer {
            Signer::Member(name) => Some(name),
            _ => None,
        };
        for name in named(&commit, &people, signer.is_none()) {
            authors.entry(name).or_default();
        }
        if let Some(name) = signer {
            authors.insert(name.clone(), true);
        }
        let reason = match &commit.signer {
            Signer::Member(_) => continue,
            Signer::Bad if !commit.is_foreign => "its signature is wrong",
            _ if !settings.require_signatures => continue,
            Signer::None => "it is not signed",
            _ => "nobody in [coordination] has the key that signed it",
        };
        doubts.push(Doubt {
            commit: commit.id,
            reason: reason.to_string(),
        });
    }
    let authors = authors.into_iter();
    let authors = authors.map(|(name, confirmed)| Author { name, confirmed });
    Ok((authors.collect(), doubts))
}

/// The people whom a commit names, and `with_author` also its author if that is
/// nobody with a key.
fn named(commit: &Commit, people: &Members, with_author: bool) -> BTreeSet<String> {
    let known = |named: &String| {
        let mut names = people.keys();
        names.find(|name| name.to_lowercase() == named.to_lowercase())
    };
    let mut found: BTreeSet<String> = commit.named.iter().filter_map(known).cloned().collect();
    if with_author && known(&commit.author).is_none() {
        found.insert(commit.author.clone());
    }
    found
}

/// The merges with something that Git would not have made of their parents. `dir`
/// has the records.
fn merges(git: &ssh::Git, since: &str, dir: &str) -> Result<Vec<String>> {
    let log = git(&[
        "log",
        "--merges",
        "--remerge-diff",
        "--name-only",
        "--no-renames",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-show-signature",
        "--format=%x01%H %P",
        "HEAD",
        since,
    ])?;
    let log = String::from_utf8_lossy(&log);
    let mut found = Vec::new();
    for entry in log.split('\u{1}').skip(1) {
        let mut lines = entry.lines().filter(|line| !line.is_empty());
        let mut commits = lines.next().unwrap_or_default().split(' ');
        let commit = commits.next().unwrap_or_default();
        // Git cannot repeat a merge of more than two.
        let is_repeated = commits.count() == 2;
        let is_record = |file: &str| {
            let inside = file.strip_prefix(dir);
            inside.is_some_and(|name| is_record(&format!("{DIR}{name}")))
        };
        if !is_repeated || lines.any(|file| !is_record(file)) {
            found.push(commit.to_string());
        }
    }
    Ok(found)
}
