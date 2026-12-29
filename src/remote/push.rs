//! What is sent to the remote: the ledger alone, or together with other branches.

use super::{BRANCH, PROBE, Pushed, Remote, Tips, check_names};
use crate::error::{Error, Result};

/// What Git says if the hook `reference-transaction` of the remote refused. The
/// remote gives no other answer then.
const ABORTED: [&str; 2] = ["aborted by hook", "reference-transaction hook"];

/// A branch that goes along with the ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub branch: String,
    /// The commit where it has to be, or `None` if it must not exist.
    pub from: Option<String>,
    pub to: String,
}

/// What the remote did with a commit that has no entry.
pub struct Probed {
    pub pushed: Pushed,
    /// Everything that it said.
    pub said: String,
    /// Whether the branch has the commit now.
    pub is_there: bool,
}

struct Answer {
    pushed: Pushed,
    said: String,
}

impl Remote {
    // [impl:claims/fr-002-push#1]
    /// Move the ledger to `commit`, which nobody has but us: a push of a commit that
    /// the remote already has succeeds and says nothing about who was first.
    pub fn push(&self, commit: &str) -> Result<Pushed> {
        let target = format!("refs/heads/{BRANCH}");
        let refspec = format!("{commit}:{target}");
        let answer = self.send(&target, &[], &[refspec])?;
        if answer.pushed == Pushed::Accepted {
            self.keep("claims", commit);
        }
        Ok(answer.pushed)
    }

    // [impl:integration/fr-005-push#1]
    /// The same together with other branches: the remote moves all of them, or none.
    /// Each has to be where it was when somebody looked, also if the new commit
    /// would fit to another place.
    pub fn push_with(&self, tips: &Tips, commit: &str, moves: &[Move]) -> Result<Pushed> {
        if moves.is_empty() {
            return self.push(commit);
        }
        let ledger = Move {
            branch: BRANCH.to_string(),
            from: tips.ledger.clone(),
            to: commit.to_string(),
        };
        let mut options = vec!["--atomic".to_string()];
        let mut refspecs = Vec::new();
        for one in moves.iter().chain([&ledger]) {
            let target = format!("refs/heads/{}", one.branch);
            let from = one.from.as_deref().unwrap_or_default();
            options.push(format!("--force-with-lease={target}:{from}"));
            refspecs.push(format!("{}:{target}", one.to));
        }
        let target = format!("refs/heads/{BRANCH}");
        let answer = self.send(&target, &options, &refspecs)?;
        if answer.pushed == Pushed::Accepted {
            self.keep("claims", commit);
            for one in moves.iter().filter(|one| one.branch == tips.branch) {
                self.keep("main", &one.to);
            }
        }
        Ok(answer.pushed)
    }

    /// Where a branch of the remote is.
    pub fn tip_of(&self, branch: &str) -> Result<Option<String>> {
        let name = format!("refs/heads/{branch}");
        let args = ["ls-remote", "--end-of-options", &self.name, &name];
        let listing = self.git(&args)?;
        let listing = String::from_utf8_lossy(&listing);
        check_names(&listing, &name)?;
        let mut lines = listing.lines().filter_map(|line| line.split_once('\t'));
        let own = lines.find(|(_, other)| *other == name);
        Ok(own.map(|(commit, _)| commit.to_string()))
    }

    /// Clean up. Nothing depends on whether that works.
    pub fn delete(&self, branch: &str) {
        let target = format!("refs/heads/{branch}");
        let _ = self.send(&target, &[], &[format!(":{target}")]);
    }

    // [impl:integration/fr-007-probe#1]
    /// Try to move the branch for probes to a new commit without an entry. If an older
    /// probe could not be deleted, the new one continues it: otherwise the remote
    /// could refuse it for that alone.
    pub fn probe(&self, tips: &Tips) -> Result<Probed> {
        let title = "Does the remote let this through?";
        let before = self.tip_of(PROBE)?;
        if let Some(before) = &before {
            self.fetch_commit(before)?;
        }
        let parent = before.as_ref().unwrap_or(&tips.main);
        let commit = self.commit(Some(parent), "", title, false)?;
        let target = format!("refs/heads/{PROBE}");
        let before = before.unwrap_or_default();
        let options = [format!("--force-with-lease={target}:{before}")];
        let answer = self.send(&target, &options, &[format!("{commit}:{target}")])?;
        let is_there = self.tip_of(PROBE)?.as_deref() == Some(&*commit);
        if is_there {
            self.delete(PROBE);
        }
        Ok(Probed {
            pushed: answer.pushed,
            said: answer.said,
            is_there,
        })
    }

    /// `target` is the branch whose answer counts. Together with others, they have
    /// the same one.
    fn send(&self, target: &str, options: &[String], refspecs: &[String]) -> Result<Answer> {
        // A refspec without a source deletes the branch.
        let is_whole = |spec: &&String| spec.split(':').next().is_some_and(|id| id.len() >= 40);
        if refspecs.len() > 1 && !refspecs.iter().all(|spec| is_whole(&spec)) {
            return Err(Error::usage(
                "a push without a commit would delete a branch",
            ));
        }
        let mut args = vec![
            "push",
            "--porcelain",
            // A hook for code, such as one that runs all tests, is not for this branch.
            "--no-verify",
            "--no-follow-tags",
            "--recurse-submodules=no",
        ];
        args.extend(options.iter().map(String::as_str));
        args.extend(["--end-of-options", &self.name]);
        args.extend(refspecs.iter().map(String::as_str));
        let output = self.output(&args, &[])?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        // `<flag>\t<from>:<to>\t<summary>`
        let answers = stdout.lines().filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (flag, refs) = (parts.next()?, parts.next()?);
            Some((flag, refs, parts.next().unwrap_or_default()))
        });
        let answers: Vec<_> = answers.collect();
        let own = answers
            .iter()
            .find(|(_, refs, _)| refs.ends_with(&format!(":{target}")));
        // If one of several is refused, Git does not always name the others.
        let refused = answers.iter().find(|(flag, _, _)| *flag == "!");
        let with = |summary: &str| match stderr.is_empty() {
            true => summary.to_string(),
            false => format!("{summary}\n{stderr}"),
        };
        let pushed = match (own, refused) {
            (Some((flag, _, _)), None)
                if output.status.success() && [" ", "*", "+"].contains(flag) =>
            {
                Pushed::Accepted
            }
            (_, Some((_, _, summary))) if !is_lost(summary) => Pushed::Rejected(with(summary)),
            _ if ABORTED.iter().any(|words| stderr.contains(words)) => {
                Pushed::Rejected(stderr.clone())
            }
            _ => Pushed::NoAnswer(stderr.clone()),
        };
        Ok(Answer {
            pushed,
            said: format!("{stdout}\n{stderr}"),
        })
    }
}

/// Whether the remote was cut off before it could answer for the branch.
fn is_lost(summary: &str) -> bool {
    summary.contains("[remote failure]") || summary.contains("(remote failed to report status)")
}
