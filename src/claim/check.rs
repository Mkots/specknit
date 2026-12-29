//! `specknit claim check`: whether a change fits the claims of who made it.
//!
//! The main branch, the settings and the ledger come from the remote. The change
//! is only read, and says nothing about its own rules.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::base::Base;
use super::reading::{Reading, keys};
use super::stale::{Assessment, Freshness};
use super::{Options, is_rule, own_name};
use crate::change_review;
use crate::context::tasks::without_box;
use crate::error::{Error, Outcome, Result};
use crate::files::{self, covers};
use crate::git::{self, Comparison};
use crate::ledger::{Held, Holder, Ledger, Owner, Refusal, State, own};
use crate::output::Report;
use crate::project::Project;
use crate::remote::{Remote, Signer, Tips};

/// What is checked.
pub struct Subject {
    /// IDs. Without any, the claims of the owner that the change is about.
    pub claims: Vec<String>,
    /// The commits of `HEAD`, which belong to who made them, instead of the working
    /// tree, which belongs to who asks.
    pub commits: bool,
}

/// Why the change does not fit.
#[derive(Debug, Serialize)]
#[serde(tag = "problem", rename_all = "kebab-case")]
pub enum Problem {
    /// The claim is not there, ended or belongs to somebody else.
    Claim {
        claim: String,
        #[serde(flatten)]
        refusal: Refusal,
        reason: String,
    },
    /// See `claims` for what changed.
    Stale { claim: String, task: String },
    /// Nobody can tell whether the claim is stale.
    Unknown {
        claim: String,
        task: String,
        reason: String,
    },
    /// The task is done on the main branch.
    Done { claim: String, task: String },
    /// Something changed, and the owner has no claim for any of it.
    NoClaim { owners: Vec<String> },
    OutOfScope {
        file: String,
        /// Who has it, as task and owner.
        #[serde(skip_serializing_if = "Option::is_none")]
        held_by: Option<[String; 2]>,
    },
    /// More than the boxes of the claimed tasks.
    Tasks {
        file: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<usize>,
        reason: String,
    },
    /// Nobody knows for sure who made it.
    Commit { commit: String, reason: String },
}

#[derive(Debug, Serialize)]
pub struct Checked {
    #[serde(flatten)]
    pub held: Held,
    #[serde(flatten)]
    pub assessment: Assessment,
}

#[derive(Debug, Serialize)]
pub struct CheckReport {
    pub ok: bool,
    pub remote: String,
    pub branch: String,
    /// The commit of the main branch that the claims are held against.
    pub base: String,
    /// Where the change begins.
    pub merge_base: String,
    pub ledger: Option<String>,
    /// Who the change belongs to.
    pub owners: Vec<Owner>,
    pub claims: Vec<Checked>,
    /// From the root of the repository.
    pub changed_files: Vec<String>,
    pub problems: Vec<Problem>,
}

/// What a change is held against.
pub(super) struct Ground<'a> {
    pub project: &'a Project,
    pub remote: &'a Remote,
    pub tips: &'a Tips,
    /// The commit of the main branch where the change begins.
    pub base: &'a Base,
    pub ledger: &'a Ledger,
}

/// Whose change it is.
pub(super) enum By {
    /// The working tree belongs to who asks.
    Caller,
    /// The commits of `HEAD` belong to who made them.
    Makers,
    /// The commits of `HEAD` belong to who asks for their own claims, or handed them
    /// over with an entry that names the commit. Otherwise to who made them.
    Vouched,
    /// The commits are on the main branch already, maybe as others made them.
    Merged,
}

/// Hold a change against the claims on the remote.
pub fn check(project: &Project, options: &Options, subject: &Subject) -> Result<CheckReport> {
    let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
    let tips = remote.ask()?;
    let mut base = Base::load(project, &tips.main, &tips.branch)?;
    let mut reading = Reading::default();
    reading.update(&remote, &tips, &base.settings, &base.project)?;
    base.settle(&reading.ledger.finished());
    let ground = Ground {
        project,
        remote: &remote,
        tips: &tips,
        base: &base,
        ledger: &reading.ledger,
    };
    let by = match subject.commits {
        true => By::Makers,
        false => By::Caller,
    };
    ground.check(&subject.claims, &by)
}

