//! The key `policy`: a name or a table, and how those of a profile and of the
//! whole project combine.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use toml::Spanned;

use super::Profile;
use super::file::ConfigFile;
use crate::error::{Error, Result};
use crate::policy::{Effective, Exempt, Exemption, Level, Policy, Rule, Strength};

/// As written, shared or in a profile.
#[derive(Debug, Default)]
pub struct PolicyLayer(Table);

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Table {
    level: Option<Level>,
    require_passing_tests: Option<Demand>,
    require_revision_on_change: Option<Demand>,
    require_removal_record: Option<Demand>,
    require_approved_policy: Option<Demand>,
    require_scenarios: Option<Demand>,
    require_edges: Option<Demand>,
    require_current_review: Option<Demand>,
    require_resolved_dependencies: Option<Demand>,
    require_execution_evidence: Option<Demand>,
    require_review_on_joint_change: Option<Demand>,
    require_exemption_reason: Option<Demand>,
    /// Only in the shared one.
    exemptions: Vec<ExemptionEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExemptionEntry {
    requirement: Spanned<String>,
    check: Exempt,
    reason: Option<String>,
}

/// `true`, `false` or `"warning"`.
#[derive(Debug, Clone, Copy)]
struct Demand(Strength);

impl<'de> Deserialize<'de> for Demand {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct Words;
        impl Visitor<'_> for Words {
            type Value = Demand;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("`true`, `false` or `\"warning\"`")
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> std::result::Result<Demand, E> {
                let strength = if value {
                    Strength::Error
                } else {
                    Strength::Off
                };
                Ok(Demand(strength))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<Demand, E> {
                match value {
                    "warning" => Ok(Demand(Strength::Warning)),
                    _ => Err(E::invalid_value(de::Unexpected::Str(value), &self)),
                }
            }
        }
        deserializer.deserialize_any(Words)
    }
}

/// Either only the name of the level, or a table.
impl<'de> Deserialize<'de> for PolicyLayer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct NameOrTable;
        impl<'de> Visitor<'de> for NameOrTable {
            type Value = Table;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("the name of a policy or a table")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<Table, E> {
                let level = Level::deserialize(de::value::StrDeserializer::new(value))?;
                Ok(Table {
                    level: Some(level),
                    ..Table::default()
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> std::result::Result<Table, A::Error> {
                Table::deserialize(MapAccessDeserializer::new(map))
            }
        }
        deserializer.deserialize_any(NameOrTable).map(Self)
    }
}

impl Table {
    fn demand(&self, rule: Rule) -> Option<Strength> {
        let demand = match rule {
            Rule::RequirePassingTests => self.require_passing_tests,
            Rule::RequireRevisionOnChange => self.require_revision_on_change,
            Rule::RequireRemovalRecord => self.require_removal_record,
            Rule::RequireApprovedPolicy => self.require_approved_policy,
            Rule::RequireScenarios => self.require_scenarios,
            Rule::RequireEdges => self.require_edges,
            Rule::RequireCurrentReview => self.require_current_review,
            Rule::RequireResolvedDependencies => self.require_resolved_dependencies,
            Rule::RequireExecutionEvidence => self.require_execution_evidence,
            Rule::RequireReviewOnJointChange => self.require_review_on_joint_change,
            Rule::RequireExemptionReason => self.require_exemption_reason,
        };
        demand.map(|demand| demand.0)
    }
}

// [impl:policy/fr-002#1]
/// The first of `layers`, each with its name in the file, that says something
/// about a rule decides, or else the level.
fn combine(layers: &[(&str, &Table)]) -> Policy {
    let named = layers.iter();
    let named = named.filter_map(|(name, layer)| Some((layer.level?, (*name).to_string())));
    let first = { named }.next();
    // [impl:policy/fr-010#2]
    let (level, origin) = first.unwrap_or((Level::Basic, "default".to_string()));
    let rules = Rule::ALL.map(|rule| {
        let mut own = layers.iter().filter_map(|(name, layer)| {
            let origin = format!("{name}.{}", rule.as_str());
            Some((layer.demand(rule)?, origin))
        });
        let (strength, origin) = own
            .next()
            .unwrap_or_else(|| (rule.strength(level), origin.clone()));
        (rule, Effective { strength, origin })
    });
    Policy {
        level,
        origin,
        rules: rules.into(),
        exemptions: Vec::new(),
    }
}

fn of_profile(file: &ConfigFile, profile: Profile) -> Policy {
    let name = format!("profiles.{}.policy", profile.as_str());
    combine(&[
        (&name, &file.profiles.of(profile).policy.0),
        ("policy", &file.policy.0),
    ])
}

/// `text` is that of the file, for the lines of the exemptions.
pub fn resolve(file: &ConfigFile, profile: Profile, text: &str) -> Policy {
    let mut policy = of_profile(file, profile);
    let exemptions = file.policy.0.exemptions.iter().map(|entry| {
        let reason = entry.reason.as_deref().map(str::trim);
        Exemption {
            requirement: entry.requirement.get_ref().clone(),
            check: entry.check,
            reason: reason
                .filter(|reason| !reason.is_empty())
                .map(str::to_string),
            line: text[..entry.requirement.span().start].matches('\n').count() + 1,
        }
    });
    policy.exemptions = exemptions.collect();
    policy
}

// [impl:policy/fr-003#1]
/// Refuse a profile that demands less than the project does, and an older
/// setting that contradicts the policy.
pub fn check(path: &Path, file: &ConfigFile) -> Result<()> {
    let refused = |message: String| Err(Error::usage(format!("{}: {message}", path.display())));
    let shared: BTreeMap<Rule, Effective> = combine(&[("policy", &file.policy.0)]).rules;
    for profile in [Profile::Local, Profile::Ci] {
        if !file.profiles.of(profile).policy.0.exemptions.is_empty() {
            return refused(format!(
                "profiles.{}.policy has exemptions, which are the same in both profiles; move them \
                 to [[policy.exemptions]]",
                profile.as_str()
            ));
        }
        let policy = of_profile(file, profile);
        for (rule, Effective { strength, origin }) in &policy.rules {
            let least = &shared[rule];
            if *strength < least.strength {
                return refused(format!(
                    "{origin} is weaker than the policy of the project: it makes {rule} {}, and \
                     {} makes it {}; a profile can only demand more",
                    strength.as_str(),
                    least.origin,
                    least.strength.as_str(),
                    rule = rule.as_str(),
                ));
            }
        }
        let layer = &file.profiles.of(profile).gate;
        let gate = &file.gate;
        for (name, value, rule) in [
            (
                "gate.require_scenarios",
                layer.require_scenarios.or(gate.require_scenarios),
                Rule::RequireScenarios,
            ),
            (
                "gate.require_edges",
                layer.require_edges.or(gate.require_edges),
                Rule::RequireEdges,
            ),
            (
                "scenarios.require_current_review",
                file.scenarios.require_current_review,
                Rule::RequireCurrentReview,
            ),
        ] {
            if value == Some(false) && policy.strength(rule) == Strength::Error {
                return refused(format!(
                    "{name} is `false`, and {} demands the same check in the profile {}; remove \
                     the older setting",
                    policy.rules[&rule].origin,
                    profile.as_str(),
                ));
            }
        }
    }
    Ok(())
}
