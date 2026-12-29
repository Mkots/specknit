//! `specknit claim`: who works on which task, for several people and agents that
//! share nothing but a Git remote.
//!
//! The remote decides who was first. A command reads the main branch and the
//! ledger, asks the rules in [`crate::ledger`], and pushes one entry on top of
//! what it read. If somebody was faster, it begins again. This is the only
//! command that talks to another machine, see ADR-0014.

mod audit;
mod base;
mod check;
mod doctor;
mod finish;
mod hook;
mod reading;
mod report;
mod stale;

use std::collections::BTreeSet;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::{Duration, Instant};

use crate::auto;
use crate::config::Coordination;
use crate::error::{Error, Result};
use crate::files::parts;
use crate::ledger::{
    self, Action, Claim, Entry, Held, Ledger, Owner, Refusal, State, Terms, VERSION, Wanted,
    can_release, can_submit, can_take_over, can_widen, can_withdraw, own_active,
};
use crate::project::Project;
use crate::remote::{BRANCH, Pushed, Remote, Signer, Tips};
use crate::task_graph::{self, Plan, ProjectPlan};
use base::Base;
use check::Ground;
use reading::Reading;

pub use audit::audit;
pub use check::{Subject, check};
pub use doctor::doctor;
pub use finish::{Wish, finish, submit};
pub use hook::{Hook, hook};
pub use report::{Answer, ChangeReport, ListReport, ReadyReport, Verdict};

/// The pause after the first lost race. It doubles up to [`LONGEST_PAUSE`].
const FIRST_PAUSE: Duration = Duration::from_millis(100);
const LONGEST_PAUSE: Duration = Duration::from_secs(3);
/// How often a refusal that looks like a race is tried again although nobody
/// else changed the ledger.
const REFUSALS: usize = 5;

/// What the options of all commands say.
#[derive(Clone)]
pub struct Options {
    pub remote: String,
    pub branch: Option<String>,
}

/// What the options of the commands that write say.
#[derive(Clone)]
pub struct Request {
    pub options: Options,
    /// Chosen here if the user does not name one.
    pub request: Option<String>,
    pub worker: Option<String>,
    pub session: Option<String>,
    /// How long to go on after lost races.
    pub wait: Duration,
}

/// What somebody wants.
pub enum Change {
    Take {
        tasks: Vec<String>,
        all_or_nothing: bool,
    },
    TakeOver {
        task: String,
        reason: String,
    },
    Release {
        claims: Vec<String>,
    },
    /// Accept what changed on the main branch since.
    Renew {
        claims: Vec<String>,
    },
    /// Add files that the task does not name, from the root of the repository.
    Widen {
        claim: String,
        paths: Vec<String>,
        reason: String,
    },
    /// Hand the work of `HEAD` over, which was compared with the claims.
    Submit {
        claims: Vec<String>,
        candidate: String,
    },
    Withdraw {
        claims: Vec<String>,
        reason: Option<String>,
    },
    /// Move the main branch to work that was checked, and end its claims.
    Finish {
        claims: Vec<String>,
        /// `None` if the request was carried out before.
        work: Option<Box<finish::Work>>,
    },
}

/// Who asks, and whether the entry has to be signed.
fn own_name(remote: &Remote, tips: &Tips, settings: &Coordination) -> Result<(Owner, bool)> {
    let has_key = remote.setting("gpg.format").as_deref() == Some("ssh")
        && remote.setting("user.signingkey").is_some();
    let is_signed = settings.require_signatures || has_key;
    if is_signed {
        let signer = remote.signer(&reading::keys(settings))?;
        match (signer, settings.require_signatures) {
            (Signer::Member(name), _) => {
                return Ok((reading::known(&name, settings), true));
            }
            (Signer::Unknown(key), true) => {
                let branch = &tips.branch;
                return Err(Error::usage(format!(
                    "your key {key} belongs to nobody in [coordination.members] on {branch}, and claims have to be signed"
                )));
            }
            (_, true) => return Err(Error::usage("your signature cannot be checked")),
            (_, false) => {}
        }
    }
    let name = remote
        .setting("user.name")
        .ok_or_else(|| Error::usage("nobody can tell who you are; set `git config user.name`"))?;
    Ok((Owner::unconfirmed(&name), is_signed))
}