impl Ground<'_> {
    // [impl:stale-claims/fr-006#1]
    pub fn check(&self, ids: &[String], by: &By) -> Result<CheckReport> {
        let Ground {
            project,
            remote,
            tips,
            base,
            ledger,
        } = *self;
        let mut problems = Vec::new();
        let owners = match by {
            By::Makers => makers(remote, tips, base, &mut problems)?,
            By::Caller => vec![own_name(remote, tips, &base.settings)?.0],
            By::Merged => holders(ledger, ids),
            By::Vouched => {
                let (caller, _) = own_name(remote, tips, &base.settings)?;
                let is_vouched = |id: &String| {
                    let held = ledger.find(id);
                    held.is_some_and(|held| held.state == State::Submitted || held.is_of(&caller))
                };
                match ids.iter().all(is_vouched) {
                    true => {
                        self.check_added(ids, &caller, &mut problems)?;
                        holders(ledger, ids)
                    }
                    false => makers(remote, tips, base, &mut problems)?,
                }
            }
        };

        // The files of other projects in the repository count as well.
        let repository = Project::at(project.repository_root().to_path_buf());
        let is_committed = !matches!(by, By::Caller);
        let mut comparison = match is_committed {
            true => Comparison::of_commits(&repository, &base.commit)?,
            false => Comparison::new(&repository, &base.commit)?,
        };
        // [impl:change-review/fr-004-claims#1]
        comparison
            .changed_files
            .retain(|file, _| !is_record(file, base));
        let change = Changes::read(&repository, base, &comparison, is_committed)?;

        let done = base.done();
        let holding = |held: &&Held| held.is_open() && !done.contains(&held.key());
        let mut claims: Vec<&Held> = Vec::new();
        if ids.is_empty() {
            let own = ledger.all_active().filter(holding).filter(|held| {
                held.project == base.project && owners.iter().any(|owner| held.is_of(owner))
            });
            let is_about =
                |held: &&Held| comparison.changed_files.is_empty() || change.touches(held, base);
            claims.extend(own.filter(is_about));
            if claims.is_empty() && !comparison.changed_files.is_empty() {
                let owners = owners.iter().map(|owner| owner.name.clone()).collect();
                problems.push(Problem::NoClaim { owners });
            }
        }
        for id in ids {
            match own(ledger, id, &owners) {
                Ok(held) => claims.push(held),
                Err(refusal) => problems.push(Problem::Claim {
                    claim: id.clone(),
                    reason: refusal.text(),
                    refusal,
                }),
            }
        }

        let mut checked = Vec::new();
        for held in &claims {
            let assessment = base.assess(held)?;
            let (claim, task) = (held.claim.id.clone(), held.key());
            match assessment.freshness {
                Freshness::Current => {}
                Freshness::Stale => problems.push(Problem::Stale { claim, task }),
                Freshness::Done => problems.push(Problem::Done { claim, task }),
                Freshness::Unknown => {
                    let reason = assessment.reason.clone().unwrap_or_default();
                    problems.push(Problem::Unknown {
                        claim,
                        task,
                        reason,
                    });
                }
            }
            checked.push(Checked {
                held: (*held).clone(),
                assessment,
            });
        }

        claims.retain(|held| !done.contains(&held.key()));
        problems.extend(change.problems(&claims, base));
        let others: Vec<&Held> = ledger.all_active().filter(holding).collect();
        for file in &change.files {
            if claims.iter().any(|held| allows(held, file, base)) {
                continue;
            }
            let mut others = others.iter();
            let other = others.find(|held| held.claim.paths.iter().any(|path| covers(path, file)));
            problems.push(Problem::OutOfScope {
                file: file.clone(),
                held_by: other.map(|held| [held.key(), held.owner.name.clone()]),
            });
        }
        Ok(CheckReport {
            ok: problems.is_empty(),
            remote: remote.name.clone(),
            branch: tips.branch.clone(),
            base: base.commit.clone(),
            merge_base: comparison.merge_base,
            ledger: tips.ledger.clone(),
            owners,
            claims: checked,
            changed_files: comparison.changed_files.into_keys().collect(),
            problems,
        })
    }

    /// Everybody can push to the branch with submitted work. So what is on top of the
    /// commit that its owner named needs the signature of who finishes it.
    fn check_added(
        &self,
        ids: &[String],
        caller: &Owner,
        problems: &mut Vec<Problem>,
    ) -> Result<()> {
        let held = ids.iter().filter_map(|id| self.ledger.find(id));
        let held: Vec<&Held> = held.collect();
        if !caller.confirmed || held.iter().all(|held| held.is_of(caller)) {
            return Ok(());
        }
        let submitted = held.iter().filter_map(|held| held.candidate.as_deref());
        let submitted: Vec<&str> = submitted.collect();
        if !submitted.iter().all(|commit| self.remote.has(commit)) {
            // Then the work does not contain it either, which gets an answer of its own.
            return Ok(());
        }
        let keys = keys(&self.base.settings);
        for commit in self.remote.added(self.tips, &submitted, &keys)? {
            let is_own = commit.signer == Signer::Member(caller.name.clone());
            // Reviews come after the work, and each has a signature that the gate checks.
            let is_review = || -> Result<bool> {
                let files = self.remote.changed_by(&commit)?;
                Ok(!files.is_empty() && files.iter().all(|file| is_record(file, self.base)))
            };
            if !is_own && !is_review()? {
                let name = &caller.name;
                problems.push(Problem::Commit {
                    commit: commit.id,
                    reason: format!(
                        "it is on top of what was submitted, and not signed by {name}; if you made it, \
                         sign it, for example with `git merge -S`"
                    ),
                });
            }
        }
        Ok(())
    }

    /// The files of `HEAD` that somebody has a claim for, although the change has none.
    pub fn taken(&self, files: &[String]) -> Option<Refusal> {
        let done = self.base.done();
        let open = self.ledger.all_active();
        let open: Vec<&Held> = open.filter(|held| !done.contains(&held.key())).collect();
        files.iter().find_map(|file| {
            let mut open = open.iter();
            let held = open.find(|held| allows(held, file, self.base))?;
            Some(Refusal::Overlap {
                path: file.clone(),
                with: Holder {
                    task: held.key(),
                    owner: Some(held.owner.clone()),
                },
            })
        })
    }
}

