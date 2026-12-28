//! `specknit claim`: who works on which task, for several people and agents that
//! share nothing but a Git remote.
//!
//! The remote decides who was first. A command reads the main branch and the
//! ledger, asks the rules in [`crate::ledger`], and pushes one entry on top of
//! what it read. If somebody was faster, it begins again. This is the only
//! command that talks to another machine, see ADR-0014.

mod base;
mod check;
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
    self, Action, Claim, Entry, Held, Ledger, Owner, ParseError, Refusal, State, Terms, VERSION,
    Wanted, can_release, can_take_over, can_widen, own,
};
use crate::project::Project;
use crate::remote::{BRANCH, Pushed, Record, Remote, Signer, Tips};
use base::Base;

pub use check::{Subject, check};
pub use report::{Answer, ChangeReport, ListReport, ReadyReport, Verdict};

/// The pause after the first lost race. It doubles up to [`LONGEST_PAUSE`].
const FIRST_PAUSE: Duration = Duration::from_millis(100);
const LONGEST_PAUSE: Duration = Duration::from_secs(3);
/// How often a refusal that looks like a race is tried again although nobody
/// else changed the ledger.
const REFUSALS: usize = 5;

/// What the options of all commands say.
pub struct Options {
    pub remote: String,
    pub branch: Option<String>,
}

/// What the options of the commands that write say.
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
}

/// The ledger as far as it was read.
#[derive(Default)]
struct Reading {
    ledger: Ledger,
    /// The last commit in `ledger`.
    tip: Option<String>,
    settings: Coordination,
}

impl Reading {
    /// Read what is new. Other settings can change what counted before.
    fn update(&mut self, remote: &Remote, tips: &Tips, settings: &Coordination) -> Result<()> {
        if self.settings != *settings {
            *self = Self {
                settings: settings.clone(),
                ..Self::default()
            };
        }
        let Some(tip) = &tips.ledger else {
            return Ok(());
        };
        if self.tip.as_ref() == Some(tip) {
            return Ok(());
        }
        for record in remote.records(self.tip.as_deref(), tip, &settings.members)? {
            self.apply(&record)?;
        }
        self.tip = Some(tip.clone());
        Ok(())
    }

    fn apply(&mut self, record: &Record) -> Result<()> {
        let place = &record.commit;
        let Some(text) = &record.text else {
            let reason = "it is not a commit of `specknit claim`".to_string();
            self.ledger.skip(place, reason);
            return Ok(());
        };
        match Entry::parse(&String::from_utf8_lossy(text)) {
            Ok(entry) => {
                let writer = writer(&record.signer, &entry.owner, &self.settings);
                self.ledger.apply(place, &entry, writer);
                Ok(())
            }
            // [impl:claims/fr-001#1]
            Err(ParseError::Newer(what)) => Err(Error::usage(format!(
                "the ledger has an entry that this version of specknit does not know ({what}, in {place}); \
                 install a newer one"
            ))),
            Err(ParseError::Broken(error)) => {
                let reason = format!("it cannot be read: {error}");
                self.ledger.skip(place, reason);
                Ok(())
            }
        }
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
        false => Ok(Owner {
            name: claimed.to_string(),
            confirmed: false,
        }),
    };
    match signer {
        Signer::Member(name) if name == claimed => Ok(Owner {
            name: name.clone(),
            confirmed: true,
        }),
        Signer::Member(name) => Err(format!("{name} signed it in the name of {claimed}")),
        Signer::Bad => Err("its signature is wrong".to_string()),
        Signer::Unknown(key) => unconfirmed(format!("no member has the key {key}")),
        Signer::None => unconfirmed("it is not signed".to_string()),
    }
}

/// Who asks, and whether the entry has to be signed.
fn own_name(remote: &Remote, tips: &Tips, settings: &Coordination) -> Result<(Owner, bool)> {
    let has_key = remote.setting("gpg.format").as_deref() == Some("ssh")
        && remote.setting("user.signingkey").is_some();
    let is_signed = settings.require_signatures || has_key;
    if is_signed {
        let signer = remote.signer(&settings.members)?;
        match (signer, settings.require_signatures) {
            (Signer::Member(name), _) => {
                let confirmed = true;
                return Ok((Owner { name, confirmed }, true));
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
    let confirmed = false;
    Ok((Owner { name, confirmed }, is_signed))
}

/// What `specknit claim list` shows.
pub fn list(project: &Project, options: &Options, all: bool) -> Result<ListReport> {
    let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
    let tips = remote.ask()?;
    let base = Base::load(project, &tips.main, &tips.branch)?;
    let mut reading = Reading::default();
    reading.update(&remote, &tips, &base.settings)?;
    ListReport::new(&remote.name, &tips, &base, &reading.ledger, all)
}

// [impl:stale-claims/fr-003#1]
/// The claims in this project as the last command in this clone has seen them. This
/// asks nobody. `None` if there are none, so that nothing changes for people who
/// work without claims.
pub fn last_seen(project: &Project, remote: &str) -> Result<Option<ListReport>> {
    // Without a repository, nobody claimed anything.
    let Ok(remote) = Remote::new(project, remote, None) else {
        return Ok(None);
    };
    let Some(tips) = remote.last_seen() else {
        return Ok(None);
    };
    let base = Base::load(project, &tips.main, &tips.branch)?;
    let mut reading = Reading::default();
    reading.update(&remote, &tips, &base.settings)?;
    let mut list = ListReport::new(&remote.name, &tips, &base, &reading.ledger, false)?;
    list.claims
        .retain(|claim| !claim.done && claim.held.project == base.project);
    Ok((!list.claims.is_empty()).then_some(list))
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
        let base = base.as_ref().expect("it was loaded");
        // Settings that changed can also change who asks.
        let is_known = reading.settings == base.settings;
        reading.update(&remote, &tips, &base.settings)?;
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
        let (answers, entry) = attempt.decide(base, &reading.ledger)?;
        let Some(entry) = entry else {
            return Ok(match unanswered {
                Some(reason) => unknown(attempts, reason),
                None => ChangeReport::decided(&id, &attempt.owner, attempts, answers),
            });
        };
        let parent = reading.tip.as_deref();
        let commit = remote.commit(parent, &entry.to_json(), &entry.title(), attempt.is_signed)?;
        attempts += 1;
        let reason = match remote.push(&commit)? {
            Pushed::Accepted => {
                let owner = &attempt.owner;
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
                if now.ledger == tips.ledger {
                    refusals += 1;
                    if !is_race(&reason) || refusals > REFUSALS {
                        let name = &remote.name;
                        return Err(Error::usage(format!(
                            "{name} refuses the push to {BRANCH}, so nothing was changed: {reason}"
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
    fn decide(&mut self, base: &Base, ledger: &Ledger) -> Result<(Vec<Answer>, Option<Entry>)> {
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
                let new = own(ledger, claim, std::slice::from_ref(&self.owner)).and_then(|held| {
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

    // [impl:stale-claims/fr-004-command#1]
    fn renew(
        &self,
        ids: &[String],
        base: &Base,
        ledger: &Ledger,
        terms: &Terms,
    ) -> Result<(Vec<Answer>, Option<Entry>)> {
        let wanted = ids.iter().map(|id| {
            let held = own(ledger, id, std::slice::from_ref(&self.owner))?;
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
            _ => other("for something else"),
        }
    }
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
