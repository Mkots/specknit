//! `specknit lint`: what flashtrace skips silently.

use serde::Serialize;

use crate::error::{Error, Outcome, Result};
use crate::output::Report;
use crate::project::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// Stable kebab-case rule name, e.g. `malformed-id`.
    pub rule: &'static str,
    /// Path relative to the project root, with `/` separators.
    pub file: String,
    /// 1-based.
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LintReport {
    pub ok: bool,
    pub findings: Vec<Finding>,
}

impl Report for LintReport {
    fn text(&self) -> String {
        let mut lines: Vec<String> = self
            .findings
            .iter()
            .map(|f| format!("{}:{}: {} [{}]", f.file, f.line, f.message, f.rule))
            .collect();
        lines.push(match self.findings.len() {
            0 => "ok".to_string(),
            count => format!("not ok: {count} finding(s)"),
        });
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        if self.ok {
            Outcome::Clean
        } else {
            Outcome::Defects
        }
    }
}

pub fn lint(_project: &Project) -> Result<LintReport> {
    Err(Error::NotImplemented("specknit lint"))
}
