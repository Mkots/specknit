//! Which part of the project the gate evaluates, and why.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Check, Finding, Request};
use crate::affected::{self, Reason};
use crate::approval::Pattern;
use crate::error::Result;
use crate::git::{self, Comparison};
use crate::review::Compared;
use crate::snapshot::Snapshot;

/// What was asked for, and what was evaluated.
#[derive(Debug, Clone, Serialize)]
pub struct Scope {
    pub requested: Extent,
    pub effective: Extent,
    /// Set if a part was asked for and the base is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Base>,
    /// The change affects no requirement.
    pub no_impact: bool,
    /// Why everything was evaluated instead of a part.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fallback: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Extent {
    Full,
    Affected,
}

/// Both sides of the comparison.
#[derive(Debug, Clone, Serialize)]
pub struct Base {
    /// As the user named it.
    pub revision: String,
    pub merge_base: String,
    pub head: String,
    /// The working tree is not that of `head`.
    pub uncommitted: bool,
    pub changed_files: usize,
}

/// The requirements to evaluate by ID, with the reasons.
type Selected = BTreeMap<String, Vec<Reason>>;

/// What to evaluate since a base.
pub(super) struct Part {
    pub scope: Scope,
    /// `None` if the change has no bounds.
    pub selected: Option<Selected>,
    /// Empty if the base cannot be compared.
    pub changed_files: Vec<String>,
    /// The comparison with the base, for others that need it.
    pub compared: Option<Compared>,
}

impl Extent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Affected => "affected",
        }
    }
}

impl Scope {
    pub fn full() -> Self {
        Self {
            requested: Extent::Full,
            effective: Extent::Full,
            base: None,
            no_impact: false,
            fallback: Vec::new(),
        }
    }

    /// That of an evaluation that did not start.
    pub fn unknown(base: Option<&str>) -> Self {
        match base {
            Some(_) => Self {
                requested: Extent::Affected,
                ..Self::full()
            },
            None => Self::full(),
        }
    }

    /// How much the verdict is about, for a summary. Nothing if everything was
    /// asked for.
    pub(super) fn details(&self, left_out: usize) -> Vec<String> {
        match (self.requested, self.effective) {
            (Extent::Full, _) => Vec::new(),
            (_, Extent::Affected) if left_out > 0 => vec![format!(
                "only what the change affects was evaluated, and nothing is known about the other \
                 {left_out} requirements"
            )],
            (_, Extent::Affected) => {
                vec!["only what the change affects was evaluated".to_string()]
            }
            // The evaluation did not start.
            (_, Extent::Full) if self.fallback.is_empty() => Vec::new(),
            (_, Extent::Full) => {
                let reasons = self.fallback.join(", ");
                vec![format!("everything was evaluated, because {reasons}")]
            }
        }
    }

    pub(super) fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(base) = &self.base {
            let short = |commit: &str| commit.get(..12).unwrap_or(commit).to_string();
            let and = if base.uncommitted {
                " and uncommitted changes"
            } else {
                ""
            };
            lines.push(format!(
                "Changes from {}, the merge base with {}, to {}{and}: {} files",
                short(&base.merge_base),
                base.revision,
                short(&base.head),
                base.changed_files,
            ));
        }
        if self.no_impact {
            lines.push("The change affects no requirement (no_impact).".to_string());
        }
        if !self.fallback.is_empty() {
            lines.push("Everything was evaluated, because".to_string());
            lines.extend(self.fallback.iter().map(|reason| format!("  {reason}")));
        }
        lines
    }
}

// [impl:affected/fr-001#1]
/// What changes since the merge base with `base` can affect. An error means that the project cannot be traced.
pub(super) fn since(request: &Request, base: &str) -> Result<Part> {
    let snapshot: &Snapshot = request.snapshot;
    let project = &snapshot.project;
    snapshot.requirements()?;
    let mut known = None;
    let mut scope = Scope::unknown(Some(base));
    let mut changed_files = Vec::new();
    let mut select = || {
        let comparison = Comparison::new(project, base)?;
        let head = git::head(project)?;
        scope.base = Some(Base {
            revision: base.to_string(),
            merge_base: comparison.merge_base.clone(),
            uncommitted: !git::changed_since(project, &head)?.is_empty(),
            changed_files: comparison.changed_files.len(),
            head,
        });
        changed_files = comparison.changed_files.keys().cloned().collect();
        let compared = known.insert(affected::compare(snapshot, comparison)?);
        affected::select(snapshot, compared, &request.config.impact)
    };
    let selection = select().unwrap_or_else(|error| affected::Selection {
        fallback: vec![format!("the base cannot be compared: {error}")],
        ..affected::Selection::default()
    });
    if !selection.fallback.is_empty() {
        scope.fallback = selection.fallback;
        return Ok(Part {
            scope,
            selected: None,
            changed_files,
            compared: known,
        });
    }
    scope.effective = Extent::Affected;
    scope.no_impact = selection.requirements.is_empty();
    Ok(Part {
        scope,
        selected: Some(selection.requirements),
        changed_files,
        compared: known,
    })
}

// [impl:affected/fr-010#1]
/// The changed files that must not lead to an empty evaluation, as a defect.
pub(super) fn refuse_empty(changed_files: &[String], required: &[Pattern]) -> Option<Finding> {
    let found = changed_files.iter().filter_map(|file| {
        let pattern = required.iter().find(|pattern| pattern.matches(file))?;
        Some((file, pattern.as_str()))
    });
    let found: Vec<(&String, &str)> = found.collect();
    let (first, _) = found.first()?;
    let message =
        "no requirement was evaluated, although gate.require_evaluation has changed files";
    let mut finding = Finding::new("scope.nothing_evaluated", Check::Trace, message);
    finding.notes = found
        .iter()
        .map(|(file, pattern)| format!("{file} (`{pattern}`)"))
        .collect();
    Some(finding.at(first, None))
}
