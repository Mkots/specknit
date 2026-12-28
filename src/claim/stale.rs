//! Whether the main branch still is what a claim was made for.

use serde::Serialize;

use super::base::{Base, Now};
use crate::error::Result;
use crate::ledger::{Changed, Held};
use crate::policy_diff::Change;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Freshness {
    Current,
    /// Something that the work relies on is different now.
    Stale,
    /// Nobody can compare it, and `reason` says why.
    Unknown,
    /// The task is done, so nothing relies on the inputs any more.
    Done,
}

/// An input that changed, and how the task leads to it.
#[derive(Debug, Clone, Serialize)]
pub struct Input {
    #[serde(flatten)]
    pub changed: Changed,
    /// From the task to the input. Empty if nobody knows any more.
    pub way: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Assessment {
    pub freshness: Freshness,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed_inputs: Vec<Input>,
    /// They count for the verdict about the work, and make no claim stale.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed_settings: Vec<Change>,
    /// Why nobody can tell whether the settings changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings_unknown: Option<String>,
}

impl Base {
    // [impl:stale-claims/fr-001-assess#1]
    /// Hold a claim against the main branch.
    pub fn assess(&self, held: &Held) -> Result<Assessment> {
        let mut assessment = Assessment {
            freshness: Freshness::Current,
            reason: None,
            changed_inputs: Vec::new(),
            changed_settings: Vec::new(),
            settings_unknown: None,
        };
        let changes = match self.now(held)? {
            Now::Open { inputs, paths } => held.changes(&inputs, &paths),
            Now::Gone => vec![Changed::Gone],
            Now::Done => {
                assessment.freshness = Freshness::Done;
                return Ok(assessment);
            }
            Now::Unknown(reason) => {
                assessment.freshness = Freshness::Unknown;
                assessment.reason = Some(reason);
                return Ok(assessment);
            }
        };
        if !changes.is_empty() {
            assessment.freshness = Freshness::Stale;
        }
        for changed in changes {
            let way = self.way(held, &changed)?;
            assessment.changed_inputs.push(Input { changed, way });
        }
        match self.changed_settings(held) {
            Ok(changes) => assessment.changed_settings = changes,
            Err(error) => assessment.settings_unknown = Some(error.to_string()),
        }
        Ok(assessment)
    }
}

impl Input {
    /// One line for people.
    pub fn text(&self) -> String {
        let what = match &self.changed {
            Changed::Gone => return "the main branch does not have the task any more".to_string(),
            Changed::Task => return "the text of the task changed".to_string(),
            Changed::Paths { added, removed } => {
                return format!("the files of the task changed: {}", lists(added, removed));
            }
            Changed::Prerequisites { added, removed } => {
                return format!("the prerequisites changed: {}", lists(added, removed));
            }
            Changed::Requirement { id, before, after } => {
                format!("{id} {}", requirement(before.as_deref(), after.as_deref()))
            }
            Changed::File {
                file,
                before,
                after,
            } => {
                let what = match (before, after) {
                    (None, _) => "belongs to it now",
                    (_, None) => "was removed, or belongs to it no more",
                    _ => "changed",
                };
                format!("{file} {what}")
            }
        };
        match self.way.is_empty() {
            true => format!("{what}  (nobody knows any more what led to it)"),
            false => format!("{what}  ({})", self.way.join(" → ")),
        }
    }
}

fn requirement(before: Option<&str>, after: Option<&str>) -> String {
    const MISSING: &str = "missing";
    // The revision and a digest of the text
    let revision = |state: &str| {
        let revision = state
            .split_once(' ')
            .map_or(state, |(revision, _)| revision);
        format!("#{revision}")
    };
    match (before, after) {
        (Some(MISSING), Some(_)) => "exists now".to_string(),
        (Some(_), Some(MISSING)) => "was removed".to_string(),
        (Some(before), Some(after)) => match (revision(before), revision(after)) {
            (before, after) if before == after => format!("has another text at {after}"),
            (before, after) => format!("is at {after}, and was at {before}"),
        },
        (None, _) => "is needed now".to_string(),
        (_, None) => "is not needed any more".to_string(),
    }
}

fn lists(added: &[String], removed: &[String]) -> String {
    let added = added.iter().map(|name| format!("+{name}"));
    let removed = removed.iter().map(|name| format!("-{name}"));
    let all: Vec<String> = added.chain(removed).collect();
    match all.is_empty() {
        true => "it names none now, or named none before".to_string(),
        false => all.join(", "),
    }
}

impl Assessment {
    /// The lines below a claim.
    pub fn lines(&self) -> Vec<String> {
        let inputs = self
            .changed_inputs
            .iter()
            .map(|input| format!("⚠ {}", input.text()));
        let mut lines: Vec<String> = inputs.collect();
        if let Some(reason) = &self.reason {
            lines.push(format!(
                "⚠ cannot be compared with the main branch: {reason}"
            ));
        }
        if !self.changed_settings.is_empty() {
            let names: Vec<&str> = {
                let names = self.changed_settings.iter();
                names.map(|change| change.subject.as_str()).collect()
            };
            lines.push(format!(
                "settings changed since, which makes no claim stale: {}",
                names.join(", ")
            ));
        }
        if let Some(reason) = &self.settings_unknown {
            lines.push(format!(
                "nobody can tell whether settings changed since: {reason}"
            ));
        }
        lines
    }
}
