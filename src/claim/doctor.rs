//! `specknit claim doctor`: which level the remote really has.

use serde::Serialize;

use super::base::Base;
use super::report::owner;
use super::{Options, own_name};
use crate::config::{EnforcedBy, Enforcement};
use crate::error::{Outcome, Result};
use crate::ledger::Owner;
use crate::output::Report;
use crate::project::Project;
use crate::remote::{PROBE, Pushed, Remote, Tips};

/// What the hook says about itself, with the branch after it.
pub const MARK: &str = "specknit guards";

/// For the level that nobody can see from outside.
pub const STATEMENT: &str = "that only a verifier can push to the main branch is a statement of the administrator \
    (coordination.enforced_by = \"forge\"), and specknit cannot check it";

/// What keeps a commit without an entry away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "guard", rename_all = "kebab-case")]
pub enum Guard {
    /// Both parts of the hook.
    Hook,
    /// The branch for probes got the commit.
    Nothing,
    /// Only the part that looks before the push, so a race stays possible.
    NoLock,
    /// The hook looks after another branch.
    OtherBranch { branch: String },
    /// The remote refused for another reason, such as rights.
    Rights { reason: String },
}

impl Guard {
    pub fn text(&self) -> String {
        match self {
            Self::Hook => {
                format!("the hook refuses a commit without a finish entry, tried with {PROBE}")
            }
            Self::Nothing => format!(
                "the remote accepted a commit without a finish entry on {PROBE}, so it has no hook of \
                 specknit, or its settings do not demand `enforced`"
            ),
            Self::NoLock => {
                "the remote has the hook `pre-receive` and not `reference-transaction`, so a \
                takeover during a push stays possible"
                    .to_string()
            }
            Self::OtherBranch { branch } => {
                format!("the hook guards {branch} and not the main branch")
            }
            Self::Rights { reason } => {
                let reason = reason.lines().next().unwrap_or_default().trim();
                format!(
                    "the remote refused a push to {PROBE}, and not because of the hook: {reason}"
                )
            }
        }
    }
}

// [impl:integration/fr-007#1]
/// Try whether the remote lets a commit through that has no entry.
pub fn probe(remote: &Remote, tips: &Tips) -> Result<Guard> {
    let probed = remote.probe(tips)?;
    let marks = probed.said.lines();
    let marks = marks.filter_map(|line| line.split_once(MARK));
    let branch = marks.map(|(_, rest)| rest.trim()).next();
    let own = format!("refs/heads/{}", tips.branch);
    Ok(match (branch, probed.pushed) {
        (Some(branch), _) if branch != own => Guard::OtherBranch {
            branch: branch.to_string(),
        },
        (Some(_), _) if probed.is_there => Guard::NoLock,
        (None, _) if probed.is_there => Guard::Nothing,
        // The remote breaks off if the second part refuses, or says that it was a hook.
        (Some(_), Pushed::NoAnswer(_)) => Guard::Hook,
        (Some(_), Pushed::Rejected(reason)) if reason.contains("hook") => Guard::Hook,
        (_, Pushed::Rejected(reason) | Pushed::NoAnswer(reason)) => Guard::Rights { reason },
        (_, Pushed::Accepted) => Guard::Nothing,
    })
}

#[derive(Debug, Serialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub remote: String,
    pub branch: String,
    pub demanded: Enforcement,
    pub enforced_by: EnforcedBy,
    pub verifiers: Vec<String>,
    /// Who asks.
    pub you: Owner,
    #[serde(flatten)]
    pub guard: Guard,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statement: Option<&'static str>,
    /// Why the demanded level is not reached.
    pub problems: Vec<String>,
}

/// Hold the settings against what the remote does.
pub fn doctor(project: &Project, options: &Options) -> Result<DoctorReport> {
    let remote = Remote::new(project, &options.remote, options.branch.as_deref())?;
    let tips = remote.ask()?;
    let base = Base::load(project, &tips.main, &tips.branch)?;
    let settings = &base.settings;
    let (you, _) = own_name(&remote, &tips, settings)?;
    let guard = probe(&remote, &tips)?;
    let demanded = settings.minimum_enforcement;
    let is_forge = settings.enforced_by == EnforcedBy::Forge;
    let mut problems = Vec::new();
    let mut statement = None;
    if demanded == Enforcement::Enforced {
        match &guard {
            Guard::Hook => {}
            _ if is_forge => {
                statement = Some(STATEMENT);
                // The verifier may push, and nobody else.
                if !matches!(guard, Guard::Rights { .. }) && !you.verifier {
                    problems.push(format!(
                        "you are no verifier and could push to {PROBE}. Give this branch the same rights as \
                         {}, and look at both",
                        tips.branch
                    ));
                }
            }
            _ => problems.push(guard.text()),
        }
    }
    Ok(DoctorReport {
        ok: problems.is_empty(),
        remote: remote.name.clone(),
        branch: tips.branch,
        demanded,
        enforced_by: settings.enforced_by,
        verifiers: settings.verifiers.keys().cloned().collect(),
        you,
        guard,
        statement,
        problems,
    })
}

impl Report for DoctorReport {
    fn text(&self) -> String {
        let verifiers = match self.verifiers.is_empty() {
            true => "none, so each verdict is only reported".to_string(),
            false => self.verifiers.join(", "),
        };
        let role = match self.you.verifier {
            true => ", a verifier",
            false => "",
        };
        let mut lines = vec![
            format!("{} of {}", self.branch, self.remote),
            format!("  demanded   {}", self.demanded.as_str()),
            format!("  verifiers  {verifiers}"),
            format!("  you        {}{role}", owner(&self.you)),
            format!("  probe      {}", self.guard.text()),
            String::new(),
        ];
        if let Some(statement) = self.statement {
            lines.push(format!("⚠ {statement}"));
        }
        let problems = self.problems.iter();
        lines.extend(problems.map(|problem| format!("✘ {problem}")));
        if self.ok {
            let level = self.demanded.as_str();
            lines.push(match self.statement {
                Some(_) => format!("Nothing speaks against the level `{level}`"),
                None => format!("✔ the remote allows the level `{level}`"),
            });
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