/// What `specknit claim list` shows.
pub fn list(project: &Project, options: &Options, all: bool) -> Result<ListReport> {
    let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
    let tips = remote.ask()?;
    let mut base = Base::load(project, &tips.main, &tips.branch)?;
    let mut reading = Reading::default();
    reading.update(&remote, &tips, &base.settings, &base.project)?;
    base.settle(&reading.ledger.finished());
    ListReport::new(&remote.name, &tips, &base, &reading.ledger, all)
}

// [impl:integration/fr-009-feature#2]
/// The plan of a feature, by default the active one. The boxes in this clone can be
/// older than the ledger, so what the last command has seen there counts, too.
pub fn plan(project: &Project, feature: Option<&str>, remote: &str) -> Result<Plan> {
    let mut plan = task_graph::load(project, feature)?;
    let seen = last_seen(project, remote)?;
    plan.finish(&seen.finished());
    Ok(plan)
}

/// The same for all features, with the claims.
pub fn plan_all(project: &Project, remote: &str) -> Result<(ProjectPlan, Option<ListReport>)> {
    let mut plan = task_graph::load_all(project)?;
    let seen = last_seen(project, remote)?;
    plan.finish(&seen.finished());
    Ok((plan, seen.claims))
}

// [impl:stale-claims/fr-003#1]
/// The ledger as the last command in this clone has seen it. This asks nobody.
#[derive(Default)]
pub struct LastSeen {
    /// The tasks of this project whose work was integrated.
    pub finished: Vec<String>,
    /// The claims in this project. `None` if there are none, so that nothing changes
    /// for people who work without claims.
    pub claims: Option<ListReport>,
}

impl LastSeen {
    fn finished(&self) -> Vec<&str> {
        self.finished.iter().map(String::as_str).collect()
    }
}

fn last_seen(project: &Project, remote: &str) -> Result<LastSeen> {
    // Without a repository, nobody claimed anything.
    let Ok(remote) = Remote::new(project, remote, None) else {
        return Ok(LastSeen::default());
    };
    let Some(tips) = remote.last_seen() else {
        return Ok(LastSeen::default());
    };
    let mut base = Base::load(project, &tips.main, &tips.branch)?;
    let mut reading = Reading::default();
    reading.update(&remote, &tips, &base.settings, &base.project)?;
    let finished = reading.ledger.finished();
    base.settle(&finished);
    let finished = finished.iter().filter_map(|key| base.own_task(key));
    let finished = finished.map(str::to_string).collect();
    let mut list = ListReport::new(&remote.name, &tips, &base, &reading.ledger, false)?;
    list.claims
        .retain(|claim| !claim.done && claim.held.project == base.project);
    Ok(LastSeen {
        finished,
        claims: (!list.claims.is_empty()).then_some(list),
    })
}

/// Everything that stays the same while a command tries again.
struct Attempt<'a> {
    change: &'a Change,
    request: &'a Request,
    id: String,
    owner: Owner,
    is_signed: bool,
    /// The claim that a takeover is about, once it was seen.
    replaces: Option<String>,
}

