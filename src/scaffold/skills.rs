//! Agent skills embedded in the binary from `assets/skills/`.
//!
//! The rule for templates applies here too: no valid ID on a line of its own,
//! because flashtrace scans `.claude/` as well.

use super::setup::Tier;
use crate::error::{Error, Result};

/// A file to install, relative to the project root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillFile {
    /// e.g. `.claude/skills/specknit-specify/SKILL.md`
    pub path: &'static str,
    pub content: &'static str,
    pub tier: Tier,
}

/// A coding agent that skills can be installed for.
pub trait Agent: Sync {
    /// The `--agent` value.
    fn name(&self) -> &'static str;
    fn files(&self) -> &'static [SkillFile];
}

pub struct Claude;

macro_rules! claude_skills {
    ($($name:literal: $tier:ident),+ $(,)?) => {
        &[$(SkillFile {
            path: concat!(".claude/skills/specknit-", $name, "/SKILL.md"),
            content: include_str!(concat!("../../assets/skills/specknit-", $name, "/SKILL.md")),
            tier: Tier::$tier,
        }),+]
    };
}

// [impl:core/fr-025#1]
// [impl:core/fr-031#1]
// [impl:dependencies/fr-006#1]
// [impl:impact/fr-007#1]
// [impl:test-review/fr-001#1]
// [impl:edges/fr-001#1]
// [impl:untraced/fr-007#1]
// [impl:auto/fr-013#1]
// [impl:discover/fr-001#1]
// [impl:discover/fr-002#1]
// [impl:discover/fr-003#1]
// [impl:discover/fr-004#1]
// [impl:project-memory/fr-013#1]
// [impl:project-memory/fr-014#1]
// [impl:project-memory/fr-015#1]
// [impl:extract/fr-001#1]
// [impl:extract/fr-002#1]
// [impl:init-modes/fr-002#1]
// [impl:stale-claims/fr-009#1]
/// The core skills in workflow order, and then those for special occasions.
/// Each has the first mode that needs it.
const CLAUDE_SKILLS: &[SkillFile] = claude_skills![
    "constitution": Checked,
    "specify": Core,
    "edges": Everything,
    "clarify": Core,
    "plan": Core,
    "tasks": Core,
    "analyze": Checked,
    "implement": Core,
    "review-tests": Everything,
    "converge": Checked,
    "auto": Everything,
    "checklist": Checked,
    "discover": Core,
    "stack": Everything,
    "adr": Everything,
    "extract": Everything,
];

impl Agent for Claude {
    fn name(&self) -> &'static str {
        "claude"
    }

    fn files(&self) -> &'static [SkillFile] {
        CLAUDE_SKILLS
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
