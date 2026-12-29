//! `specknit claim submit` and `finish`: how claimed work gets to the main branch.
//!
//! The judgement comes first and takes long, and the push comes last and is one
//! step for the remote. So whatever happened in between, such as a takeover or
//! another commit on the main branch, ends with nothing changed.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::base::Base;
use super::check::{By, CheckReport, Ground, is_record};
use super::reading::{Reading, config_file, settings_of};
use super::report::{Answer, ChangeReport, Verdict, short};
use super::{Attempt, Change, Request, change, doctor, own_name, random_id};
use crate::config::{self, Config, Enforcement, Profile};
use crate::error::{Error, Outcome, Result};
use crate::gate::{self, GateReport};
use crate::git;
use crate::ledger::{
    self, Action, Closed, Entry, Finish, Held, Ledger, Owner, Passed, Refusal, State, can_finish,
};
use crate::output::Report;
use crate::project::Project;
use crate::remote::{Move, Remote, SUBMITTED, Tips};
use crate::runners::Registry;
use crate::snapshot::Snapshot;

/// What somebody wants to have on the main branch. The work is `HEAD`.
pub struct Wish {
    /// IDs.
    pub claims: Vec<String>,
    /// Why there is no claim.
    pub reason: Option<String>,
    /// The main branch has the work already, and only the entry is missing.
    pub merged: bool,
    /// With `merged`: where the work begins. By default the first parent of `HEAD`.
    pub from: Option<String>,
}

/// Work that was judged, and may go to the main branch.
#[derive(Clone)]
pub struct Work {
    finish: Finish,
    /// The commit that was submitted for each claim when the judgement began.
    submitted: BTreeMap<String, Option<String>>,
    changed_files: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct FinishReport {
    /// How sure it is that nothing else got to the main branch. `None` if nothing
    /// was integrated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Enforcement>,
    /// A verifier signed the verdict. Otherwise somebody only says so.
    pub attested: bool,
    /// What nobody could check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statement: Option<&'static str>,
    #[serde(flatten)]
    pub change: Option<ChangeReport>,
    /// If the change does not fit the claims.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<CheckReport>,
    /// If the gate does not pass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate: Option<GateReport>,
}

impl FinishReport {
    fn stopped() -> Self {
        Self {
            level: None,
            attested: false,
            statement: None,
            change: None,
            check: None,
            gate: None,
        }
    }
}

/// The remote as it is now.
struct Now {
    remote: Remote,
    tips: Tips,
    base: Base,
    reading: Reading,
}

impl Now {
    fn read(project: &Project, request: &Request) -> Result<Self> {
        let options = &request.options;
        let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
        let tips = remote.ask()?;
        if tips.branch == "HEAD" {
            let name = &remote.name;
            return Err(Error::usage(format!(
                "{name} does not say how its main branch is called; name it with --branch"
            )));
        }
        let mut base = Base::load(project, &tips.main, &tips.branch)?;
        let mut reading = Reading::default();
        reading.update(&remote, &tips, &base.settings, &base.project)?;
        base.settle(&reading.ledger.finished());
        Ok(Self {
            remote,
            tips,
            base,
            reading,
        })
    }

    fn ground<'a>(&'a self, project: &'a Project, base: &'a Base) -> Ground<'a> {
        Ground {
            project,
            remote: &self.remote,
            tips: &self.tips,
            base,
            ledger: &self.reading.ledger,
        }
    }

    fn is_answered(&self, request: &Request) -> bool {
        let id = request.request.as_ref();
        id.is_some_and(|id| self.reading.ledger.answered(id).is_some())
    }
}

// What was not committed was never compared or tested, and would stay behind.
fn refuse_changes(project: &Project) -> Result<()> {
    let repository = Project::at(project.repository_root().to_path_buf());
    match git::working_tree(&repository)?.is_clean {
        true => Ok(()),
        false => Err(Error::usage(
            "the working tree has changes that are in no commit, so nobody can tell what was tested; \
             commit or remove them",
        )),
    }
}

