//! A handoff before and after it is written, and how it is shown.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use super::{Document, Finding, LeftOut};
use crate::error::Outcome;
use crate::output::Report;

/// What would be handed over. For the analysis workspace only: the findings
/// have private names.
#[derive(Debug, Serialize)]
pub struct Handoff {
    /// Whether nothing stands in the way but the confirmation.
    pub ok: bool,
    pub documents: Vec<Document>,
    pub left_out: Vec<LeftOut>,
    pub findings: Vec<Finding>,
    /// What a person has to look at.
    pub hints: Vec<Finding>,
    pub notes: Vec<String>,
    /// By feature.
    pub requirements: BTreeMap<String, usize>,
    /// The baseline that it was compared with.
    pub baseline: Option<String>,
}

/// What was written.
#[derive(Debug, Serialize)]
pub struct Exported {
    pub directory: String,
    pub documents: Vec<String>,
    pub requirements: usize,
}

/// A directory with documents, judged by itself.
#[derive(Debug, Serialize)]
pub struct Checkup {
    /// Whether the documents can be implemented.
    pub ready: bool,
    /// Always `not evaluated`: that is for `trace`, `verify` and `gate`.
    pub implementation: &'static str,
    pub documents: Vec<String>,
    pub requirements: BTreeMap<String, usize>,
    pub findings: Vec<Finding>,
    pub hints: Vec<Finding>,
}

impl Finding {
    fn line_of_text(&self) -> String {
        let line = self.line.map_or(String::new(), |line| format!(":{line}"));
        format!("{}{line}: {}", self.file, self.message)
    }
}

fn list(title: &str, mark: &str, findings: &[Finding], text: &mut String) {
    if findings.is_empty() {
        return;
    }
    let _ = writeln!(text, "\n{title}");
    for finding in findings {
        let _ = writeln!(text, "  {mark} {}", finding.line_of_text());
    }
}

fn sorted(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort();
    findings.dedup();
    findings
}

impl Handoff {
    pub(super) fn new(
        documents: Vec<Document>,
        left_out: Vec<LeftOut>,
        findings: Vec<Finding>,
        hints: Vec<Finding>,
        notes: Vec<String>,
        requirements: BTreeMap<String, usize>,
        baseline: Option<String>,
    ) -> Self {
        let mut documents = documents;
        documents.sort_by(|a, b| a.path.cmp(&b.path));
        let findings = sorted(findings);
        Self {
            ok: findings.is_empty(),
            documents,
            left_out,
            findings,
            hints: sorted(hints),
            notes,
            requirements,
            baseline,
        }
    }

    // [impl:export/fr-008#1]
    /// Everything that a person confirms.
    pub fn for_review(&self) -> String {
        let mut text = String::new();
        for document in &self.documents {
            let _ = write!(text, "━━━ {}\n\n{}\n", document.path, document.text);
        }
        let _ = writeln!(text, "━━━ {}", self.summary());
        let _ = writeln!(text, "\nNot part of it");
        for left in &self.left_out {
            let _ = writeln!(text, "  - {}: {}", left.path, left.reason);
        }
        for note in &self.notes {
            let _ = writeln!(text, "  • {note}");
        }
        list("Look at these places", "?", &self.hints, &mut text);
        list("Findings", "✘", &self.findings, &mut text);
        text.trim_end().to_string()
    }

    fn summary(&self) -> String {
        let requirements: usize = self.requirements.values().sum();
        let (documents, features) = (self.documents.len(), self.requirements.len());
        let compared = match &self.baseline {
            Some(name) => format!(", compared with the baseline {name}"),
            None => String::new(),
        };
        format!(
            "{documents} documents with {requirements} requirements in {features} features{compared}"
        )
    }
}

impl Report for Handoff {
    fn text(&self) -> String {
        let end = match self.findings.len() {
            0 => "Nothing was written. `specknit export --spec-only --out <dir>` shows this again and asks for a confirmation."
                .to_string(),
            count => format!("{count} findings block the export. Nothing was written."),
        };
        format!("{}\n\n{end}", self.for_review())
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

impl Exported {
    pub(super) fn new(out: &Path, handoff: &Handoff) -> Self {
        let documents = handoff.documents.iter();
        Self {
            directory: out.display().to_string(),
            documents: documents.map(|document| document.path.clone()).collect(),
            requirements: handoff.requirements.values().sum(),
        }
    }
}

impl Report for Exported {
    fn text(&self) -> String {
        let (count, dir) = (self.requirements, &self.directory);
        format!(
            "exported {count} requirements to {dir}:\n  {}\n\
             Hand over this directory only. `specknit export check {dir}` checks it without this workspace. The \
             implementation starts separately, in a workspace without access to this one.",
            self.documents.join("\n  ")
        )
    }
}

impl Checkup {
    pub(super) fn new(
        documents: Vec<String>,
        findings: Vec<Finding>,
        hints: Vec<Finding>,
        requirements: BTreeMap<String, usize>,
    ) -> Self {
        let findings = sorted(findings);
        Self {
            ready: findings.is_empty(),
            implementation: "not evaluated",
            documents,
            requirements,
            findings,
            hints: sorted(hints),
        }
    }
}

impl Report for Checkup {
    fn text(&self) -> String {
        let mut text = String::new();
        for (feature, count) in &self.requirements {
            let _ = writeln!(text, "{feature}  {count} requirements");
        }
        list("Look at these places", "?", &self.hints, &mut text);
        list("Findings", "✘", &self.findings, &mut text);
        let state = match self.ready {
            true => "ready",
            false => "not ready",
        };
        let _ = write!(
            text,
            "\nDocuments: {state}\nImplementation: {}; that is for `specknit trace`, `verify` and `gate`",
            self.implementation
        );
        text.trim_start().to_string()
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ready)
    }
}