/// Whether a file, from the root of the repository, is the verdict of a reviewer.
pub(super) fn is_record(file: &str, base: &Base) -> bool {
    base.in_project(file).is_some_and(change_review::is_record)
}

fn holders(ledger: &Ledger, ids: &[String]) -> Vec<Owner> {
    let mut owners = Vec::new();
    for held in ids.iter().filter_map(|id| ledger.find(id)) {
        if !owners.contains(&held.owner) {
            owners.push(held.owner.clone());
        }
    }
    owners
}

// [impl:stale-claims/fr-007#1]
/// Who made the commits that the main branch does not have.
fn makers(
    remote: &Remote,
    tips: &Tips,
    base: &Base,
    problems: &mut Vec<Problem>,
) -> Result<Vec<Owner>> {
    let settings = &base.settings;
    let mut owners: Vec<Owner> = Vec::new();
    for commit in remote.own_commits(tips, &settings.members)? {
        let author = commit.author;
        let unconfirmed = |why: &str| match settings.require_signatures {
            true => Err(why.to_string()),
            false => Ok(Owner::unconfirmed(&author)),
        };
        let owner = match &commit.signer {
            Signer::Member(name) => Ok(Owner::member(name)),
            Signer::Bad => Err("its signature is wrong".to_string()),
            Signer::Unknown(_) => unconfirmed("no member has the key that signed it"),
            Signer::None => unconfirmed("it is not signed"),
        };
        match owner {
            Ok(owner) if owners.contains(&owner) => {}
            Ok(owner) => owners.push(owner),
            Err(reason) => problems.push(Problem::Commit {
                commit: commit.id,
                reason,
            }),
        }
    }
    Ok(owners)
}

