//! What `specknit gate` demands of each requirement, beyond what always counts.
//!
//! A [`Rule`] says that something has to be there, such as a test. A policy
//! has a strength for each rule. `config` reads and combines the settings, and
//! `gate` holds the project against the result.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The effective rules of one profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Policy {
    pub level: Level,
    /// The setting that the level comes from, or `default`.
    pub origin: String,
    pub rules: BTreeMap<Rule, Effective>,
    pub exemptions: Vec<Exemption>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    #[default]
    Basic,
    Standard,
    Strict,
}

/// Named like its key in `specknit.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[expect(clippy::enum_variant_names, reason = "the keys are the interface")]
pub enum Rule {
    RequirePassingTests,
    RequireRevisionOnChange,
    RequireRemovalRecord,
    RequireApprovedPolicy,
    RequireScenarios,
    RequireEdges,
    RequireCurrentReview,
    RequireResolvedDependencies,
    RequireExecutionEvidence,
    RequireReviewOnJointChange,
    RequireExemptionReason,
}

/// What it means if something is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    Off,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Effective {
    pub strength: Strength,
    /// The setting that it comes from, or `default`.
    pub origin: String,
}

/// One rule does not count for one requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Exemption {
    pub requirement: String,
    pub check: Exempt,
    pub reason: Option<String>,
    /// In `specknit.toml`.
    #[serde(skip)]
    pub line: usize,
}

/// The rules that can be lifted, by the name of what they are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exempt {
    Tests,
    Scenarios,
    Edges,
    Review,
    Dependencies,
    Execution,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Standard => "standard",
            Self::Strict => "strict",
        }
    }
}

impl Strength {
    /// As in `specknit.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "false",
            Self::Warning => "\"warning\"",
            Self::Error => "true",
        }
    }
}

impl Rule {
    pub const ALL: [Self; 11] = [
        Self::RequirePassingTests,
        Self::RequireRevisionOnChange,
        Self::RequireRemovalRecord,
        Self::RequireApprovedPolicy,
        Self::RequireScenarios,
        Self::RequireEdges,
        Self::RequireCurrentReview,
        Self::RequireResolvedDependencies,
        Self::RequireExecutionEvidence,
        Self::RequireReviewOnJointChange,
        Self::RequireExemptionReason,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::RequirePassingTests => "require_passing_tests",
            Self::RequireRevisionOnChange => "require_revision_on_change",
            Self::RequireRemovalRecord => "require_removal_record",
            Self::RequireApprovedPolicy => "require_approved_policy",
            Self::RequireScenarios => "require_scenarios",
            Self::RequireEdges => "require_edges",
            Self::RequireCurrentReview => "require_current_review",
            Self::RequireResolvedDependencies => "require_resolved_dependencies",
            Self::RequireExecutionEvidence => "require_execution_evidence",
            Self::RequireReviewOnJointChange => "require_review_on_joint_change",
            Self::RequireExemptionReason => "require_exemption_reason",
        }
    }

    // [impl:policy/fr-001#5]
    /// The table of the policies.
    pub fn strength(self, level: Level) -> Strength {
        use Strength::{Error, Off, Warning};
        let [basic, standard, strict] = match self {
            Self::RequirePassingTests | Self::RequireScenarios => [Off, Error, Error],
            Self::RequireEdges | Self::RequireCurrentReview => [Off, Off, Error],
            Self::RequireRevisionOnChange => [Warning, Error, Error],
            Self::RequireRemovalRecord => [Error, Error, Error],
            Self::RequireApprovedPolicy => [Off, Warning, Error],
            Self::RequireResolvedDependencies => [Warning, Warning, Error],
            Self::RequireExecutionEvidence | Self::RequireReviewOnJointChange => [Off, Off, Off],
            Self::RequireExemptionReason => [Warning, Error, Error],
        };
        match level {
            Level::Basic => basic,
            Level::Standard => standard,
            Level::Strict => strict,
        }
    }
}

impl Exempt {
    pub const ALL: [Self; 6] = [
        Self::Tests,
        Self::Scenarios,
        Self::Edges,
        Self::Review,
        Self::Dependencies,
        Self::Execution,
    ];

    pub fn rule(self) -> Rule {
        match self {
            Self::Tests => Rule::RequirePassingTests,
            Self::Scenarios => Rule::RequireScenarios,
            Self::Edges => Rule::RequireEdges,
            Self::Review => Rule::RequireCurrentReview,
            Self::Dependencies => Rule::RequireResolvedDependencies,
            Self::Execution => Rule::RequireExecutionEvidence,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tests => "tests",
            Self::Scenarios => "scenarios",
            Self::Edges => "edges",
            Self::Review => "review",
            Self::Dependencies => "dependencies",
            Self::Execution => "execution",
        }
    }
}

impl Exemption {
    /// Whether it is for the requirement with this ID.
    pub fn is_for(&self, id: &str) -> bool {
        let key = id.split_once('#').map_or(id, |(key, _)| key);
        self.requirement == id || self.requirement == key
    }
}

impl Policy {
    pub fn strength(&self, rule: Rule) -> Strength {
        let rule = self.rules.get(&rule);
        rule.map_or(Strength::Off, |rule| rule.strength)
    }

    /// Whether the project asked for a rule, by its name or with a level above
    /// `basic`, which every project has.
    pub fn is_chosen(&self, rule: Rule) -> bool {
        let is_named = |rule: &Effective| rule.origin != self.origin;
        self.level > Level::Basic || self.rules.get(&rule).is_some_and(is_named)
    }

    /// The level, and whether single rules differ from it.
    pub fn name(&self) -> String {
        let differs = |rule: &Rule| self.strength(*rule) != rule.strength(self.level);
        let changed = Rule::ALL.into_iter().filter(differs);
        let changed: Vec<String> = changed
            .map(|rule| format!("{} = {}", rule.as_str(), self.strength(rule).as_str()))
            .collect();
        match changed.is_empty() {
            true => self.level.as_str().to_string(),
            false => format!("{} with {}", self.level.as_str(), changed.join(", ")),
        }
    }
}
