//! What the tests executed, and how it is shown.

use std::path::PathBuf;

use serde::Serialize;

use super::percent::Percent;
use crate::runners::Status;
use crate::verify::TestReport;

#[derive(Debug, Serialize)]
pub struct Execution {
    /// Whether the minimum is met, if there is one.
    pub ok: bool,
    /// The directory that was read.
    pub evidence: PathBuf,
    pub min_hit_percent: Option<Percent>,
    pub summary: Summary,
    pub pairs: Vec<Pair>,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub pairs: usize,
    pub hits: usize,
    pub misses: usize,
    pub unknown: usize,
    /// `None` without pairs. For reading, the comparison is exact.
    pub hit_percent: Option<f64>,
}

/// A test and a requirement that it is linked to.
#[derive(Debug, Serialize)]
pub struct Pair {
    pub requirement: String,
    /// The tag that links them.
    pub tag: String,
    /// The test binary. Like the name, `None` if no test belongs to the tag.
    pub suite: Option<String>,
    pub name: Option<String>,
    pub status: Option<Status>,
    pub result: Hit,
    /// Why nothing is known about the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub targets: Vec<Target>,
}

/// Code that is linked to the requirement.
#[derive(Debug, Clone, Serialize)]
pub struct Target {
    pub id: String,
    /// Relative to the working directory, like the files of the tags.
    pub file: String,
    /// Where the tag is.
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    pub result: Hit,
    /// Why it cannot be measured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[expect(clippy::enum_variant_names, reason = "a hit is a hit")]
pub enum Hit {
    Hit,
    Miss,
    Unknown,
}

impl Hit {
    fn as_str(self) -> &'static str {
        match self {
            Self::Hit => "hit",
            Self::Miss => "miss",
            Self::Unknown => "unknown",
        }
    }
}

impl Execution {
    // [impl:execution/fr-006-share#1]
    pub(super) fn new(
        evidence: PathBuf,
        min_hit_percent: Option<Percent>,
        pairs: Vec<Pair>,
    ) -> Self {
        let count = |hit: Hit| pairs.iter().filter(|pair| pair.result == hit).count();
        let (hits, total) = (count(Hit::Hit), pairs.len());
        Self {
            ok: min_hit_percent.is_none_or(|minimum| minimum.is_met(hits, total)),
            evidence,
            min_hit_percent,
            summary: Summary {
                pairs: total,
                hits,
                misses: count(Hit::Miss),
                unknown: count(Hit::Unknown),
                hit_percent: (total > 0).then(|| hits as f64 * 100.0 / total as f64),
            },
            pairs,
        }
    }

    /// The counts and the share, in one line.
    pub fn share(&self) -> String {
        let Summary {
            pairs,
            hits,
            misses,
            unknown,
            hit_percent,
        } = &self.summary;
        let percent = match hit_percent {
            Some(percent) => format!("{percent:.1}%"),
            None => "N/A".to_string(),
        };
        let minimum = self.min_hit_percent.map_or(String::new(), |minimum| {
            let verdict = if self.ok { "met" } else { "not met" };
            format!(", minimum {minimum}% {verdict}")
        });
        format!("{hits} hit, {misses} miss, {unknown} unknown of {pairs}: {percent}{minimum}")
    }

    // [impl:execution/fr-005#1]
    /// Every pair with its targets.
    pub fn lines(&self) -> Vec<String> {
        if self.pairs.is_empty() {
            return Vec::new();
        }
        let mut lines = vec!["Execution evidence".to_string()];
        for pair in &self.pairs {
            lines.push(pair.line());
            lines.extend(pair.targets.iter().map(Target::line));
        }
        lines.push(String::new());
        lines
    }
}

fn because(reason: Option<&String>) -> String {
    reason.map_or(String::new(), |reason| format!(": {reason}"))
}

impl Pair {
    fn line(&self) -> String {
        let requirement = self.requirement.split_once(':');
        let requirement = requirement.map_or(self.requirement.as_str(), |(_, id)| id);
        let test = match (&self.suite, &self.name) {
            (Some(suite), Some(name)) => format!("{suite} {name}"),
            _ => self.tag.clone(),
        };
        let status = self.status.map(TestReport::describe);
        let status = status.map_or(String::new(), |status| format!("   {status}"));
        format!(
            "{requirement}   {test}{status}   {}{}",
            self.result.as_str(),
            because(self.reason.as_ref())
        )
    }
}

impl Target {
    fn line(&self) -> String {
        let function = self.function.as_ref();
        format!(
            "  {:<7}   {}:{}{}{}",
            self.result.as_str(),
            self.file,
            self.line,
            function.map_or(String::new(), |function| format!("   {function}")),
            because(self.reason.as_ref())
        )
    }
}
