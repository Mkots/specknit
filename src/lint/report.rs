//! What the linter found, and how it is shown.

use serde::{Deserialize, Serialize};

use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::Outcome;
use crate::output::Report;
use crate::project::Project;
use crate::publish::{self, Publish};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    MalformedId,
    MisplacedId,
    MalformedKeyword,
    EmptyKeyword,
    MalformedForward,
    MissingId,
    MissingNeeds,
    SampleId,
    WrongGroup,
    GroupCollision,
    InvalidGroup,
    DecisionNumber,
    DecisionStatus,
    Replacement,
    BrokenLink,
    StackTable,
    BrokenBinding,
    DeadPattern,
    BrokenChange,
    ReusedId,
    UnknownHistory,
}

impl Rule {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MalformedId => "malformed-id",
            Self::MisplacedId => "misplaced-id",
            Self::MalformedKeyword => "malformed-keyword",
            Self::EmptyKeyword => "empty-keyword",
            Self::MalformedForward => "malformed-forward",
            Self::MissingId => "missing-id",
            Self::MissingNeeds => "missing-needs",
            Self::SampleId => "sample-id",
            Self::WrongGroup => "wrong-group",
            Self::GroupCollision => "group-collision",
            Self::InvalidGroup => "invalid-group",
            Self::DecisionNumber => "decision-number",
            Self::DecisionStatus => "decision-status",
            Self::Replacement => "replacement",
            Self::BrokenLink => "broken-link",
            Self::StackTable => "stack-table",
            Self::BrokenBinding => "broken-binding",
            Self::DeadPattern => "dead-pattern",
            Self::BrokenChange => "broken-change",
            Self::ReusedId => "reused-id",
            Self::UnknownHistory => "unknown-history",
        }
    }
}

/// How serious a finding is. The project decides whether warnings make the
/// lint fail, see [`crate::config`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub rule: Rule,
    pub severity: Severity,
    /// Relative to the project root, with `/` separators.
    pub file: String,
    /// 1-based; `None` when the finding is about a directory.
    pub line: Option<usize>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ownership: Option<Ownership>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LintReport {
    /// No finding is serious enough to fail.
    pub ok: bool,
    pub findings: Vec<Finding>,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codeowners: Option<codeowners::Source>,
}

impl Report for LintReport {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        let mut errors = 0;
        for finding in &self.findings {
            let line = finding
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            let severity = match finding.severity {
                Severity::Error => {
                    errors += 1;
                    "error"
                }
                Severity::Warning => "warning",
            };
            lines.push(format!(
                "{}{line}: {severity}: {} [{}]",
                finding.file,
                finding.message,
                finding.rule.as_str()
            ));
        }
        let warnings = self.findings.len() - errors;
        let verdict = if self.ok { "ok" } else { "not ok" };
        lines.push(if self.findings.is_empty() {
            verdict.to_string()
        } else {
            format!("{verdict}: {errors} error(s), {warnings} warning(s)")
        });
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

impl Publish for LintReport {
    const COMMAND: &'static str = "lint";
    const TEMPLATE: &'static str = include_str!("../../assets/reports/lint.html");

    fn outcome(&self) -> Outcome {
        Report::outcome(self)
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let errors = self.of(Severity::Error).count();
        vec![
            ("errors", errors),
            ("warnings", self.findings.len() - errors),
        ]
    }

    fn entries(&self) -> Vec<String> {
        self.of(Severity::Error)
            .chain(self.of(Severity::Warning))
            .map(|finding| {
                let severity = match finding.severity {
                    Severity::Error => "",
                    Severity::Warning => "warning: ",
                };
                format!(
                    "{} {severity}{} ({})",
                    publish::place(&finding.file, finding.line),
                    publish::prose(&finding.message),
                    publish::code(finding.rule.as_str())
                )
            })
            .collect()
    }
}

impl LintReport {
    // [impl:config/fr-004#1]
    /// The verdict on `findings`: those of the severity `fail_on` or worse
    /// count.
    pub(super) fn new(findings: Vec<Finding>, fail_on: Severity) -> Self {
        let ok = match fail_on {
            Severity::Error => findings.iter().all(|f| f.severity != Severity::Error),
            Severity::Warning => findings.is_empty(),
        };
        Self {
            ok,
            findings,
            codeowners: None,
        }
    }

    // [impl:codeowners/fr-008#1]
    /// Add the owners of each finding.
    pub fn with_owners(mut self, project: &Project, owners: Option<&Codeowners>) -> Self {
        for finding in &mut self.findings {
            // a feature directory belongs to the owners of its spec
            let spec = finding.line.is_none().then_some("/spec.md");
            let file = format!("{}{}", finding.file, spec.unwrap_or_default());
            finding.ownership = owners.and_then(|owners| owners.of(project.root(), &file));
        }
        self.codeowners = owners.map(|owners| owners.source.clone());
        self
    }

    fn of(&self, severity: Severity) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(move |f| f.severity == severity)
    }
}
