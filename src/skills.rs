//! Agent skills embedded in the binary from `assets/skills/`.
//!
//! The rule for templates applies here too: no valid ID on a line of its own,
//! because flashtrace scans `.claude/` as well.

use crate::error::{Error, Result};

/// A file to install, relative to the project root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillFile {
    /// e.g. `.claude/skills/specknit-specify/SKILL.md`
    pub path: &'static str,
    pub content: &'static str,
}

/// A coding agent that skills can be installed for.
pub trait Agent: Sync {
    /// The `--agent` value.
    fn name(&self) -> &'static str;
    fn files(&self) -> &'static [SkillFile];
}

pub struct Claude;

impl Agent for Claude {
    fn name(&self) -> &'static str {
        "claude"
    }

    fn files(&self) -> &'static [SkillFile] {
        &[]
    }
}

const AGENTS: &[&dyn Agent] = &[&Claude];

/// The agent called `name`.
pub fn agent(name: &str) -> Result<&'static dyn Agent> {
    AGENTS
        .iter()
        .copied()
        .find(|agent| agent.name() == name)
        .ok_or_else(|| {
            let known: Vec<&str> = AGENTS.iter().map(|agent| agent.name()).collect();
            Error::usage(format!(
                "unknown agent \"{name}\" (supported: {})",
                known.join(", ")
            ))
        })
}