// [impl:integration/fr-004-command#1]
/// Hand the commit of `HEAD` over, if it fits the claims.
pub fn submit(project: &Project, request: &Request, claims: &[String]) -> Result<FinishReport> {
    let now = Now::read(project, request)?;
    let candidate = now.remote.head()?;
    if !now.is_answered(request) {
        refuse_changes(project)?;
        let check = now.ground(project, &now.base).check(claims, &By::Vouched)?;
        if !check.ok {
            return Ok(FinishReport {
                check: Some(check),
                ..FinishReport::stopped()
            });
        }
        if check.changed_files.is_empty() {
            return Err(Error::usage("HEAD changes nothing, so there is no work"));
        }
    }
    let wish = Change::Submit {
        claims: claims.to_vec(),
        candidate,
    };
    Ok(FinishReport {
        change: Some(change(project, request, &wish)?),
        ..FinishReport::stopped()
    })
}

// [impl:integration/fr-005#1]
/// Judge the commit of `HEAD`, and move the main branch to it together with the
/// entry that says so.
pub fn finish(
    project: &Project,
    cwd: &Path,
    runners: &Registry,
    request: &Request,
    wish: &Wish,
) -> Result<FinishReport> {
    let now = Now::read(project, request)?;
    let (owner, _) = own_name(&now.remote, &now.tips, &now.base.settings)?;
    let send = |work: Option<Box<Work>>, id: String| {
        let wish = Change::Finish {
            claims: wish.claims.clone(),
            work,
        };
        let request = Request {
            request: Some(id),
            ..request.clone()
        };
        change(project, &request, &wish)
    };
    if let Some(id) = request.request.clone().filter(|_| now.is_answered(request)) {
        return Ok(FinishReport {
            attested: owner.verifier,
            change: Some(send(None, id)?),
            ..FinishReport::stopped()
        });
    }
    let id = request.request.clone().unwrap_or_else(random_id);
    let stopped = |refusals: Vec<Answer>| {
        Ok(FinishReport {
            change: Some(ChangeReport::decided(&id, &owner, 0, refusals)),
            ..FinishReport::stopped()
        })
    };

    let candidate = now.remote.head()?;
    let is_there = now.remote.is_ancestor(&candidate, &now.tips.main);
    let older = match (wish.merged, is_there) {
        (true, true) => Some(first(project, &now, wish, &candidate)?),
        (true, false) => {
            return Err(Error::usage(format!(
                "HEAD is not on {} yet, so --merged does not fit",
                now.tips.branch
            )));
        }
        (false, true) => {
            return Err(Error::usage(format!(
                "HEAD is on {} already, so there is nothing to integrate; if somebody merged the work in \
                 another way, use --merged",
                now.tips.branch
            )));
        }
        (false, false) => None,
    };
    let base = older.as_ref().unwrap_or(&now.base);
    refuse_changes(project)?;
    check_settings(&now.remote, base, &candidate)?;
    if older.is_some() {
        // The rules that are there now, and not only those of an old commit.
        reach(&now, &now.base.settings, &owner, true)?;
    }
    let (level, statement) = reach(&now, &base.settings, &owner, wish.merged)?;
    if !wish.merged && !now.remote.is_ancestor(&now.tips.main, &candidate) {
        let now = now.tips.main.clone();
        return stopped(refused(
            wish,
            &now,
            &Refusal::MainMoved { now: now.clone() },
        ));
    }

    let ground = now.ground(project, base);
    let ledger = &now.reading.ledger;
    let changed_files = if wish.claims.is_empty() {
        let repository = Project::at(project.repository_root().to_path_buf());
        let change = git::Comparison::of_commits(&repository, &base.commit)?;
        let files = change.changed_files.into_keys();
        let files: Vec<String> = files.filter(|file| !is_record(file, base)).collect();
        if let Some(refusal) = ground.taken(&files) {
            return stopped(refused(wish, &now.tips.branch, &refusal));
        }
        files
    } else {
        let by = match wish.merged {
            true => By::Merged,
            false => By::Vouched,
        };
        let check = ground.check(&wish.claims, &by)?;
        if !check.ok {
            return Ok(FinishReport {
                check: Some(check),
                ..FinishReport::stopped()
            });
        }
        check.changed_files
    };
    let mut submitted = BTreeMap::new();
    let mut closed = Vec::new();
    let mut refusals = Vec::new();
    for id in &wish.claims {
        match can_finish(ledger, id, &owner) {
            Ok(held) => {
                if let Some(commit) = other_work(&now.remote, held, &candidate, wish.merged) {
                    let refusal = Refusal::OtherWork { submitted: commit };
                    refusals.push(Answer::new(id, Verdict::refused(refusal)));
                }
                submitted.insert(id.clone(), held.candidate.clone());
                closed.push(Closed {
                    id: id.clone(),
                    generation: held.claim.generation,
                });
            }
            Err(refusal) => refusals.push(Answer::new(id, Verdict::refused(refusal))),
        }
    }
    if !refusals.is_empty() {
        return stopped(refusals);
    }

    let (gate, requirements) = judge(project, cwd, runners, base)?;
    if gate.outcome() != Outcome::Clean {
        return Ok(FinishReport {
            gate: Some(gate),
            ..FinishReport::stopped()
        });
    }
    refuse_changes(project)?;
    if now.remote.head()? != candidate {
        return Err(Error::usage(
            "HEAD moved while the gate was running, so nothing was integrated",
        ));
    }
    let work = Work {
        finish: Finish {
            claims: closed,
            reason: wish.reason.clone(),
            base: base.commit.clone(),
            candidate,
            merged: wish.merged,
            policy: base.policy.clone(),
            requirements,
            gate: ledger::Verdict {
                result: Passed::Pass,
                specknit: env!("CARGO_PKG_VERSION").to_string(),
                profile: gate.profile.as_str().to_string(),
                requirements: gate.summary.evaluated,
                tests: gate.work.tests.passed + gate.work.tests.flaky,
                environment: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            },
        },
        submitted,
        changed_files,
    };
    let change = send(Some(Box::new(work)), id.clone())?;
    let is_done = change.outcome() == Outcome::Clean;
    Ok(FinishReport {
        level: is_done.then_some(level),
        attested: owner.verifier,
        statement: statement.filter(|_| is_done),
        change: Some(change),
        ..FinishReport::stopped()
    })
}

