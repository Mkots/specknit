//! What `specknit claim` answers, and how it is shown.

use jiff::{SpanRound, Timestamp, Unit};
use serde::Serialize;

use super::base::Base;
use super::stale::{Assessment, Freshness, Input};
use crate::error::{Outcome, Result};
use crate::ledger::{Claim, Held, Ledger, NotCounted, Owner, Refusal, State};
use crate::output::Report;
use crate::remote::Tips;

/// What became of one task or claim.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum Verdict {
    Claimed {
        claim: Claim,
    },
    Released {
        task: String,
    },
    Renewed {
        task: String,
        /// What changed since. `None` if the request was carried out before.
        #[serde(skip_serializing_if = "Option::is_none")]
        accepted: Option<Vec<Input>>,
    },
    Widened {
        task: String,
        added: Vec<String>,
    },
    Submitted {
        task: String,
        /// The commit with the work.
        candidate: String,
    },
    Withdrawn {
        task: String,
    },
    Finished {
        task: String,
        /// What the main branch got.
        commit: String,
    },
    /// The same without a task.
    Integrated {
        commit: String,
    },
    Refused {
        #[serde(flatten)]
        refusal: Refusal,
        reason: String,
    },
}

impl Verdict {
    pub fn refused(refusal: Refusal) -> Self {
        let reason = refusal.text();
        Self::Refused { refusal, reason }
    }
}

#[derive(Debug, Serialize)]
pub struct Answer {
    /// The task or the claim, as the user named it.
    pub name: String,
    #[serde(flatten)]
    pub verdict: Verdict,
}

impl Answer {
    pub fn new(name: &str, verdict: Verdict) -> Self {
        let name = name.to_string();
        Self { name, verdict }
    }

