//! What the check of the approvals found, and how it is shown.

use serde::Serialize;

use crate::publish;

/// Paths start at the root of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub ok: bool,
    /// Whether the project or its trusted base has a policy.
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trusted_base: Option<String>,
    pub approved: Vec<Approved>,
    pub problems: Vec<Problem>,
    /// Patterns of the working tree that match no file.
    pub unused_patterns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Approved {
    pub path: String,
    pub signer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Problem {
    pub path: String,
    pub reason: String,
}

impl Problem {
    pub fn new(path: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            reason: reason.into(),
        }
    }

    pub fn line(&self) -> String {
        format!("{}: {}", self.path, self.reason)
    }

    /// For the run summary.
    pub fn entry(&self) -> String {
        format!(
            "{} is not approved: {}",
            publish::place(&self.path, None),
            publish::prose(&self.reason)
        )
    }
}

impl Report {
    /// How many files are approved, and by which policy.
    pub fn summary(&self) -> String {
        if !self.enabled {
            return "not enabled".to_string();
        }
        let base = self.trusted_base.as_ref();
        let base = base.map_or(String::new(), |base| format!(", checked against {base}"));
        format!("{} approved{base}", self.approved.len())
    }
}

/// What `specknit approve` wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Approvals {
    pub signer: String,
    pub approved: Vec<ApprovedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApprovedFile {
    pub path: String,
    pub signature: String,
}

impl crate::output::Report for Approvals {
    fn text(&self) -> String {
        let files = self.approved.iter();
        let mut lines: Vec<_> = files
            .map(|file| format!("approved {} as {}", file.path, self.signer))
            .collect();
        lines.push("Commit each file together with its signature.".to_string());
        lines.join("\n")
    }
}
