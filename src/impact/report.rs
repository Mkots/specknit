//! What `specknit impact` found, and how it is shown.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::joint::JointChanges;
use crate::bindings::{Bound, Rebound};
use crate::git::Comparison;
use crate::output::Report;
use crate::review::Kind;
use crate::trace::{Edge, Node, Traversal, feature_of, is_test};

/// The outcome is always clean: this is advice.
#[derive(Debug, Serialize)]
pub struct ImpactReport {
    /// Set for a comparison with a Git revision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Comparison>,
    pub changed: Vec<Changed>,
    /// What relies on the changed items, directly or not.
    pub affected: Vec<Affected>,
    /// The links that lead from the affected items to the changed ones.
    pub links: Vec<Edge>,
    /// The limit, if there is one.
    pub depth: Option<usize>,
    pub truncated: bool,
    /// Links between items that the base has and the working tree has not.
    pub removed_links: Vec<Edge>,
    pub features: Vec<FeatureImpact>,
    pub tests: Vec<TestToReview>,
    /// Changed files that lead to no requirement, not even by a binding, so
    /// their effect is unknown.
    pub untraced_files: Vec<String>,
    /// Code and tests that changed together. Set like `comparison`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint_changes: Option<JointChanges>,
}

/// How sure it is that something is affected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Basis {
    /// The definition of a requirement changes, and references lead to it.
    Explicit,
    /// A file changes in which there is something for the requirement. It may
    /// be another part of the file.
    Possible,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Reason {
    /// It was named in the question.
    Named,
    Definition {
        change: Kind,
    },
    /// The file defines it.
    Document {
        file: String,
    },
    Code {
        id: String,
        file: String,
    },
    Test {
        id: String,
        file: String,
    },
    RemovedEvidence {
        id: String,
        file: String,
    },
    /// A binding says that the file belongs to it.
    Bound(Bound),
    /// Another binding than before.
    Binding(Rebound),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    #[serde(flatten)]
    pub node: Node,
    pub basis: Basis,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Affected {
    #[serde(flatten)]
    pub node: Node,
    /// In dependencies. The design of a changed item has no distance to it.
    pub depth: usize,
    pub basis: Basis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureImpact {
    /// The ID group.
    pub feature: String,
    pub changed: usize,
    pub affected: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestToReview {
    pub id: String,
    pub file: String,
    pub line: usize,
    /// The changed or affected requirements that it is for.
    pub requirements: BTreeSet<String>,
    pub basis: Basis,
    /// It is for a changed requirement, not only for one that relies on it.
    pub direct: bool,
}

impl Reason {
    pub(super) fn basis(&self) -> Basis {
        match self {
            Self::Named | Self::Definition { .. } => Basis::Explicit,
            _ => Basis::Possible,
        }
    }

    /// Whether it matters for others. A test can change without the behaviour.
    pub(crate) fn has_effect(&self) -> bool {
        match self {
            Self::Test { .. } => false,
            Self::RemovedEvidence { id, .. } => !is_test(id),
            _ => true,
        }
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Named => "named".to_string(),
            Self::Definition { change } => format!("definition: {}", change.label()),
            Self::Document { file } => format!("defined in {file}"),
            Self::Code { id, file } => format!("{id} in {file}"),
            Self::Test { id, file } => format!("{id} in {file}"),
            Self::RemovedEvidence { id, file } => format!("{id} was removed from {file}"),
            Self::Bound(bound) => bound.text(),
            Self::Binding(binding) => binding.text(),
        }
    }
}

impl Basis {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Explicit => "explicit",
            Self::Possible => "possible",
        }
    }
}