    pub fn is_ok(&self) -> bool {
        !matches!(self.verdict, Verdict::Refused { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Known {
    /// The ledger says what `answers` say.
    Decided,
    /// The remote did not answer after something was sent to it.
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct ChangeReport {
    state: Known,
    /// Whoever repeats the command with it gets the same claims and no second ones.
    pub request: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<Owner>,
    /// How often something was pushed.
    pub attempts: u32,
    pub answers: Vec<Answer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl ChangeReport {
    pub fn decided(request: &str, owner: &Owner, attempts: u32, answers: Vec<Answer>) -> Self {
        Self {
            state: Known::Decided,
            request: request.to_string(),
            owner: Some(owner.clone()),
            attempts,
            answers,
            message: None,
        }
    }

    // [impl:claims/fr-006-answer#1]
    pub fn unknown(request: &str, attempts: u32, message: String) -> Self {
        Self {
            state: Known::Unknown,
            request: request.to_string(),
            owner: None,
            attempts,
            answers: Vec::new(),
            message: Some(message),
        }
    }
}

pub(super) fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

pub(super) fn owner(owner: &Owner) -> String {
    let mark = if owner.confirmed {
        ""
    } else {
        " (unconfirmed)"
    };
    format!("{}{mark}", owner.name)
}

fn paths(claim: &Claim) -> String {
    match claim.paths.is_empty() {
        true => "alone, because nobody can tell what it changes".to_string(),
        false => claim.paths.join(", "),
    }
}

fn renewed(name: &str, task: &str, accepted: Option<&[Input]>) -> String {
    let Some(accepted) = accepted else {
        return format!(
            "✔ {name}: renewed {task} before. The answer that was lost had what changed, so read the \
             requirements of the task again"
        );
    };
    if accepted.is_empty() {
        return format!("✔ {name}: {task} is current, there was nothing to renew");
    }
    let mut lines = vec![format!("✔ {name}: renewed {task}. You accepted")];
    lines.extend(accepted.iter().map(|input| format!("    {}", input.text())));
    lines.join("\n")
}

impl Report for ChangeReport {
    fn text(&self) -> String {
        if self.state == Known::Unknown {
            let (request, message) = (&self.request, self.message.as_deref());
            return format!(
                "? unknown: the remote did not answer, so nobody knows whether this is in the ledger\n  {}\n\n\
                 Do not start to work. Repeat the command with `--request {request}`: it finds what was sent \
                 and claims nothing twice.",
                message.unwrap_or_default().replace('\n', "\n  ")
            );
        }
        let mut lines: Vec<String> = Vec::new();
        for answer in &self.answers {
            let name = &answer.name;
            lines.push(match &answer.verdict {
                Verdict::Claimed { claim } => format!(
                    "✔ {name}: claim {}, generation {}\n    {}",
                    claim.id,
                    claim.generation,
                    paths(claim)
                ),
                Verdict::Released { task } => format!("✔ {name}: released {task}"),
                Verdict::Renewed { task, accepted } => renewed(name, task, accepted.as_deref()),
                Verdict::Widened { task, added } if added.is_empty() => {
                    format!("✔ {name}: {task} has these files already")
                }
                Verdict::Widened { task, added } => {
                    format!("✔ {name}: {task} may change {}, too", added.join(", "))
                }
                Verdict::Submitted { task, candidate } => {
                    format!("✔ {name}: submitted {task} at {}", short(candidate))
                }
                Verdict::Withdrawn { task } => format!("✔ {name}: {task} is active again"),
                Verdict::Finished { task, commit } => {
                    format!("✔ {name}: finished {task} at {}", short(commit))
                }
                Verdict::Integrated { commit } => format!("✔ {name}: is at {} now", short(commit)),
                Verdict::Refused { reason, .. } => format!("✘ {name}: {reason}"),
            });
        }
        if self.answers.iter().any(Answer::is_ok) {
            let by = self.owner.as_ref().map(owner).unwrap_or_default();
            lines.extend([
                String::new(),
                format!("Owner {by}, request {}", self.request),
            ]);
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        match self.state {
            Known::Unknown => Outcome::Incomplete,
            Known::Decided => Outcome::of(self.answers.iter().all(Answer::is_ok)),
        }
    }
}

/// A claim in the list.
#[derive(Debug, Serialize)]
pub struct Listed {
    #[serde(flatten)]
    pub held: Held,
    /// The box of the task is checked on the main branch, so the claim keeps
    /// nobody away.
    pub done: bool,
    /// For active claims.
    #[serde(flatten)]
    pub assessment: Option<Assessment>,
}

impl Listed {
    fn is_stale(&self) -> bool {
        let assessment = self.assessment.as_ref();
        assessment.is_some_and(|assessment| assessment.freshness == Freshness::Stale)
    }
}

#[derive(Debug, Serialize)]
pub struct ListReport {
    pub remote: String,
    pub branch: String,
    /// The commit of the main branch.
    pub base: String,
    /// The last commit of the ledger, if there is one.
    pub ledger: Option<String>,
    pub require_signatures: bool,
    pub max_active: Option<usize>,
    pub claims: Vec<Listed>,
    /// Entries without an effect.
    pub not_counted: Vec<NotCounted>,
}

impl ListReport {
    // [impl:claims/fr-011#1]
    pub fn new(remote: &str, tips: &Tips, base: &Base, ledger: &Ledger, all: bool) -> Result<Self> {
        let done = base.done();
        let claims = ledger.claims().iter();
        let claims = claims.filter(|held| all || held.is_open());
        let claims = claims.map(|held| {
            let is_active = held.is_open();
            Ok(Listed {
                done: done.contains(&held.key()),
                assessment: is_active.then(|| base.assess(held)).transpose()?,
                held: held.clone(),
            })
        });
        Ok(Self {
            remote: remote.to_string(),
            branch: tips.branch.clone(),
            base: tips.main.clone(),
            ledger: tips.ledger.clone(),
            require_signatures: base.settings.require_signatures,
            max_active: base.settings.max_active,
            claims: claims.collect::<Result<_>>()?,
            not_counted: ledger.not_counted.clone(),
        })
    }
}

/// `3h 12m`, by the clocks of who claimed and of who asks.
fn age(at: &str) -> String {
    let Ok(since) = at.parse::<Timestamp>() else {
        return format!("since {at}");
    };
    let span = Timestamp::now().since(since);
    let rounded = span.and_then(|span| {
        let round = SpanRound::new().largest(Unit::Day).smallest(Unit::Minute);
        span.round(round.days_are_24_hours())
    });
    match rounded {
        Ok(span) if span.is_positive() => format!("for {span:#}"),
        _ => format!("since {at}"),
    }
}

impl Report for ListReport {
    fn text(&self) -> String {
        let (remote, branch) = (&self.remote, &self.branch);
        let commit = self.base.get(..12).unwrap_or(&self.base);
        let mut lines = vec![format!("Claims on {remote}, with {branch} at {commit}")];
        if self.claims.is_empty() {
            lines.extend([String::new(), "  no claims".to_string()]);
        }
        for listed in &self.claims {
            let Listed {
                held,
                done,
                assessment,
            } = listed;
            let state = match held.state {
                State::Active if *done => "done, holds nothing",
                State::Active if listed.is_stale() => "stale",
                State::Active => "active",
                State::Submitted if *done => "submitted, and done already",
                State::Submitted if listed.is_stale() => "submitted, stale",
                State::Submitted => "submitted",
                State::Finished => "finished",
                State::Released => "released",
                State::Superseded => "taken over",
            };
            let claim = &held.claim;
            lines.push(String::new());
            lines.push(format!(
                "  {}  {state}, {} {}",
                held.key(),
                owner(&held.owner),
                age(&held.at)
            ));
            lines.push(format!(
                "    claim {}, generation {}",
                claim.id, claim.generation
            ));
            let by = [("worker", &held.worker), ("session", &held.session)];
            let by = by.iter().filter_map(|(name, value)| {
                let value = value.as_ref()?;
                Some(format!("{name} {value}"))
            });
            let by: Vec<String> = by.collect();
            if !by.is_empty() {
                lines.push(format!("    {}", by.join(", ")));
            }
            lines.push(format!("    {}", paths(claim)));
            if let Some(candidate) = &held.candidate {
                lines.push(format!("    commit {}", short(candidate)));
            }
            if let Some(reason) = &held.reason {
                lines.push(format!("    taken over: {reason}"));
            }
            for (path, reason) in &held.added {
                lines.push(format!("    added {path}: {reason}"));
            }
            let assessment = assessment.iter().flat_map(Assessment::lines);
            lines.extend(assessment.map(|line| format!("    {line}")));
        }
        if !self.not_counted.is_empty() {
            lines.extend([String::new(), "Not counted".to_string()]);
        }
        for entry in &self.not_counted {
            let commit = entry.place.get(..12).unwrap_or(&entry.place);
            let by = entry.owner.as_deref().unwrap_or("nobody");
            let tasks = match entry.tasks.is_empty() {
                true => String::new(),
                false => format!(" for {}", entry.tasks.join(", ")),
            };
            lines.push(format!("  ⚠ {commit} by {by}{tasks}: {}", entry.reason));
        }
        lines.join("\n")
    }
}

/// What can start next to the claims that the last command of this clone has seen.
#[derive(Debug, Serialize)]
pub struct ReadyReport<R> {
    #[serde(flatten)]
    pub ready: R,
    /// Nobody was asked, so there may be newer ones.
    pub last_seen: ListReport,
}

impl<R: Report> Report for ReadyReport<R> {
    fn text(&self) -> String {
        let claims = &self.last_seen;
        let ledger = claims.ledger.as_deref().unwrap_or_default();
        let commit = |commit: &str| commit.get(..12).unwrap_or(commit).to_string();
        let mut lines = vec![
            self.ready.text(),
            String::new(),
            format!(
                "Claimed, as of the last `specknit claim` here (main branch {}, ledger {})",
                commit(&claims.base),
                commit(ledger)
            ),
        ];
        for listed in &claims.claims {
            let held = &listed.held;
            let state = if listed.is_stale() { "stale, " } else { "" };
            let (task, id) = (&held.claim.task, &held.claim.id);
            let by = owner(&held.owner);
            lines.push(format!("  {task}  {state}{by}, claim {id}"));
            let below = listed.assessment.iter().flat_map(Assessment::lines);
            lines.extend(below.map(|line| format!("      {line}")));
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        self.ready.outcome()
    }
}
