//! The branch `specknit/claims` of a Git remote. This is the only module that
//! talks to another machine, and only `specknit claim` uses it.
//!
//! The branch is a list: each commit adds one text, `entry.json`, and its only
//! parent is the commit before. A push without force moves the branch only if
//! nobody else did so since, and that decides who was first. What the texts mean
//! is up to the caller.
//!
//! `git` asks with the configuration of the user: address, credentials, proxy.
//! Nothing in the working tree, the index or the branches of the clone changes.
//! What was fetched stays reachable under `refs/specknit/`, so that the next
//! command does not fetch it again.

mod history;
mod push;

use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::project::Project;
use crate::ssh;

pub use crate::ssh::{Commit, Members, Signer};
pub use history::History;
pub use push::Move;

pub const BRANCH: &str = "specknit/claims";
/// Below this name are the commits that somebody handed over.
pub const SUBMITTED: &str = "specknit/submitted";
/// Nothing is ever kept here. A push shows whether the remote lets it through.
pub const PROBE: &str = "specknit/probe";
/// The text of a commit.
const FILE: &str = "entry.json";
const README: &str = "# Claims of tasks\n\n\
    This branch is written by `specknit claim`. Each commit is one change, and `entry.json` has it. Do not\n\
    edit, merge or delete the branch: `specknit claim list` shows what it says.\n";

/// A remote of the clone.
pub struct Remote {
    root: PathBuf,
    /// As the user named it.
    pub name: String,
    /// The main branch, or `None` for the one that the remote calls its own.
    branch: Option<String>,
    /// Where the commits of this remote are kept.
    refs: String,
}

/// Where the branches of the remote are at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tips {
    /// The name of the main branch.
    pub branch: String,
    pub main: String,
    /// `None` if nobody claimed anything yet.
    pub ledger: Option<String>,
}

/// One commit of the ledger.
#[derive(Debug, Clone)]
pub struct Record {
    pub commit: String,
    pub signer: Signer,
    /// `None` if the commit has no text or not one parent.
    pub text: Option<Vec<u8>>,
}

/// What became of a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pushed {
    /// The remote said that the branch is at the new commit.
    Accepted,
    /// The remote said no, with its reason. Somebody may have been faster.
    Rejected(String),
    /// There was no answer, so nobody knows whether it arrived.
    NoAnswer(String),
}

impl Remote {
    pub fn new(project: &Project, name: &str, branch: Option<&str>) -> Result<Self> {
        let root = project.repository_root().to_path_buf();
        let remote = Self {
            root,
            name: name.to_string(),
            branch: branch.map(str::to_string),
            refs: format!("refs/specknit/{}", short_hash(name)),
        };
        remote
            .git(&["rev-parse", "--git-dir"])
            .map_err(|error| error.within("claims need a Git repository"))?;
        Ok(remote)
    }

    /// The repository itself, for a hook that runs in it.
    pub fn here(dir: &Path) -> Result<Self> {
        let remote = Self {
            root: dir.to_path_buf(),
            name: ".".to_string(),
            branch: None,
            refs: "refs/specknit/hook".to_string(),
        };
        remote.git(&["rev-parse", "--git-dir"])?;
        Ok(remote)
    }