impl ImpactReport {
    pub(super) fn new(
        comparison: Option<Comparison>,
        changed: Vec<Changed>,
        affected: Vec<Affected>,
        reached: Traversal,
        removed_links: Vec<Edge>,
        tests: Vec<TestToReview>,
        untraced_files: Vec<String>,
    ) -> Self {
        let mut features: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for changed in &changed {
            if let Some(feature) = feature_of(&changed.node.id) {
                features.entry(feature).or_default().0 += 1;
            }
        }
        for affected in &affected {
            if let Some(feature) = feature_of(&affected.node.id) {
                features.entry(feature).or_default().1 += 1;
            }
        }
        let features = features.into_iter();
        let features = features.map(|(feature, (changed, affected))| FeatureImpact {
            feature: feature.to_string(),
            changed,
            affected,
        });
        Self {
            features: features.collect(),
            comparison,
            changed,
            affected,
            links: reached.edges,
            depth: reached.depth,
            truncated: reached.truncated,
            removed_links,
            tests,
            untraced_files,
            joint_changes: None,
        }
    }
}

fn item(node: &Node) -> String {
    let title = node.title.as_deref();
    let title = title.map_or(String::new(), |title| format!(" \"{title}\""));
    let removed = if node.removed { "  removed" } else { "" };
    format!("{}{title}  {}:{}{removed}", node.id, node.file, node.line)
}

impl Report for ImpactReport {
    // [impl:impact/fr-006#1]
    fn text(&self) -> String {
        let mut lines = Vec::new();
        if let Some(comparison) = &self.comparison {
            lines.push(comparison.heading());
            lines.push(String::new());
        }
        let mut part = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.push(title.to_string());
                lines.extend(entries.iter().map(|entry| format!("  {entry}")));
                lines.push(String::new());
            }
        };
        let mut entries = Vec::new();
        for changed in &self.changed {
            entries.push(format!(
                "{}  {}",
                item(&changed.node),
                changed.basis.as_str()
            ));
            let reasons = changed.reasons.iter();
            entries.extend(reasons.map(|reason| format!("  • {}", reason.text())));
        }
        part("Changed", entries);
        for (basis, title) in [
            (Basis::Explicit, "Affected, by explicit links"),
            (
                Basis::Possible,
                "Possibly affected, because linked files changed",
            ),
        ] {
            let affected = self.affected.iter().filter(|entry| entry.basis == basis);
            let affected = affected.map(|entry| format!("{}  {}", entry.depth, item(&entry.node)));
            part(title, affected.collect());
        }
        let edges = |edges: &[Edge]| edges.iter().map(Edge::text).collect();
        part("Links, as they are written", edges(&self.links));
        if self.truncated {
            let hint = "raise --depth or leave it out to see it".to_string();
            part("There is more beyond this depth", vec![hint]);
        }
        part("Links that were removed", edges(&self.removed_links));
        let features = self.features.iter().map(|feature| {
            let (changed, affected) = (feature.changed, feature.affected);
            format!(
                "{}  {changed} changed, {affected} affected",
                feature.feature
            )
        });
        part("Features", features.collect());
        for (is_direct, title) in [
            (true, "Tests to review"),
            (false, "Tests of affected requirements"),
        ] {
            let tests = self.tests.iter().filter(|test| test.direct == is_direct);
            let tests = tests.map(|test| {
                let requirements: Vec<_> = test.requirements.iter().map(String::as_str).collect();
                format!(
                    "{}  {}:{}  for {}  {}",
                    test.id,
                    test.file,
                    test.line,
                    requirements.join(", "),
                    test.basis.as_str()
                )
            });
            part(title, tests.collect());
        }
        part(
            "Files without a link to a requirement, whose effect is unknown",
            self.untraced_files.clone(),
        );
        if let Some(joint) = self.joint_changes.as_ref().map(JointChanges::lines)
            && !joint.is_empty()
        {
            lines.extend(joint);
            lines.push(String::new());
        }
        if self.changed.is_empty() {
            lines.push("No requirement is linked to this change.".to_string());
        }
        lines.push(
            "This is advice from the links; `specknit trace` and the tests give the verdict."
                .to_string(),
        );
        lines.join("\n")
    }
}
