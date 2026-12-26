//! Tests that passed only when they were repeated, and what to make of them.

use serde::{Deserialize, Serialize};

use super::execution::Percent;
use super::source::Source;
use crate::runners::Status;

/// `[verify.retries]`
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Retries {
    pub policy: RetryPolicy,
    /// Set for a threshold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_flaky_percent: Option<Percent>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RetryPolicy {
    /// They count as passed.
    #[default]
    Allow,
    /// They verify nothing.
    Fail,
    /// They count as passed as long as there are few of them.
    Threshold,
}

impl RetryPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Fail => "fail",
            Self::Threshold => "threshold",
        }
    }
}

/// How many tests of all reports were flaky.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flakiness {
    pub ok: bool,
    #[serde(flatten)]
    pub retries: Retries,
    /// Those that ran, whether or not they belong to a requirement.
    pub tests: usize,
    pub flaky: usize,
    /// Those that passed in a report that does not tell the attempts.
    pub unknown: usize,
}

impl Flakiness {
    // [impl:verify/fr-012#1]
    /// `None` if nobody asked.
    pub fn of(sources: &[Source]) -> Option<Self> {
        let retries = sources.first()?.retries;
        if retries.policy == RetryPolicy::Allow {
            return None;
        }
        let (mut tests, mut flaky, mut unknown) = (0, 0, 0);
        for case in sources.iter().flat_map(|source| &source.run.cases) {
            match case.status {
                Status::Skipped | Status::NotRun => continue,
                Status::Flaky => flaky += 1,
                Status::Passed if !case.tells_attempts => unknown += 1,
                Status::Passed | Status::Failed | Status::ExpectedFailure => {}
            }
            tests += 1;
        }
        // Without tests there is nothing to complain about here.
        let is_met = retries.max_flaky_percent.is_none_or(|max| {
            let steady = tests - flaky;
            tests == 0 || max.complement().is_met(steady, tests)
        });
        Some(Self {
            ok: retries.policy != RetryPolicy::Threshold || (unknown == 0 && is_met),
            retries,
            tests,
            flaky,
            unknown,
        })
    }

    /// The numbers behind the verdict.
    pub fn share(&self) -> String {
        let percent = match self.tests {
            0 => String::new(),
            tests => format!(" ({:.2}%)", self.flaky as f64 * 100.0 / tests as f64),
        };
        let limit = self.retries.max_flaky_percent;
        let limit = limit.map_or(String::new(), |max| format!(", at most {max}% allowed"));
        let Self { flaky, tests, .. } = self;
        format!("{flaky} of {tests} tests were flaky{percent}{limit}")
    }

    /// Why it is not ok, with a code for programs.
    pub fn problem(&self) -> Option<(&'static str, String)> {
        if self.ok {
            return None;
        }
        Some(match self.unknown {
            0 => ("tests.too_many_flaky", self.share()),
            count => (
                "tests.attempts_unknown",
                format!("the share of flaky tests is unknown: for {count} passed tests {UNTOLD}"),
            ),
        })
    }
}

/// What a report without attempts leaves open.
pub(super) const UNTOLD: &str =
    "the report does not tell whether they were repeated, which `verify.retries` needs";
