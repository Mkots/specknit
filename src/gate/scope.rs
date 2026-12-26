//! Which part of the project the gate evaluates, and why.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Request;
use crate::affected::{self, Reason};
use crate::error::Result;
use crate::git::{self, Comparison};
use crate::verify::Shared;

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
/// What changes since the merge base with `base` can affect, or `None` if that
/// has no bounds. An error means that the project cannot be traced.
pub(super) fn since(
    request: &Request,
    shared: &Shared,
    base: &str,
) -> Result<(Scope, Option<Selected>)> {
    let project = request.project;
    let requirements = shared.requirements()?;
    let declared = &request.config.scenarios.inputs;
    let files = shared.files(declared)?;
    let mut scope = Scope::unknown(Some(base));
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
        let compared = affected::compare(project, comparison, requirements)?;
        affected::select(
            project,
            requirements,
            &compared,
            files,
            declared,
            &request.config.impact,
        )
    };
    let selection = select().unwrap_or_else(|error| affected::Selection {
        fallback: vec![format!("the base cannot be compared: {error}")],
        ..affected::Selection::default()
    });
    if !selection.fallback.is_empty() {
        scope.fallback = selection.fallback;
        return Ok((scope, None));
    }
    scope.effective = Extent::Affected;
    // [impl:affected/fr-006#1]
    scope.no_impact = selection.requirements.is_empty();
    Ok((scope, Some(selection.requirements)))
}