    // [impl:claims/fr-010#1]
    /// Ask the remote where its branches are, and fetch what is new. An error
    /// means that nobody knows.
    pub fn ask(&self) -> Result<Tips> {
        // Read before asking: another command in this clone can only be ahead.
        let known = self.kept("claims");
        let ledger = format!("refs/heads/{BRANCH}");
        let main = self
            .branch
            .as_ref()
            .map(|name| format!("refs/heads/{name}"));
        let mut args = vec!["ls-remote", "--symref", "--end-of-options", &self.name];
        args.push(main.as_deref().unwrap_or("HEAD"));
        args.push(&ledger);
        let listing = self.git(&args).map_err(|error| {
            let name = &self.name;
            error.within(format!("the remote {name} cannot be asked"))
        })?;
        let listing = String::from_utf8_lossy(&listing);
        let mut branch = self.branch.clone();
        let (mut main_at, mut ledger_at) = (None, None);
        check_names(&listing, &ledger)?;
        for line in listing.lines() {
            let Some((value, name)) = line.split_once('\t') else {
                continue;
            };
            if let Some(target) = value.strip_prefix("ref: ") {
                if name == "HEAD" && self.branch.is_none() {
                    let target = target.strip_prefix("refs/heads/").unwrap_or(target);
                    branch = Some(target.to_string());
                }
            } else if name == ledger {
                ledger_at = Some(value.to_string());
            } else if name == main.as_deref().unwrap_or("HEAD") {
                main_at = Some(value.to_string());
            }
        }
        let Some(main) = main_at else {
            return Err(Error::usage(match &self.branch {
                Some(name) => format!("the remote {} has no branch {name}", self.name),
                None => format!(
                    "the remote {} does not say which branch is its main one; name it with --branch",
                    self.name
                ),
            }));
        };
        let tips = Tips {
            branch: branch.unwrap_or_else(|| "HEAD".to_string()),
            main,
            ledger: ledger_at,
        };
        self.fetch(&tips)?;
        self.check_history(known.as_deref(), tips.ledger.as_deref())?;
        self.keep("main", &tips.main);
        if let Some(ledger) = &tips.ledger {
            self.keep("claims", ledger);
        }
        Ok(tips)
    }

    // [impl:stale-claims/fr-003-seen#1]
    /// What the last command in this clone has seen, without asking the remote.
    /// `None` if there was no command yet, or no claim.
    pub fn last_seen(&self) -> Option<Tips> {
        Some(Tips {
            branch: "the main branch".to_string(),
            main: self.kept("main")?,
            ledger: Some(self.kept("claims")?),
        })
    }

    // [impl:claims/fr-008-signer#1]
    /// Whose key signs here. It signs an empty commit that is never pushed,
    /// because Git has several ways to choose a key.
    pub fn signer(&self, members: &Members) -> Result<Signer> {
        let commit = self.commit(None, "", "Who am I?", true)?;
        let commits = ssh::log(&|args| self.git(args), &commit, members)?;
        let signer = commits.into_iter().next().map(|commit| commit.signer);
        Ok(signer.unwrap_or(Signer::None))
    }

    // [impl:stale-claims/fr-007-commits#1]
    /// The commits of `HEAD` that the main branch does not have. Merges are left out:
    /// they join what others made.
    pub fn own_commits(&self, tips: &Tips, members: &Members) -> Result<Vec<Commit>> {
        let main = format!("^{}", tips.main);
        ssh::signers(
            &|args| self.git(args),
            &["--no-merges", "HEAD", &main],
            members,
        )
    }

    // [impl:integration/fr-005-vouched#1]
    /// The commits of `HEAD` that are neither on the main branch nor behind one of
    /// `submitted`, merges included.
    pub fn added(&self, tips: &Tips, submitted: &[&str], members: &Members) -> Result<Vec<Commit>> {
        let known = submitted.iter().copied().chain([&*tips.main]);
        let known: Vec<String> = known.map(|commit| format!("^{commit}")).collect();
        let mut selection = vec!["HEAD"];
        selection.extend(known.iter().map(String::as_str));
        ssh::signers(&|args| self.git(args), &selection, members)
    }

    /// The files that a commit changed. None for a merge, which nobody can tell.
    pub fn changed_by(&self, commit: &Commit) -> Result<Vec<String>> {
        if commit.parents != 1 {
            return Ok(Vec::new());
        }
        let args = [
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-z",
            "-r",
        ];
        let files = self.git(&[&args[..], &[&commit.id]].concat())?;
        let files = String::from_utf8_lossy(&files);
        let files = files.split('\0').filter(|file| !file.is_empty());
        Ok(files.map(str::to_string).collect())
    }

    fn fetch(&self, tips: &Tips) -> Result<()> {
        let wanted = std::iter::once(&tips.main).chain(&tips.ledger);
        self.fetch_commits(wanted)
    }

    fn fetch_commit(&self, commit: &String) -> Result<()> {
        self.fetch_commits(std::iter::once(commit))
    }