// [impl:integration/fr-005-rehearse#1]
/// Read the ledger as everybody will read it after the push. The main branch must not
/// move with an entry that has no effect.
pub(super) fn rehearse(
    remote: &Remote,
    mut reading: Reading,
    after: &Tips,
    base: &Base,
) -> Result<()> {
    reading.update(remote, after, &base.settings, &base.project)?;
    let place = after.ledger.as_deref().unwrap_or_default();
    reading.accepted(place).map_err(|reason| {
        Error::usage(format!(
            "the finish entry would not count, so nothing was integrated: {reason}"
        ))
    })
}

/// Settings that nobody can read would stop everybody, also whoever repairs them.
fn check_settings(remote: &Remote, base: &Base, candidate: &str) -> Result<()> {
    let text = remote.files(&[candidate], &config_file(&base.project))?;
    let text = text.into_iter().next().flatten();
    settings_of("HEAD", text.as_deref())
        .map(drop)
        .map_err(|error| {
            error.within(
                "the work has settings that would stop everybody, so nothing was integrated",
            )
        })
}

/// Where work begins that the main branch has already.
fn first(project: &Project, now: &Now, wish: &Wish, candidate: &str) -> Result<Base> {
    let from = match &wish.from {
        Some(from) => now.remote.commit_named(from)?,
        None => now.remote.commit_named(&format!("{candidate}^1"))?,
    };
    if from == candidate || !now.remote.is_ancestor(&from, candidate) {
        return Err(Error::usage(format!("{from} is not before HEAD")));
    }
    let mut base = Base::load(project, &from, &now.tips.branch)?;
    base.settle(&now.reading.ledger.finished());
    Ok(base)
}

/// The commit that somebody submitted, if the work does not contain it. A forge can
/// make another commit of it when it merges.
fn other_work(remote: &Remote, held: &Held, candidate: &str, merged: bool) -> Option<String> {
    let commit = held.candidate.as_ref()?;
    let is_other = held.state == State::Submitted && !merged;
    (is_other && !remote.is_ancestor(commit, candidate)).then(|| commit.clone())
}

