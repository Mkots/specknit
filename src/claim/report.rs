//! What `specknit claim` answers, and how it is shown.

use jiff::{SpanRound, Timestamp, Unit};
use serde::Serialize;

use super::base::Base;
use crate::error::Outcome;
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

fn owner(owner: &Owner) -> String {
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
    pub fn new(remote: &str, tips: &Tips, base: &Base, ledger: &Ledger, all: bool) -> Self {
        let done = base.done();
        let claims = ledger.claims().iter();
        let claims = claims.filter(|held| all || held.state == State::Active);
        let claims = claims.map(|held| Listed {
            done: done.contains(&held.key()),
            held: held.clone(),
        });
        Self {
            remote: remote.to_string(),
            branch: tips.branch.clone(),
            base: tips.main.clone(),
            ledger: tips.ledger.clone(),
            require_signatures: base.settings.require_signatures,
            max_active: base.settings.max_active,
            claims: claims.collect(),
            not_counted: ledger.not_counted.clone(),
        }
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
        for Listed { held, done } in &self.claims {
            let state = match held.state {
                State::Active if *done => "done, holds nothing",
                State::Active => "active",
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
            if let Some(reason) = &held.reason {
                lines.push(format!("    taken over: {reason}"));
            }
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
