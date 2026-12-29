//! The commits of the main branch and what they come from.

use std::collections::{HashMap, HashSet, VecDeque};

use super::{Members, Remote, Signer, line};
use crate::error::{Error, Result};
use crate::ssh;

/// Everything that a commit has behind it.
#[derive(Clone)]
pub struct History {
    /// From the newest, and a commit always before its parents.
    order: Vec<String>,
    parents: HashMap<String, Vec<String>>,
}

impl Remote {
    pub fn history(&self, tip: &str) -> Result<History> {
        let shallow = self.git(&["rev-parse", "--is-shallow-repository"])?;
        if line(&shallow) == "true" {
            return Err(Error::usage(
                "this shallow clone has only a part of the main branch, so nobody can tell what is integrated; \
                 run `git fetch --unshallow`",
            ));
        }
        let commits = self.git(&["rev-list", "--topo-order", "--parents", tip, "--"])?;
        let commits = String::from_utf8_lossy(&commits);
        let commits = commits.lines().filter_map(|line| {
            let mut ids = line.split(' ').map(str::to_string);
            Some((ids.next()?, ids.collect()))
        });
        let commits: Vec<(String, Vec<String>)> = commits.collect();
        Ok(History {
            order: commits.iter().map(|(commit, _)| commit.clone()).collect(),
            parents: commits.into_iter().collect(),
        })
    }

    pub fn is_ancestor(&self, before: &str, after: &str) -> bool {
        let args = ["merge-base", "--is-ancestor", before, after];
        before == after || self.git(&args).is_ok()
    }

    /// The full name of the branch that a bare repository calls its own.
    pub fn default_branch(&self) -> Result<String> {
        let name = self.git(&["symbolic-ref", "HEAD"])?;
        Ok(line(&name))
    }

    /// Where a branch of this repository is, by its full name.
    pub fn tip_here(&self, name: &str) -> Result<Option<String>> {
        let args = ["for-each-ref", "--format=%(objectname)", name];
        let tip = line(&self.git(&args)?);
        Ok(Some(tip).filter(|tip| !tip.is_empty()))
    }

    /// Whether the file with all branches has this one where it is now, so that its own
    /// file is not needed.
    pub fn is_packed(&self, name: &str) -> Result<bool> {
        let Some(tip) = self.tip_here(name)? else {
            return Ok(false);
        };
        let file = self.git(&["rev-parse", "--git-path", "packed-refs"])?;
        let packed = crate::files::read_text_optional(&self.root.join(line(&file)))?;
        let entry = format!("{tip} {name}");
        Ok(packed.is_some_and(|packed| packed.lines().any(|line| line == entry)))
    }

    /// Who signed one commit, with another list of people.
    pub fn signer_of(&self, commit: &str, members: &Members) -> Result<Signer> {
        let selection = ["--no-walk", commit];
        let commits = ssh::signers(&|args| self.git(args), &selection, members)?;
        let signer = commits.into_iter().next().map(|commit| commit.signer);
        Ok(signer.unwrap_or(Signer::None))
    }

    /// Whether the clone has a commit.
    pub fn has(&self, commit: &str) -> bool {
        let name = format!("{commit}^{{commit}}");
        self.git(&["cat-file", "-e", &name]).is_ok()
    }

    /// Where the working tree is.
    pub fn head(&self) -> Result<String> {
        let head = self.git(&["rev-parse", "--verify", "HEAD^{commit}"])?;
        Ok(line(&head))
    }

    /// The commit with this name in the clone.
    pub fn commit_named(&self, name: &str) -> Result<String> {
        let name = format!("{name}^{{commit}}");
        let args = [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &name,
        ];
        let commit = self.git(&args);
        let commit = commit.map_err(|_| {
            Error::usage(format!(
                "there is no commit {}",
                name.trim_end_matches("^{commit}")
            ))
        })?;
        Ok(line(&commit))
    }

    /// The author and the first line of the message of each commit.
    pub fn titles(&self, commits: &[&str]) -> Result<Vec<[String; 2]>> {
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let input = commits.join("\n") + "\n";
        let args = [
            "-c",
            "log.showSignature=false",
            "log",
            "--stdin",
            "--no-walk=unsorted",
            "--no-color",
            "--format=%an%x00%s",
        ];
        let log = self.git_with(&args, input.as_bytes())?;
        let log = String::from_utf8_lossy(&log);
        let titles = log.lines().map(|line| {
            let (author, title) = line.split_once('\0').unwrap_or((line, ""));
            [author.to_string(), title.to_string()]
        });
        Ok(titles.collect())
    }
}

// [impl:integration/fr-008-history#1]
impl History {
    pub fn has(&self, commit: &str) -> bool {
        self.parents.contains_key(commit)
    }

    pub fn parents(&self, commit: &str) -> &[String] {
        self.parents.get(commit).map_or(&[], Vec::as_slice)
    }

    pub fn newest_first(&self) -> impl Iterator<Item = &str> {
        self.order.iter().map(String::as_str)
    }

    /// Whether `before` is behind `after`, or the same. Usually it is close.
    pub fn continues(&self, before: &str, after: &str) -> bool {
        let mut seen: HashSet<&str> = HashSet::from([after]);
        let mut next: VecDeque<&str> = [after].into();
        while let Some(commit) = next.pop_front() {
            if commit == before {
                return true;
            }
            for parent in self.parents(commit) {
                if seen.insert(parent) {
                    next.push_back(parent);
                }
            }
        }
        false
    }

    /// Everything behind `after` and itself, without what is behind `before`.
    pub fn between(&self, before: Option<&str>, after: &str) -> HashSet<&str> {
        let behind = |commit: &str| -> HashSet<&str> {
            let Some((commit, _)) = self.parents.get_key_value(commit) else {
                return HashSet::new();
            };
            let mut seen: HashSet<&str> = HashSet::from([commit.as_str()]);
            let mut next: Vec<&str> = vec![commit];
            while let Some(commit) = next.pop() {
                let new = self.parents(commit).iter();
                next.extend(new.map(String::as_str).filter(|parent| seen.insert(parent)));
            }
            seen
        };
        let old = before.map(behind).unwrap_or_default();
        let mut new = behind(after);
        new.retain(|commit| !old.contains(commit));
        new
    }
}
