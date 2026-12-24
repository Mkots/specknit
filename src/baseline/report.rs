//! A new baseline and the comparison with one, and how they are shown.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::error::Outcome;
use crate::output::Report;
use crate::scenarios::NamedRequirement;

#[derive(Debug, Serialize)]
pub struct Created {
    pub name: String,
    pub file: String,
    /// The table for decisions.
    pub decisions: String,
    pub requirements: usize,
    pub documents: Vec<String>,
    pub notes: Vec<String>,
}

impl Report for Created {
    fn text(&self) -> String {
        let (name, count, documents) = (&self.name, self.requirements, self.documents.len());
        let mut lines = vec![format!(
            "created the baseline {name} with {count} requirements in {documents} documents: {}",
            self.file
        )];
        lines.extend(self.notes.iter().map(|note| format!("• {note}")));
        lines.push(format!(
            "Now change specs/ for the target. Write removals, renames and splits into {}, and compare with `specknit baseline diff {name}`.",
            self.decisions
        ));
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    Preserved,
    Modified,
    Added,
    /// On purpose, with a reason.
    Removed,
    /// Nobody decided that it goes.
    Missing,
}

impl Class {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preserved => "preserved",
            Self::Modified => "modified",
            Self::Added => "added",
            Self::Removed => "intentionally removed",
            Self::Missing => "missing without a decision",
        }
    }
}

/// A requirement on both sides.
#[derive(Debug, Clone, Serialize)]
pub struct Compared {
    pub class: Class,
    /// Its place is in the baseline.
    pub before: Option<NamedRequirement>,
    /// Several if it was split.
    pub after: Vec<NamedRequirement>,
    /// The text changed without the revision.
    pub same_revision: bool,
    pub reason: String,
    pub decided_by: String,
    #[serde(skip)]
    pub absence: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LostScenario {
    pub requirement: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct BaselineDiff {
    /// Whether every difference is explained.
    pub ok: bool,
    pub baseline: String,
    pub decisions: String,
    pub requirements: Vec<Compared>,
    pub lost_scenarios: Vec<LostScenario>,
    /// Decisions that do not fit.
    pub problems: Vec<String>,
    pub summary: BTreeMap<Class, usize>,
}

impl Compared {
    pub(crate) fn line(&self) -> String {
        let after: Vec<&str> = self.after.iter().map(|new| new.id.as_str()).collect();
        let after = after.join(", ");
        let ids = match &self.before {
            Some(before) if after.is_empty() || after == before.id => before.id.clone(),
            Some(before) => format!("{} → {after}", before.id),
            None => after,
        };
        let title = self.after.first().or(self.before.as_ref());
        let title = title.and_then(|item| item.title.as_deref());
        format!("{ids}  {}", title.unwrap_or_default())
    }
}

impl BaselineDiff {
    pub(super) fn new(
        baseline: &str,
        decisions: String,
        requirements: Vec<Compared>,
        lost_scenarios: Vec<LostScenario>,
        problems: Vec<String>,
    ) -> Self {
        let mut summary = BTreeMap::new();
        for item in &requirements {
            *summary.entry(item.class).or_default() += 1;
        }
        Self {
            ok: problems.is_empty()
                && lost_scenarios.is_empty()
                && !summary.contains_key(&Class::Missing),
            baseline: baseline.to_string(),
            decisions,
            requirements,
            lost_scenarios,
            problems,
            summary,
        }
    }

    /// What nobody has explained.
    pub fn unexplained(&self) -> Vec<String> {
        let missing = self.requirements.iter();
        let missing = missing.filter(|item| item.class == Class::Missing);
        let missing = missing.map(|item| format!("{} is missing without a decision", item.line()));
        let lost = self.lost_scenarios.iter();
        let lost = lost.map(|s| {
            let (id, name) = (&s.requirement, &s.name);
            format!("the scenario \"{name}\" of {id} is missing without a decision")
        });
        missing
            .chain(lost)
            .chain(self.problems.iter().cloned())
            .collect()
    }
}

impl Report for BaselineDiff {
    fn text(&self) -> String {
        let mut lines = vec![format!(
            "specs/ compared with the baseline {}",
            self.baseline
        )];
        let classes = [
            Class::Preserved,
            Class::Modified,
            Class::Added,
            Class::Removed,
        ];
        for class in classes {
            let mut items = self
                .requirements
                .iter()
                .filter(|i| i.class == class)
                .peekable();
            if items.peek().is_none() {
                continue;
            }
            lines.push(format!("\n{}", class.as_str()));
            for item in items {
                lines.push(format!("  {}", item.line()));
                if !item.reason.is_empty() {
                    let by = match item.decided_by.as_str() {
                        "" => String::new(),
                        by => format!(" ({by})"),
                    };
                    lines.push(format!("      reason: {}{by}", item.reason));
                }
                // [impl:baseline/fr-007#1]
                if item.same_revision {
                    lines.push(
                        "      • the text changed at the same revision; raise it if the meaning changed"
                            .to_string(),
                    );
                }
            }
        }
        let unexplained = self.unexplained();
        if !unexplained.is_empty() {
            lines.push("\nunexplained".to_string());
            lines.extend(unexplained.iter().map(|text| format!("  ✘ {text}")));
            lines.push(format!(
                "\nRestore what was lost, or write the decision into {}. Until then `specknit export` refuses.",
                self.decisions
            ));
        }
        let counts = self.summary.iter();
        let counts = counts.map(|(class, count)| format!("{count} {}", class.as_str()));
        lines.push(format!("\n{}", counts.collect::<Vec<_>>().join(", ")));
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