fn refused(wish: &Wish, name: &str, refusal: &Refusal) -> Vec<Answer> {
    let answer = |name: &str| Answer::new(name, Verdict::refused(refusal.clone()));
    match wish.claims.as_slice() {
        [] => vec![answer(name)],
        claims => claims.iter().map(|id| answer(id)).collect(),
    }
}

// [impl:integration/fr-006#1]
/// The level that this command reaches. An error if the settings demand more, and
/// before anything expensive.
fn reach(
    now: &Now,
    settings: &config::Coordination,
    owner: &Owner,
    merged: bool,
) -> Result<(Enforcement, Option<&'static str>)> {
    let demanded = settings.minimum_enforcement;
    if demanded == Enforcement::Advisory {
        return Ok(match owner.verifier {
            true => (Enforcement::Checked, None),
            false => (Enforcement::Advisory, None),
        });
    }
    let below = |missing: String| {
        let branch = &now.tips.branch;
        Err(Error::usage(format!(
            "{branch} demands the level `{}`, so nothing was integrated: {missing}",
            demanded.as_str()
        )))
    };
    if !owner.verifier {
        let names: Vec<_> = settings.verifiers.keys().cloned().collect();
        return below(format!(
            "the verdict needs the signature of a verifier ({}), and you are {}. Hand the work over with \
             `specknit claim submit`",
            names.join(", "),
            owner.name
        ));
    }
    if demanded == Enforcement::Checked {
        return Ok((Enforcement::Checked, None));
    }
    if merged {
        return below("the work got there without a verdict".to_string());
    }
    if settings.enforced_by == config::EnforcedBy::Forge {
        return Ok((Enforcement::Enforced, Some(doctor::STATEMENT)));
    }
    match doctor::probe(&now.remote, &now.tips)? {
        doctor::Guard::Hook => Ok((Enforcement::Enforced, None)),
        other => below(format!("{}. See `specknit claim doctor`", other.text())),
    }
}

// [impl:integration/fr-005-judge#1]
/// What the gate says about the working tree with the settings of `base`, and a
/// digest of the requirements.
fn judge(
    project: &Project,
    cwd: &Path,
    runners: &Registry,
    base: &Base,
) -> Result<(GateReport, String)> {
    let name = format!("{}:{}", short(&base.commit), config_file(&base.project));
    let text = base.text.as_deref().map(std::str::from_utf8).transpose();
    let text = text.map_err(|_| Error::usage(format!("{name} is not UTF-8")))?;
    // The strict one, whatever the caller uses for daily work.
    let config = Config::of_text(Path::new(&name), text, Profile::Ci)?;
    let inputs = config::configured_inputs(project, &config, runners)?;
    let snapshot = Snapshot::new(project, runners, &inputs, &config.scenarios.inputs);
    let report = gate::gate(&gate::Request {
        snapshot: &snapshot,
        cwd,
        config: &config,
        execution: config::configured_evidence(project, &config),
        trusted_base: Some(&base.commit),
        base: None,
        revision_base: Some(&base.commit),
    });
    let mut hasher = Sha256::new();
    let mut items: Vec<_> = snapshot.requirements()?.items.iter().collect();
    items.sort_by(|a, b| (&a.id, &a.file, a.line).cmp(&(&b.id, &b.file, b.line)));
    for item in items {
        for text in [
            &item.id,
            item.title.as_deref().unwrap_or_default(),
            &item.statement,
        ] {
            hasher.update(text);
            hasher.update([0]);
        }
    }
    let digest = hasher.finalize();
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok((report, format!("sha256:{digest}")))
}

/// What the entry of a request did.
pub(super) fn answers(
    claims: &[String],
    finish: &Finish,
    ledger: &Ledger,
    branch: &str,
) -> Vec<Answer> {
    let commit = finish.candidate.clone();
    if claims.is_empty() {
        return vec![Answer::new(branch, Verdict::Integrated { commit })];
    }
    let answers = claims.iter().map(|id| {
        let task = ledger.find(id).map(Held::key).unwrap_or_default();
        let commit = commit.clone();
        Answer::new(id, Verdict::Finished { task, commit })
    });
    answers.collect()
}

