//! The plan, and how it is shown.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use super::execution::Execution;
use crate::git::Comparison;
use crate::output::Report;
use crate::verify::{InspectedReport, InspectedTag, Inspection, ReportState, TestState};
use crate::workspace::Workspace;

/// Never a verdict on the repository, whatever the results say.
#[derive(Debug, Serialize)]
pub struct TestPlan {
    /// Always `true`.
    pub partial: bool,
    #[serde(flatten)]
    pub comparison: Comparison,
    pub packages: Vec<SelectedPackage>,
    pub commands: Vec<SuggestedCommand>,
    /// Changed files without a tag for a requirement.
    pub unlinked_changes: Vec<String>,
    pub full_suite: FullSuite,
    pub reports: Vec<InspectedReport>,
    pub checks: Vec<Check>,
    pub summary: Summary,
    /// The same for a program that starts the tests.
    pub execution: Execution,
}

#[derive(Debug, Serialize)]
pub struct SelectedPackage {
    pub name: String,
    pub dir: String,
    pub scope: Scope,
    pub reasons: Vec<Reason>,
    /// Scripts that run its tests.
    pub scripts: Vec<String>,
    /// Configured reports that its tests should write.
    pub reports: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Changed itself, or has a test for a changed requirement or its code.
    Direct,
    /// Uses a changed package, or has a test for a requirement that relies on
    /// a changed one, so it might be affected.
    Affected,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Reason {
    Changed {
        files: Vec<String>,
        /// The setting that makes a file count, by file.
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        declared: BTreeMap<String, String>,
    },
    Linked {
        requirements: Vec<String>,
        tests: Vec<String>,
    },
    /// It has tests for requirements that rely on a changed one.
    Relies {
        requirements: Vec<String>,
        tests: Vec<String>,
    },
    DependsOn {
        packages: Vec<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct SuggestedCommand {
    pub scope: Scope,
    pub command: String,
    pub packages: Vec<String>,
    pub reports: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct FullSuite {
    pub recommended: bool,
    pub reasons: Vec<String>,
    /// The first one.
    pub command: Option<String>,
    /// All that have to run, because Turborepo need not know every script.
    pub commands: Vec<String>,
}

/// A tagged test and what is known about it.
#[derive(Debug, Serialize)]
pub struct Check {
    #[serde(flatten)]
    pub test: InspectedTag,
    pub package: Option<String>,
    /// Whether the plan covers it.
    pub selected: bool,
}

/// Number of tagged tests by state.
#[derive(Debug, Serialize)]
pub struct Summary {
    pub selected: BTreeMap<TestState, usize>,
    pub outside: BTreeMap<TestState, usize>,
}

/// Add the reports that belong to each package.
pub fn with_reports(
    mut packages: Vec<SelectedPackage>,
    reports: &[InspectedReport],
) -> Vec<SelectedPackage> {
    for package in &mut packages {
        let of_package =
            |report: &&InspectedReport| Path::new(&report.root).starts_with(&package.dir);
        let reports = reports.iter().filter(of_package);
        package.reports = reports
            .filter_map(|report| report.results.clone())
            .collect();
    }
    packages
}

/// The state of each tagged test, and whether its package is selected.
pub(super) fn checks(
    inspection: &Inspection,
    workspace: Option<&Workspace>,
    packages: &[SelectedPackage],
) -> (Vec<Check>, Summary) {
    let mut summary = Summary {
        selected: BTreeMap::new(),
        outside: BTreeMap::new(),
    };
    let tags = inspection.tags.iter().cloned();
    let checks = tags.map(|test| {
        let package = workspace.and_then(|w| w.package_of(&test.tag.file));
        let package = package.map(|package| package.name.clone());
        let selected = package
            .as_ref()
            .is_some_and(|name| packages.iter().any(|package| package.name == *name));
        let count = if selected {
            &mut summary.selected
        } else {
            &mut summary.outside
        };
        *count.entry(test.state).or_default() += 1;
        Check {
            test,
            package,
            selected,
        }
    });
    (checks.collect(), summary)
}

impl Reason {
    fn text(&self) -> String {
        match self {
            Self::Changed { files, declared } => {
                let files = files.iter().map(|file| match declared.get(file) {
                    Some(declared) => format!("{file} ({declared})"),
                    None => file.clone(),
                });
                format!("changed: {}", files.collect::<Vec<_>>().join(", "))
            }
            Self::Linked {
                requirements,
                tests,
            } => format!("{} for {}", tests.join(", "), requirements.join(", ")),
            Self::Relies {
                requirements,
                tests,
            } => format!(
                "{} for {}, which rely on a changed requirement",
                tests.join(", "),
                requirements.join(", ")
            ),
            Self::DependsOn { packages } => format!("depends on {}", packages.join(", ")),
        }
    }
}

fn counts(states: &BTreeMap<TestState, usize>) -> String {
    let counts = states
        .iter()
        .map(|(state, count)| format!("{count} {}", state.as_str()));
    let counts: Vec<_> = counts.collect();
    if counts.is_empty() {
        "none".to_string()
    } else {
        counts.join(", ")
    }
}

impl Report for TestPlan {
    // [impl:test-plan/fr-006#1]
    fn text(&self) -> String {
        let merge_base = &self.comparison.merge_base;
        let commit = merge_base.get(..12).unwrap_or(merge_base);
        let base = &self.comparison.base;
        let mut lines = vec![format!(
            "Changed files: {}, compared with {commit}, the merge base with {base}",
            self.comparison.changed_files.len()
        )];
        let mut part = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.extend([String::new(), title.to_string()]);
                lines.extend(entries);
            }
        };
        for (scope, title) in [
            (Scope::Direct, "Packages with changes or linked tests"),
            (Scope::Affected, "Packages that might be affected"),
        ] {
            let mut entries = Vec::new();
            for package in self.packages.iter().filter(|p| p.scope == scope) {
                entries.push(format!("  {}  {}", package.name, package.dir));
                let reasons = package.reasons.iter().map(Reason::text);
                entries.extend(reasons.map(|reason| format!("    • {reason}")));
            }
            part(title, entries);
        }
        let mut entries = Vec::new();
        for command in &self.commands {
            entries.push(format!("  {}", command.command));
            for report in &command.reports {
                entries.push(format!("    writes {report}"));
            }
        }
        part("Commands to run", entries);
        let unlinked = self.unlinked_changes.iter();
        let unlinked = unlinked.map(|file| format!("  {file}")).collect();
        part("Changed files without a link to a requirement", unlinked);
        if self.full_suite.recommended {
            let reasons = self.full_suite.reasons.iter();
            let reasons = reasons.map(|reason| format!("  • {reason}"));
            let command = self.full_suite.commands.iter();
            let command = command.map(|command| format!("  {command}"));
            part("Run the full suite", reasons.chain(command).collect());
        }

        // Without packages, the reason is above.
        if self.full_suite.command.is_some() {
            let problems = self.execution.problems.iter();
            let problems = problems.map(|problem| format!("  • {problem}"));
            part("No units for CI", problems.collect());
        }

        let reports = self.reports.iter();
        let reports = reports.filter(|report| report.state != ReportState::Current);
        let reports = reports.filter_map(|report| {
            let reason = report.reason.as_deref()?.lines().next()?;
            Some(format!("  • {reason}"))
        });
        part("Reports that do not count", reports.collect());

        let mut entries = vec![format!("  {}", counts(&self.summary.selected))];
        let open = self.checks.iter().filter(|check| check.selected);
        let open = open.filter(|check| check.test.state != TestState::Passed);
        entries.extend(open.map(Check::text));
        part("Selected tests", entries);
        let outside = format!("  {}", counts(&self.summary.outside));
        part("Tests outside of the selection", vec![outside]);
        lines.push(String::new());
        lines.push(
            "This is a partial view. `specknit gate --base` checks what the change affects, and `specknit verify` the full suite."
                .to_string(),
        );
        lines.join("\n")
    }
}

impl Check {
    fn text(&self) -> String {
        let InspectedTag {
            tag, state, reason, ..
        } = &self.test;
        let reason = reason.as_ref();
        let reason = reason.map_or(String::new(), |reason| format!(", {reason}"));
        let state = state.as_str();
        format!("  ✘ {}  {}:{}  {state}{reason}", tag.id, tag.file, tag.line)
    }
}