/// Whether a claim lets its owner change a file.
fn allows(held: &Held, file: &str, base: &Base) -> bool {
    match held.claim.paths.as_slice() {
        // Its task runs alone, so it is in nobody's way.
        [] => !is_rule(file, base),
        paths => paths.iter().any(|path| covers(path, file)),
    }
}

/// The change, with the lists of tasks apart from the other files.
struct Changes {
    files: Vec<String>,
    lists: BTreeMap<String, List>,
}

/// What became of a `tasks.md`.
struct List {
    /// The tasks whose box is different, as `login/T001`, by line.
    boxes: BTreeMap<usize, String>,
    /// The first thing that is no box.
    other: Option<(Option<usize>, String)>,
}

impl Changes {
    fn read(
        repository: &Project,
        base: &Base,
        comparison: &Comparison,
        commits: bool,
    ) -> Result<Self> {
        let mut changes = Self {
            files: Vec::new(),
            lists: BTreeMap::new(),
        };
        for file in comparison.changed_files.keys() {
            let in_project = base.in_project(file).filter(|file| is_list(file));
            let Some(in_project) = in_project else {
                changes.files.push(file.clone());
                continue;
            };
            let text = |commit| {
                let text = git::content_in(repository, commit, file)?;
                let text = text.map(String::from_utf8).transpose();
                text.map_err(|_| Error::usage(format!("{commit}:{file} is not UTF-8")))
            };
            let before = text(&comparison.merge_base)?;
            let after = match commits {
                true => text("HEAD")?,
                false => files::read_text_optional(&repository.root().join(file))?,
            };
            let group = base.groups.get(in_project).map(String::as_str);
            let list = List::of(before.as_deref(), after.as_deref(), group);
            changes.lists.insert(file.clone(), list);
        }
        Ok(changes)
    }

    fn touches(&self, held: &Held, base: &Base) -> bool {
        let mut boxes = self.lists.values().flat_map(|list| list.boxes.values());
        boxes.any(|task| *task == held.claim.task)
            || self.files.iter().any(|file| allows(held, file, base))
    }

    // [impl:stale-claims/fr-006-tasks#1]
    /// What changed in the lists of tasks and is not the box of a claimed task.
    fn problems(&self, claims: &[&Held], base: &Base) -> Vec<Problem> {
        let own = claims.iter().filter(|held| held.project == base.project);
        let own: BTreeSet<&str> = own.map(|held| held.claim.task.as_str()).collect();
        let mut problems = Vec::new();
        for (file, list) in &self.lists {
            let boxes = list
                .boxes
                .iter()
                .filter(|(_, task)| !own.contains(task.as_str()));
            let boxes = boxes.map(|(line, task)| {
                (
                    Some(*line),
                    format!(
                        "the box of {task} changed, and its task is not in a claim that is checked"
                    ),
                )
            });
            let other = list.other.iter().cloned();
            problems.extend(boxes.chain(other).map(|(line, reason)| Problem::Tasks {
                file: file.clone(),
                line,
                reason,
            }));
        }
        problems
    }
}

fn is_list(file: &str) -> bool {
    let parts: Vec<&str> = file.split('/').collect();
    matches!(parts[..], ["specs", _, "tasks.md"])
}