    fn fetch_commits<'a>(&self, wanted: impl Iterator<Item = &'a String>) -> Result<()> {
        let missing = wanted.filter(|commit| {
            let commit = format!("{commit}^{{commit}}");
            self.git(&["cat-file", "-e", &commit]).is_err()
        });
        let missing: Vec<&str> = missing.map(String::as_str).collect();
        if missing.is_empty() {
            return Ok(());
        }
        let options = [
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--no-recurse-submodules",
            "--no-auto-maintenance",
            "--end-of-options",
            &self.name,
        ];
        let fetched = self.git(&[&options[..], &missing].concat());
        fetched.map(drop).map_err(|error| {
            let name = &self.name;
            error.within(format!("the remote {name} cannot be asked"))
        })
    }

    // [impl:claims/fr-001-commit#1]
    /// A ledger that does not continue what this clone has seen was rewritten, and
    /// the claims of somebody may be gone.
    fn check_history(&self, known: Option<&str>, now: Option<&str>) -> Result<()> {
        let Some(known) = known else {
            return Ok(());
        };
        let continues = now.is_some_and(|now| {
            let args = ["merge-base", "--is-ancestor", known, now];
            known == now || self.git(&args).is_ok()
        });
        if continues {
            return Ok(());
        }
        let (name, refs) = (&self.name, &self.refs);
        Err(Error::usage(format!(
            "the branch {BRANCH} of {name} was replaced or deleted: it does not continue {known}, which this \
             clone has seen. Find out who did that. To accept it, run `git update-ref -d {refs}/claims`"
        )))
    }

    fn kept(&self, name: &str) -> Option<String> {
        let name = format!("{}/{name}", self.refs);
        let args = [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &name,
        ];
        self.git(&args).ok().map(|commit| line(&commit))
    }

    /// Only spares work, so another command that does the same is no problem.
    fn keep(&self, name: &str, commit: &str) {
        let name = format!("{}/{name}", self.refs);
        let _ = self.git(&["update-ref", &name, commit]);
    }

    /// The commits of the ledger after `known`, from the oldest.
    pub fn records(
        &self,
        known: Option<&str>,
        tip: &str,
        members: &Members,
    ) -> Result<Vec<Record>> {
        if known.is_none() {
            self.check_complete(tip)?;
        }
        let range = match known {
            Some(known) => format!("{known}..{tip}"),
            None => tip.to_string(),
        };
        let commits = ssh::log(&|args| self.git(args), &range, members)?;
        let names = commits
            .iter()
            .map(|commit| format!("{}:{FILE}\n", commit.id));
        let texts = self.texts(&names.collect::<String>(), commits.len())?;
        let records = commits.into_iter().zip(texts).map(|(commit, text)| Record {
            text: text.filter(|_| commit.parents <= 1),
            commit: commit.id,
            signer: commit.signer,
        });
        Ok(records.collect())
    }

    /// A shallow clone can end in the middle of the ledger, and the claims before
    /// that would look free.
    fn check_complete(&self, tip: &str) -> Result<()> {
        let first = self.git(&["rev-list", "--first-parent", "--max-parents=0", tip])?;
        for commit in line(&first).lines() {
            let raw = self.git(&["cat-file", "commit", commit])?;
            let raw = String::from_utf8_lossy(&raw);
            let mut header = raw.lines().take_while(|line| !line.is_empty());
            if header.any(|line| line.starts_with("parent ")) {
                return Err(Error::usage(format!(
                    "this shallow clone has only a part of {BRANCH}; run `git fetch --unshallow`"
                )));
            }
        }
        Ok(())
    }

    /// A file in each of the commits, or `None` if it has none.
    pub fn files(&self, commits: &[&str], file: &str) -> Result<Vec<Option<Vec<u8>>>> {
        let names = commits.iter().map(|commit| format!("{commit}:{file}\n"));
        self.texts(&names.collect::<String>(), commits.len())
    }

    /// The content of each named object, or `None` if there is none.
    fn texts(&self, names: &str, count: usize) -> Result<Vec<Option<Vec<u8>>>> {
        let output = self.git_with(&["cat-file", "--batch"], names.as_bytes())?;
        let mut rest = &output[..];
        let mut texts = Vec::with_capacity(count);
        let broken = || Error::usage("git cat-file gave an answer that cannot be read");
        for _ in 0..count {
            let end = rest
                .iter()
                .position(|byte| *byte == b'\n')
                .ok_or_else(broken)?;
            let header = String::from_utf8_lossy(&rest[..end]).into_owned();
            rest = &rest[end + 1..];
            if header.ends_with(" missing") {
                texts.push(None);
                continue;
            }
            let size = header.rsplit(' ').next().and_then(|size| size.parse().ok());
            let size: usize = size.ok_or_else(broken)?;
            let text = rest.get(..size).ok_or_else(broken)?;
            texts.push(header.contains(" blob ").then(|| text.to_vec()));
            rest = rest.get(size + 1..).ok_or_else(broken)?;
        }
        Ok(texts)
    }

    /// A commit with a text on top of `parent`, not pushed yet.
    pub fn commit(
        &self,
        parent: Option<&str>,
        text: &str,
        title: &str,
        is_signed: bool,
    ) -> Result<String> {
        let write = ["hash-object", "-w", "--stdin"];
        let entry = line(&self.git_with(&write, text.as_bytes())?);
        let readme = line(&self.git_with(&write, README.as_bytes())?);
        let tree = format!("100644 blob {readme}\tREADME.md\n100644 blob {entry}\t{FILE}\n");
        let tree = line(&self.git_with(&["mktree"], tree.as_bytes())?);
        // Without a pipeline: there is nothing to build.
        let message = format!("{title}\n\n[skip ci]\n");
        let mut args = vec!["-c", "gpg.format=ssh", "commit-tree"];
        args.push(if is_signed { "-S" } else { "--no-gpg-sign" });
        if let Some(parent) = parent {
            args.extend(["-p", parent]);
        }
        args.push(&tree);
        let commit = self.git_with(&args, message.as_bytes());
        let commit = commit.map_err(|error| match is_signed {
            true => error.within(format!("the claim cannot be signed; {}", ssh::HINT)),
            false => error,
        })?;
        Ok(line(&commit))
    }

    /// A setting of Git, if it has a value.
    pub fn setting(&self, name: &str) -> Option<String> {
        let value = self.git(&["config", "--get", name]).ok()?;
        Some(line(&value)).filter(|value| !value.is_empty())
    }

    fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        self.git_with(args, &[])
    }

    fn git_with(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
        let output = self.output(args, input)?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let message = String::from_utf8_lossy(&output.stderr);
        let mut names = args.iter().filter(|arg| !arg.contains(['.', '=']));
        let name = names.find(|arg| !arg.starts_with('-')).unwrap_or(&"");
        Err(Error::usage(format!("git {name}: {}", message.trim())))
    }

    fn output(&self, args: &[&str], input: &[u8]) -> Result<Output> {
        let root: &Path = &self.root;
        let failed = |error| Error::io("run git in", root)(error);
        // A file instead of a pipe: Git may answer before it has read everything.
        let mut file = tempfile::tempfile().map_err(failed)?;
        file.write_all(input).map_err(failed)?;
        file.rewind().map_err(failed)?;
        let mut command = Command::new("git");
        command.args(["-c", "core.quotePath=false", "-c", "push.gpgSign=false"]);
        let output = command
            .args(args)
            .current_dir(root)
            // The answers are read.
            .env("LC_ALL", "C")
            .env("GIT_OPTIONAL_LOCKS", "0")
            // Everybody who can push could show another commit in place of this one.
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .stdin(Stdio::from(file))
            .output();
        output.map_err(failed)
    }
}

/// Git looks for a branch by the end of its name. So `refs/heads/refs/heads/x` would
/// get what is meant for `refs/heads/x`.
fn check_names(listing: &str, name: &str) -> Result<()> {
    let end = format!("/{name}");
    let names = listing.lines().filter_map(|line| line.split_once('\t'));
    match names
        .map(|(_, name)| name)
        .find(|name| name.ends_with(&end))
    {
        Some(other) => Err(Error::usage(format!(
            "the remote has {other}, which Git confuses with {name}; delete it first"
        ))),
        None => Ok(()),
    }
}

fn line(output: &[u8]) -> String {
    String::from_utf8_lossy(output).trim().to_string()
}

/// Any name of a remote, also an address, as a part of the name of a ref.
fn short_hash(name: &str) -> String {
    let hash = Sha256::digest(name.as_bytes());
    hash.iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