// [impl:claims/fr-002#1]
// [impl:claims/fr-006#1]
/// Carry out a change, or say who is in the way. After a lost race, everything is
/// decided again with the new state.
pub fn change(project: &Project, request: &Request, change: &Change) -> Result<ChangeReport> {
    check_request(request, change)?;
    let options = &request.options;
    let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
    let started = Instant::now();
    let id = request.request.clone().unwrap_or_else(random_id);
    let mut reading = Reading::default();
    let mut base: Option<Base> = None;
    let mut attempt: Option<Attempt> = None;
    // What was sent and never answered.
    let mut unanswered: Option<String> = None;
    let (mut attempts, mut refusals) = (0_u32, 0);
    let unknown = |attempts, reason| ChangeReport::unknown(&id, attempts, reason);
    loop {
        let tips = match (remote.ask(), &unanswered) {
            (Ok(tips), _) => tips,
            (Err(error), None) => return Err(error),
            (Err(error), Some(_)) => {
                if started.elapsed() >= request.wait {
                    return Ok(unknown(attempts, error.to_string()));
                }
                pause(attempts);
                attempts += 1;
                continue;
            }
        };
        if base.as_ref().is_none_or(|base| base.commit != tips.main) {
            base = Some(Base::load(project, &tips.main, &tips.branch)?);
        }
        let base = base.as_mut().expect("it was loaded");
        // Settings that changed can also change who asks.
        let is_known = reading.is_of(&base.settings);
        reading.update(&remote, &tips, &base.settings, &base.project)?;
        base.settle(&reading.ledger.finished());
        if attempt.is_none() || !is_known {
            let replaces = attempt.and_then(|attempt| attempt.replaces);
            let (owner, is_signed) = own_name(&remote, &tips, &base.settings)?;
            attempt = Some(Attempt {
                change,
                request,
                id: id.clone(),
                owner,
                is_signed,
                replaces,
            });
        }
        let attempt = attempt.as_mut().expect("it was made");
        if let Some(entry) = reading.ledger.answered(&id) {
            let answers = attempt.repeated(entry, base, &reading.ledger)?;
            return Ok(ChangeReport::decided(
                &id,
                &attempt.owner,
                attempts,
                answers,
            ));
        }
        let ground = Ground {
            project,
            remote: &remote,
            tips: &tips,
            base,
            ledger: &reading.ledger,
        };
        let (answers, entry) = attempt.decide(&ground)?;
        let Some(entry) = entry else {
            return Ok(match unanswered {
                Some(reason) => unknown(attempts, reason),
                None => ChangeReport::decided(&id, &attempt.owner, attempts, answers),
            });
        };
        let parent = reading.tip.as_deref();
        let commit = remote.commit(parent, &entry.to_json(), &entry.title(), attempt.is_signed)?;
        attempts += 1;
        let moves = attempt.moves(&remote, &tips)?;
        if let Change::Finish { work, .. } = change {
            let moved = work.as_ref().and_then(|_| moves.first());
            let after = Tips {
                branch: tips.branch.clone(),
                main: moved.map_or(&tips.main, |one| &one.to).clone(),
                ledger: Some(commit.clone()),
            };
            finish::rehearse(&remote, reading.clone(), &after, base)?;
        }
        let reason = match remote.push_with(&tips, &commit, &moves)? {
            Pushed::Accepted => {
                let owner = &attempt.owner;
                attempt.clean_up(&remote, &reading.ledger);
                return Ok(ChangeReport::decided(&id, owner, attempts, answers));
            }
            Pushed::NoAnswer(reason) => {
                unanswered = Some(reason.clone());
                reason
            }
            Pushed::Rejected(reason) => {
                // Several servers say the same about a race and about missing rights.
                let now = match remote.ask() {
                    Ok(now) => now,
                    Err(_) if unanswered.is_some() => continue,
                    Err(error) => return Err(error),
                };
                if now.ledger == tips.ledger && now.main == tips.main {
                    refusals += 1;
                    if !is_race(&reason) || refusals > REFUSALS {
                        let name = &remote.name;
                        let branches = moves.iter().map(|one| one.branch.as_str());
                        let branches: Vec<_> = branches.chain([BRANCH]).collect();
                        let what = branches.join(" and ");
                        return Err(Error::usage(format!(
                            "{name} refuses the push to {what}, so nothing was changed: {reason}"
                        )));
                    }
                }
                reason
            }
        };
        if started.elapsed() >= request.wait {
            return match unanswered {
                Some(_) => Ok(unknown(attempts, reason)),
                None => Err(Error::usage(format!(
                    "others were faster {attempts} times in {} seconds, so nothing was changed; try again, \
                     or claim several tasks at once",
                    request.wait.as_secs()
                ))),
            };
        }
        pause(attempts);
    }
}

/// Whether a refusal can come from two pushes at the same moment, in the words of
/// Git and of GitLab.
fn is_race(reason: &str) -> bool {
    let words = [
        "[rejected]",
        "cannot lock ref",
        "failed to update ref",
        "incorrect old value",
        "reference already exists",
        "failed to lock",
        // Several branches in one push. GitLab does not say which one was in the way.
        "atomic transaction failed",
    ];
    words.iter().any(|words| reason.contains(words))
}

