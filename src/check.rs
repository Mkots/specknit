//! `specknit check`: required tools and project health.

use serde::Serialize;

use crate::error::{Error, Outcome, Result};
use crate::output::Report;
use crate::project::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    /// A failed optional check does not fail the command.
    pub required: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    pub ok: bool,
    pub checks: Vec<Check>,
}

impl Report for CheckReport {
    fn text(&self) -> String {
        let mut lines: Vec<String> = self
            .checks
            .iter()
            .map(|check| {
                let mark = match (check.ok, check.required) {
                    (true, _) => "ok",
                    (false, true) => "FAIL",
                    (false, false) => "warn",
                };
                format!("{mark:<5} {}: {}", check.name, check.detail)
            })
            .collect();
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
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

pub fn check(_project: &Project) -> Result<CheckReport> {
    Err(Error::NotImplemented("specknit check"))
}
