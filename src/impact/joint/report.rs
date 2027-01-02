//! The findings about joint changes, and how they are shown.

use serde::Serialize;

use crate::git::Comparison;
use crate::trace::{Link, Requirement};

/// What changed together since a base.
#[derive(Debug, Clone, Default, Serialize)]
pub struct JointChanges {
    /// The revision as somebody named it.
    pub base: String,
    /// Why nobody could look. Then the list is empty and says nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
    pub findings: Vec<Finding>,
}

/// Something to look at. It is no defect.
#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub code: Code,
    pub reason: String,
    /// The commit that was compared with.
    pub base: String,
    /// `None` if it is about a document.
    pub requirement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    pub code_changes: Vec<Part>,
    pub test_changes: Vec<Part>,
    /// Why something is unknown, one line each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Whether the rule of the policy is about it.
    #[serde(skip)]
    pub needs_review: bool,
    /// Where the requirement is.
    #[serde(skip)]
    pub place: Option<(String, usize)>,
    /// The tag of the test in the base and now, if both have it.
    #[serde(skip)]
    pub tags: Option<[Link; 2]>,
}

/// These names stay the same. The pairs come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Code {
    #[serde(rename = "joint.changed")]
    Changed,
    #[serde(rename = "joint.text_changed")]
    TextChanged,
    #[serde(rename = "joint.tag_removed")]
    TagRemoved,
    #[serde(rename = "joint.scenario_removed")]
    ScenarioRemoved,
    #[serde(rename = "joint.unknown")]
    Unknown,
    #[serde(rename = "joint.new_revision")]
    NewRevision,
}

/// One thing that changed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Part {
    pub what: What,
    /// Of the tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub file: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The files from the test to this one, if there is one between.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub way: Vec<String>,
}

/// How exactly it is known what changed, the most exact first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// The declaration at the tag.
    Declaration,
    /// Something in the file, which need not be about the tag.
    File,
    /// A file that a binding names.
    Binding,
    /// Something that the test relies on.
    Input,
    /// The place is that in the base.
    RemovedTag,
    /// Likewise.
    RemovedScenario,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Changed => "joint.changed",
            Self::TextChanged => "joint.text_changed",
            Self::TagRemoved => "joint.tag_removed",
            Self::ScenarioRemoved => "joint.scenario_removed",
            Self::Unknown => "joint.unknown",
            Self::NewRevision => "joint.new_revision",
        }
    }
}

impl Part {
    pub(super) fn new(what: What, file: &str, line: usize) -> Self {
        Self {
            what,
            id: None,
            file: file.to_string(),
            line,
            message: None,
            way: Vec::new(),
        }
    }

    pub(super) fn with_id(self, id: &str) -> Self {
        Self {
            id: Some(id.to_string()),
            ..self
        }
    }

    pub(super) fn saying(self, message: &str) -> Self {
        Self {
            message: Some(message.to_string()),
            ..self
        }
    }

    pub(super) fn on(self, way: Vec<String>) -> Self {
        Self { way, ..self }
    }

    fn text(&self) -> String {
        let id = self.id.iter().map(|id| format!("{id}  "));
        let id: String = id.collect();
        let what = match self.what {
            What::Declaration => "the declaration changed",
            What::File => "something in the file changed",
            What::RemovedTag => "removed, the place is in the base",
            What::RemovedScenario => "the place is in the base",
            What::Binding | What::Input => "",
        };
        let facts = [what, self.message.as_deref().unwrap_or_default()];
        let facts: Vec<&str> = facts.into_iter().filter(|fact| !fact.is_empty()).collect();
        let mut text = format!("{id}{}:{}  {}", self.file, self.line, facts.join(", "));
        if !self.way.is_empty() {
            text += &format!(" ({})", self.way.join(" → "));
        }
        text
    }
}

impl Finding {
    pub(super) fn new(
        code: Code,
        requirement: Option<&Requirement>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            code,
            reason: reason.into(),
            base: String::new(),
            requirement: requirement.map(|item| item.id.clone()),
            test: None,
            scenario: None,
            code_changes: Vec::new(),
            test_changes: Vec::new(),
            notes: Vec::new(),
            needs_review: false,
            place: requirement.map(|item| (item.file.clone(), item.line)),
            tags: None,
        }
    }

    /// How exactly both changes are known, the best first.
    fn precision(&self) -> [Option<What>; 2] {
        let best = |parts: &[Part]| parts.iter().map(|part| part.what).min();
        [best(&self.code_changes), best(&self.test_changes)]
    }

    /// What changed, and what to ask.
    pub fn details(&self) -> Vec<String> {
        let parts = self.code_changes.iter().chain(&self.test_changes);
        let mut lines: Vec<String> = parts.map(Part::text).collect();
        lines.extend(self.notes.iter().cloned());
        lines.extend(match self.code {
            Code::Changed | Code::TextChanged | Code::NewRevision => {
                Some("Does the test still check what the requirement says?".to_string())
            }
            Code::Unknown | Code::TagRemoved | Code::ScenarioRemoved => None,
        });
        lines
    }
}

impl JointChanges {
    // [impl:joint-change/fr-006#1]
    pub(super) fn new(comparison: &Comparison, mut findings: Vec<Finding>) -> Self {
        for finding in &mut findings {
            finding.base.clone_from(&comparison.merge_base);
        }
        findings.sort_by_cached_key(|finding| {
            (
                finding.code,
                finding.precision(),
                finding.place.clone(),
                finding.test.clone(),
                finding.scenario.clone(),
            )
        });
        Self {
            base: comparison.base.clone(),
            unknown: None,
            findings,
        }
    }

    pub fn unknown(base: &str, reason: String) -> Self {
        Self {
            base: base.to_string(),
            unknown: Some(reason),
            findings: Vec::new(),
        }
    }

    /// For the text of a report. Nothing if nothing was found.
    pub fn lines(&self) -> Vec<String> {
        if let Some(reason) = &self.unknown {
            return vec![format!(
                "It is unknown whether code and tests changed together: {reason}"
            )];
        }
        if self.findings.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![format!("Code and tests that changed since {}", self.base)];
        for finding in &self.findings {
            let id = finding.requirement.iter().map(|id| format!("{id}: "));
            let id: String = id.collect();
            let code = finding.code.as_str();
            lines.push(format!("  {id}{}  ({code})", finding.reason));
            let details = finding.details().into_iter();
            lines.extend(details.map(|line| format!("      {line}")));
        }
        lines
    }
}