fn check_request(request: &Request, change: &Change) -> Result<()> {
    if let Some(id) = &request.request {
        let allowed = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        if id.is_empty() || id.len() > 100 || !id.chars().all(allowed) {
            return Err(Error::usage(format!(
                "invalid request `{id}`, expected up to 100 letters, digits, `.`, `_` and `-`"
            )));
        }
    }
    let (names, what) = match change {
        Change::Take { tasks, .. } => (tasks.as_slice(), "task"),
        Change::Release { claims } => (claims.as_slice(), "claim"),
        Change::Renew { claims } => (claims.as_slice(), "claim"),
        Change::Submit { claims, .. } | Change::Finish { claims, .. } => {
            (claims.as_slice(), "claim")
        }
        Change::Withdraw { claims, reason } => {
            if reason
                .as_deref()
                .is_some_and(|reason| reason.trim().is_empty())
            {
                return Err(Error::usage("the reason is empty"));
            }
            (claims.as_slice(), "claim")
        }
        Change::TakeOver { reason, .. } => {
            if reason.trim().is_empty() {
                return Err(Error::usage("a takeover needs a reason"));
            }
            (&[][..], "task")
        }
        Change::Widen { paths, reason, .. } => {
            if reason.trim().is_empty() {
                return Err(Error::usage(
                    "a file that the task does not name needs a reason",
                ));
            }
            for path in paths {
                check_path(path)?;
            }
            (paths.as_slice(), "path")
        }
    };
    let mut seen = BTreeSet::new();
    match names.iter().find(|name| !seen.insert(*name)) {
        Some(name) => Err(Error::usage(format!("the {what} {name} is named twice"))),
        None => Ok(()),
    }
}

/// A path that is added to a claim keeps others away, so it has to mean one place.
fn check_path(path: &str) -> Result<()> {
    let mut parts = path.trim_end_matches('/').split('/');
    let is_plain = |part: &str| !matches!(part, "" | "." | "..");
    if !parts.all(is_plain) || path.contains(['*', '?', '{', '\\', '\n']) {
        return Err(Error::usage(format!(
            "`{path}` is no path from the root of the repository, such as src/login.rs"
        )));
    }
    Ok(())
}