impl Attempt<'_> {
    // [impl:integration/fr-005-again#1]
    /// Decide with the newest ledger whether the judged work can go in. The judgement
    /// holds as long as the main branch is where it was.
    pub(super) fn finish(
        &self,
        ground: &Ground,
        claims: &[String],
        work: &Work,
    ) -> (Vec<Answer>, Option<Entry>) {
        let (base, ledger) = (ground.base, ground.ledger);
        let finish = &work.finish;
        let moved = (!finish.merged && base.commit != finish.base).then(|| Refusal::MainMoved {
            now: base.commit.clone(),
        });
        let taken = || {
            let is_free = claims.is_empty().then(|| ground.taken(&work.changed_files));
            is_free.flatten()
        };
        let whole = moved.or_else(taken);
        let mut answers = answers(claims, finish, ledger, &ground.base.branch);
        for answer in &mut answers {
            let refusal = whole.clone().or_else(|| {
                let id = claims.iter().find(|id| **id == answer.name)?;
                match can_finish(ledger, id, &self.owner) {
                    Ok(held) if held.candidate != work.submitted[id] => Some(Refusal::OtherWork {
                        submitted: held.candidate.clone().unwrap_or_default(),
                    }),
                    Ok(_) => None,
                    Err(refusal) => Some(refusal),
                }
            });
            if let Some(refusal) = refusal {
                answer.verdict = Verdict::refused(refusal);
            }
        }
        let is_ok = answers.iter().all(Answer::is_ok);
        let action = Action::Finish(Box::new(finish.clone()));
        (answers, is_ok.then(|| self.entry(base, action)))
    }

    /// The branches that go along with the entry.
    pub(super) fn moves(&self, remote: &Remote, tips: &Tips) -> Result<Vec<Move>> {
        Ok(match self.change {
            Change::Submit { claims, candidate } => {
                let branch = submitted(claims);
                vec![Move {
                    from: remote.tip_of(&branch)?,
                    to: candidate.clone(),
                    branch,
                }]
            }
            Change::Finish {
                work: Some(work), ..
            } if !work.finish.merged => vec![Move {
                branch: tips.branch.clone(),
                from: Some(work.finish.base.clone()),
                to: work.finish.candidate.clone(),
            }],
            _ => Vec::new(),
        })
    }

    /// Nobody needs the commit that was handed over any more. `ledger` is the state
    /// before.
    pub(super) fn clean_up(&self, remote: &Remote, ledger: &Ledger) {
        let (Change::Finish { claims, .. } | Change::Withdraw { claims, .. }) = self.change else {
            return;
        };
        let was_submitted = |id: &String| {
            let held = ledger.find(id);
            held.is_some_and(|held| held.state == State::Submitted)
        };
        if claims.first().is_some_and(was_submitted) {
            remote.delete(&submitted(claims));
        }
    }
}

/// The branch with the work for these claims.
fn submitted(claims: &[String]) -> String {
    let first = claims.first().map_or("", String::as_str);
    format!("{SUBMITTED}/{first}")
}

impl Report for FinishReport {
    fn text(&self) -> String {
        const NOTHING: &str = "Nothing was sent to the remote.";
        if let Some(check) = &self.check {
            return format!("{}\n\n{NOTHING}", check.text());
        }
        if let Some(gate) = &self.gate {
            return format!("{}\n\n{NOTHING}", gate.text());
        }
        let mut text = self.change.as_ref().map(Report::text).unwrap_or_default();
        if let Some(level) = self.level {
            let verdict = match self.attested {
                true => "attested by a verifier",
                false => "reported, which proves only that somebody says so",
            };
            text += &format!("\nLevel {}, the verdict is {verdict}", level.as_str());
        }
        if let Some(statement) = self.statement {
            text += &format!("\n⚠ {statement}");
        }
        text
    }

    fn outcome(&self) -> Outcome {
        let check = self.check.as_ref().map(Report::outcome);
        let gate = self.gate.as_ref().map(Report::outcome);
        let change = self.change.as_ref().map(Report::outcome);
        check.or(gate).or(change).unwrap_or(Outcome::Defects)
    }
}