impl List {
    fn of(before: Option<&str>, after: Option<&str>, group: Option<&str>) -> Self {
        let mut list = Self {
            boxes: BTreeMap::new(),
            other: None,
        };
        let (Some(before), Some(after), Some(group)) = (before, after, group) else {
            let what = match (before, after) {
                (None, _) => "it is new",
                (_, None) => "it was removed",
                _ => "the main branch has no such list, or its feature has no ID group",
            };
            list.other = Some((None, what.to_string()));
            return list;
        };
        let (before, after): (Vec<_>, Vec<_>) =
            (before.split('\n').collect(), after.split('\n').collect());
        for (number, (old, new)) in (1..).zip(before.iter().zip(&after)) {
            if old == new {
                continue;
            }
            match (without_box(old), without_box(new)) {
                (Some(old), Some(new)) if old == new => {
                    list.boxes.insert(number, format!("{group}/{}", new.0));
                }
                _ => {
                    let what =
                        "only the boxes of claimed tasks may change, and this is another change";
                    list.other = Some((Some(number), what.to_string()));
                    return list;
                }
            }
        }
        if before.len() != after.len() {
            let line = before.len().min(after.len()) + 1;
            list.other = Some((
                Some(line),
                "lines were added or removed at the end".to_string(),
            ));
        }
        list
    }
}

impl Problem {
    fn text(&self) -> String {
        match self {
            Self::Claim { claim, reason, .. } => format!("{claim}: {reason}"),
            Self::Stale { claim, task } => format!(
                "{claim}: {task} is stale. Read what changed, and then run `specknit claim renew {claim}`"
            ),
            Self::Unknown {
                claim,
                task,
                reason,
            } => format!("{claim}: {task} cannot be compared with the main branch: {reason}"),
            Self::Done { claim, task } => {
                format!("{claim}: {task} is done on the main branch, so the claim holds nothing")
            }
            Self::NoClaim { owners } if owners.is_empty() => {
                "the change has no commit that says who made it, so it has no claim".to_string()
            }
            Self::NoClaim { owners } => {
                format!(
                    "{} has no claim that is about this change",
                    owners.join(", ")
                )
            }
            Self::OutOfScope {
                file,
                held_by: Some([task, owner]),
            } => format!("{file} is out of scope, and {task} of {owner} has it"),
            Self::OutOfScope { file, .. } => format!(
                "{file} is out of scope. Undo the change, or add the file with `specknit claim widen`"
            ),
            Self::Tasks { file, line, reason } => {
                let line = line.map_or(String::new(), |line| format!(":{line}"));
                format!("{file}{line}  {reason}")
            }
            Self::Commit { commit, reason } => {
                let commit = commit.get(..12).unwrap_or(commit);
                format!("commit {commit}: {reason}")
            }
        }
    }
}

impl Report for CheckReport {
    fn text(&self) -> String {
        let short = |commit: &str| commit.get(..12).unwrap_or(commit).to_string();
        let (remote, branch) = (&self.remote, &self.branch);
        let mut lines = vec![format!(
            "{} changed files since {}, held against {branch} of {remote} at {}",
            self.changed_files.len(),
            short(&self.merge_base),
            short(&self.base)
        )];
        for Checked { held, assessment } in &self.claims {
            let state = match assessment.freshness {
                Freshness::Current => "current",
                Freshness::Stale => "stale",
                Freshness::Unknown => "unknown",
                Freshness::Done => "done",
            };
            let claim = &held.claim;
            lines.push(format!(
                "  {}  {state}, claim {}, generation {}, {}",
                held.key(),
                claim.id,
                claim.generation,
                held.owner.name
            ));
            let below = assessment.lines().into_iter();
            lines.extend(below.map(|line| format!("    {line}")));
        }
        lines.push(String::new());
        if self.ok {
            let nothing = self.claims.is_empty();
            lines.push(match nothing {
                true => "✔ nothing changed, and no claim was asked for".to_string(),
                false => "✔ the change fits the claims".to_string(),
            });
        }
        let problems = self.problems.iter();
        lines.extend(problems.map(|problem| format!("✘ {}", problem.text())));
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