impl Attempt<'_> {
    /// What the rules say, and the entry to write, if there is one.
    fn decide(&mut self, ground: &Ground) -> Result<(Vec<Answer>, Option<Entry>)> {
        let (base, ledger) = (ground.base, ground.ledger);
        let is_judge = matches!(self.change, Change::Withdraw { .. } | Change::Finish { .. });
        if self.owner.verifier && !is_judge {
            return Err(Error::usage(format!(
                "{} is a verifier, who attests the work of others and has no claims",
                self.owner.name
            )));
        }
        let done = base.done();
        let terms = Terms {
            owner: &self.owner,
            max_active: base.settings.max_active,
            done: &done,
        };
        match self.change {
            Change::Take {
                tasks,
                all_or_nothing,
            } => {
                let wanted: Vec<_> = tasks.iter().map(|task| base.wanted(task)).collect();
                let verdicts = ledger::take(ledger, &wanted, &terms, *all_or_nothing);
                let mut claims = Vec::new();
                let mut answers = Vec::new();
                for ((task, wanted), verdict) in tasks.iter().zip(wanted).zip(verdicts) {
                    let verdict = match (verdict, wanted) {
                        (Ok(()), Ok(wanted)) => {
                            let claim = self.claim(claims.len(), task, wanted, base, ledger)?;
                            claims.push(claim.clone());
                            Verdict::Claimed { claim }
                        }
                        (Err(refusal), _) | (_, Err(refusal)) => Verdict::refused(refusal),
                    };
                    answers.push(Answer::new(task, verdict));
                }
                let action = Action::Take {
                    base: base.commit.clone(),
                    claims,
                };
                let has_claims = answers.iter().any(Answer::is_ok);
                let entry = has_claims.then(|| self.entry(base, action));
                Ok((answers, entry))
            }
            Change::TakeOver { task, reason } => {
                let verdict = base.wanted_again(task).and_then(|wanted| {
                    let expected = self.replaces.as_deref();
                    let old = can_take_over(ledger, &wanted, expected, &terms)?;
                    Ok((old.claim.id.clone(), wanted))
                });
                let (replaces, wanted) = match verdict {
                    Ok(found) => found,
                    Err(refusal) => {
                        return Ok((vec![Answer::new(task, Verdict::refused(refusal))], None));
                    }
                };
                self.replaces = Some(replaces.clone());
                let claim = self.claim(0, task, wanted, base, ledger)?;
                let action = Action::Takeover {
                    base: base.commit.clone(),
                    reason: reason.clone(),
                    replaces,
                    claim: claim.clone(),
                };
                let answer = Answer::new(task, Verdict::Claimed { claim });
                Ok((vec![answer], Some(self.entry(base, action))))
            }
            Change::Release { claims } => {
                let mut released = Vec::new();
                let answers = claims.iter().map(|id| {
                    let verdict = match can_release(ledger, id, &self.owner) {
                        Ok(held) => {
                            released.push(id.clone());
                            let task = held.key();
                            Verdict::Released { task }
                        }
                        Err(refusal) => Verdict::refused(refusal),
                    };
                    Answer::new(id, verdict)
                });
                let answers = answers.collect();
                let action = Action::Release {
                    claims: released.clone(),
                };
                let entry = (!released.is_empty()).then(|| self.entry(base, action));
                Ok((answers, entry))
            }
            Change::Renew { claims } => self.renew(claims, base, ledger, &terms),
            Change::Submit { claims, candidate } => {
                let owner = &self.owner;
                let answers = all(
                    claims,
                    |id| can_submit(ledger, id, owner),
                    |task| {
                        let candidate = candidate.clone();
                        Verdict::Submitted { task, candidate }
                    },
                );
                let (claims, candidate) = (claims.clone(), candidate.clone());
                let action = Action::Submit { claims, candidate };
                Ok(self.whole(base, answers, action))
            }
            Change::Withdraw { claims, reason } => {
                let can = |id: &str| can_withdraw(ledger, id, &self.owner, reason.is_some());
                let answers = all(claims, can, |task| Verdict::Withdrawn { task });
                let (claims, reason) = (claims.clone(), reason.clone());
                let action = Action::Withdraw { claims, reason };
                Ok(self.whole(base, answers, action))
            }
            Change::Finish { claims, work } => {
                let Some(work) = work else {
                    return Err(Error::usage(format!(
                        "the request {} is not in the ledger any more",
                        self.id
                    )));
                };
                Ok(self.finish(ground, claims, work))
            }
            Change::Widen {
                claim,
                paths,
                reason,
            } => {
                if let Some(path) = paths.iter().find(|path| has_rules(path, base)) {
                    return Err(Error::usage(format!(
                        "{path} says what has to be done or who may do it, so it is added to no claim; \
                         name it in the task if the task is about it"
                    )));
                }
                let new = own_active(ledger, claim, &self.owner).and_then(|held| {
                    let new = can_widen(ledger, held, paths, terms.done)?;
                    Ok((held.key(), new))
                });
                let (verdict, entry) = match new {
                    Ok((task, added)) => {
                        let action = Action::Widen {
                            claim: claim.clone(),
                            paths: added.clone(),
                            reason: reason.clone(),
                        };
                        let entry = (!added.is_empty()).then(|| self.entry(base, action));
                        (Verdict::Widened { task, added }, entry)
                    }
                    Err(refusal) => (Verdict::refused(refusal), None),
                };
                Ok((vec![Answer::new(claim, verdict)], entry))
            }
        }
    }

    /// The entry only if nothing was refused: one commit has the work for all claims.
    fn whole(
        &self,
        base: &Base,
        answers: Vec<Answer>,
        action: Action,
    ) -> (Vec<Answer>, Option<Entry>) {
        let is_ok = answers.iter().all(Answer::is_ok);
        (answers, is_ok.then(|| self.entry(base, action)))
    }

    // [impl:stale-claims/fr-004-command#1]
    fn renew(
        &self,
        ids: &[String],
        base: &Base,
        ledger: &Ledger,
        terms: &Terms,
    ) -> Result<(Vec<Answer>, Option<Entry>)> {
        let wanted = ids.iter().map(|id| {
            let held = own_active(ledger, id, &self.owner)?;
            if held.project != base.project {
                let project = held.project.clone();
                return Err(Refusal::OtherProject { project });
            }
            let mut wanted = base.wanted_again(&held.claim.task)?;
            wanted.paths = held.with_added(&wanted.paths);
            Ok((held, wanted))
        });
        let wanted: Vec<std::result::Result<(&Held, Wanted), Refusal>> = wanted.collect();
        let verdicts = ledger::renew(ledger, &wanted, terms);
        let mut renewals = Vec::new();
        let mut answers = Vec::new();
        let mut is_stale = false;
        for ((id, wanted), verdict) in ids.iter().zip(wanted).zip(verdicts) {
            let verdict = match (verdict, wanted) {
                (Ok(()), Ok((held, _))) => {
                    let accepted = base.assess(held)?.changed_inputs;
                    is_stale |= !accepted.is_empty();
                    renewals.push(base.renewal(held)?);
                    let task = held.key();
                    let accepted = Some(accepted);
                    Verdict::Renewed { task, accepted }
                }
                (Err(refusal), _) | (_, Err(refusal)) => Verdict::refused(refusal),
            };
            answers.push(Answer::new(id, verdict));
        }
        let action = Action::Renew {
            base: base.commit.clone(),
            claims: renewals,
        };
        // Without a change there is nothing to write.
        Ok((answers, is_stale.then(|| self.entry(base, action))))
    }

    fn claim(
        &self,
        number: usize,
        task: &str,
        wanted: Wanted,
        base: &Base,
        ledger: &Ledger,
    ) -> Result<Claim> {
        Ok(Claim {
            id: format!("{}-{}", self.id, number + 1),
            task: task.to_string(),
            generation: ledger.next_generation(&wanted.key),
            paths: wanted.paths,
            inputs: base.inputs(task)?,
        })
    }

    fn entry(&self, base: &Base, action: Action) -> Entry {
        Entry {
            version: VERSION,
            request: self.id.clone(),
            owner: self.owner.name.clone(),
            at: jiff::Timestamp::now().strftime("%FT%TZ").to_string(),
            worker: self.request.worker.clone(),
            session: self.request.session.clone(),
            project: base.project.clone(),
            action,
        }
    }

    /// The answer to a request that is in the ledger already, as things are now. So
    /// an agent whose claim was taken over since does not hear that it has it.
    fn repeated(&self, entry: &Entry, base: &Base, ledger: &Ledger) -> Result<Vec<Answer>> {
        let other = |what: &str| {
            let id = &self.id;
            Err(Error::usage(format!(
                "the request {id} is in the ledger already, {what}; choose another one"
            )))
        };
        if entry.owner != self.owner.name {
            return other(&format!("from {}", entry.owner));
        }
        let claimed = |task: &String| {
            let claim = entry.claims().iter().find(|claim| claim.task == *task);
            let verdict = match claim.and_then(|claim| ledger.find(&claim.id)) {
                Some(held) if held.state == State::Active => Verdict::Claimed {
                    claim: held.claim.clone(),
                },
                Some(held) => Verdict::refused(Refusal::Ended {
                    claim: Box::new(held.clone()),
                }),
                None => Verdict::refused(Refusal::RefusedBefore),
            };
            Answer::new(task, verdict)
        };
        let ended = |claims: &[String], state: State, verdict: &dyn Fn(&Held) -> Verdict| {
            let answers = claims.iter().map(|id| {
                let held = ledger.find(id).filter(|held| held.state == state);
                let verdict = held.map_or_else(|| still(ledger, id, true, verdict), verdict);
                Answer::new(id, verdict)
            });
            Ok(answers.collect())
        };
        let is_about = |tasks: &[String]| {
            // Two projects of a repository can have a task with the same name.
            let mut claims = entry.claims().iter();
            entry.project == base.project && claims.all(|claim| tasks.contains(&claim.task))
        };
        match (self.change, &entry.action) {
            (Change::Take { tasks, .. }, Action::Take { .. }) if is_about(tasks) => {
                Ok(tasks.iter().map(claimed).collect())
            }
            (Change::TakeOver { task, .. }, Action::Takeover { .. })
                if is_about(std::slice::from_ref(task)) =>
            {
                Ok(vec![claimed(task)])
            }
            (Change::Release { claims }, Action::Release { claims: released })
                if released.iter().all(|id| claims.contains(id)) =>
            {
                let answers = claims.iter().map(|id| {
                    let held = ledger.find(id).filter(|_| released.contains(id));
                    let verdict = match held {
                        Some(held) => Verdict::Released { task: held.key() },
                        None => Verdict::refused(Refusal::RefusedBefore),
                    };
                    Answer::new(id, verdict)
                });
                Ok(answers.collect())
            }
            (
                Change::Renew { claims },
                Action::Renew {
                    claims: renewed, ..
                },
            ) if renewed.iter().all(|renewal| claims.contains(&renewal.id)) => {
                let answers = claims.iter().map(|id| {
                    let is_renewed = renewed.iter().any(|renewal| renewal.id == *id);
                    Answer::new(
                        id,
                        still(ledger, id, is_renewed, |held| Verdict::Renewed {
                            task: held.key(),
                            accepted: None,
                        }),
                    )
                });
                Ok(answers.collect())
            }
            (
                Change::Widen { claim, paths, .. },
                Action::Widen {
                    claim: widened,
                    paths: added,
                    ..
                },
            ) if claim == widened && added.iter().all(|path| paths.contains(path)) => {
                let verdict = still(ledger, claim, true, |held| Verdict::Widened {
                    task: held.key(),
                    added: added.clone(),
                });
                Ok(vec![Answer::new(claim, verdict)])
            }
            (
                Change::Submit { claims, .. },
                Action::Submit {
                    claims: sent,
                    candidate,
                },
            ) if claims == sent => ended(claims, State::Submitted, &|held| Verdict::Submitted {
                task: held.key(),
                candidate: candidate.clone(),
            }),
            (Change::Withdraw { claims, .. }, Action::Withdraw { claims: sent, .. })
                if claims == sent =>
            {
                ended(claims, State::Active, &|held| Verdict::Withdrawn {
                    task: held.key(),
                })
            }
            (Change::Finish { claims, .. }, Action::Finish(sent))
                if claims
                    .iter()
                    .eq(sent.claims.iter().map(|closed| &closed.id)) =>
            {
                Ok(finish::answers(claims, sent, ledger, &base.branch))
            }
            _ => other("for something else"),
        }
    }
}

/// One answer for each claim.
fn all<'a>(
    claims: &[String],
    can: impl Fn(&str) -> std::result::Result<&'a Held, Refusal>,
    verdict: impl Fn(String) -> Verdict,
) -> Vec<Answer> {
    let answers = claims.iter().map(|id| {
        let verdict = match can(id) {
            Ok(held) => verdict(held.key()),
            Err(refusal) => Verdict::refused(refusal),
        };
        Answer::new(id, verdict)
    });
    answers.collect()
}

/// What a request did to a claim, if the claim did not end since.
fn still(ledger: &Ledger, id: &str, was_done: bool, verdict: impl Fn(&Held) -> Verdict) -> Verdict {
    match ledger.find(id).filter(|_| was_done) {
        Some(held) if held.state == State::Active => verdict(held),
        Some(held) => Verdict::refused(Refusal::Ended {
            claim: Box::new(held.clone()),
        }),
        None => Verdict::refused(Refusal::RefusedBefore),
    }
}

/// Whether a file, from the root of the repository, decides what the work has to be.
fn is_rule(path: &str, base: &Base) -> bool {
    base.in_project(path)
        .is_some_and(|path| auto::is_rule(path) || auto::is_permission(path))
}

/// Whether a path without wildcards means such a file, or a directory with all of
/// them. Upper and lower case are the same, as in the paths of a claim.
fn has_rules(path: &str, base: &Base) -> bool {
    let (path, project) = (parts(path), parts(&base.project));
    match path.strip_prefix(project.as_slice()) {
        Some([]) => true,
        Some(inside) => {
            let inside = inside.join("/");
            auto::is_rule(&inside) || auto::is_permission(&inside)
        }
        None => project.starts_with(&path),
    }
}

/// A number that nobody else has.
fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

fn random_id() -> String {
    format!("{:016x}", random())
}

/// Longer after each attempt, and never the same for two commands, so that they do
/// not meet again.
fn pause(attempts: u32) {
    let longest = FIRST_PAUSE
        .saturating_mul(1 << attempts.min(10))
        .min(LONGEST_PAUSE);
    let millis = u64::try_from(longest.as_millis()).unwrap_or(u64::MAX);
    std::thread::sleep(Duration::from_millis(random() % millis.max(1)));
}
