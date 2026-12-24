//! The result of `specknit context`, and how it is shown.

use serde::Serialize;

use super::{Question, Section, Task};
use crate::feature::FeatureReport;
use crate::memory::Relevant;
use crate::output::Report;
use crate::trace::Requirement;

#[derive(Debug, Serialize)]
pub struct ContextReport {
    pub feature: String,
    pub group: String,
    pub feature_directory: String,
    pub tasks_file: String,
    pub tasks: Vec<Task>,
    pub requirements: Vec<Requirement>,
    pub sections: Vec<Section>,
    /// `stack`, `decisions` and `memory`.
    #[serde(flatten)]
    pub memory: Relevant,
    pub open_questions: Vec<Question>,
    pub warnings: Vec<Warning>,
    /// Commands to run after the work.
    pub next_checks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Warning {
    /// Tasks before the phase of this one are open.
    UnfinishedPhase {
        task: String,
        phase: String,
        open: Vec<String>,
    },
    /// Selected tasks cannot run at the same time.
    SameFile {
        file: String,
        tasks: Vec<String>,
    },
    /// The task was written for another revision.
    OutdatedReference {
        task: String,
        id: String,
        current: String,
    },
    UnknownRequirement {
        task: String,
        id: String,
    },
}

impl Warning {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::UnfinishedPhase { task, phase, open } => {
                format!(
                    "{task} comes after \"{phase}\", where {} is open",
                    open.join(", ")
                )
            }
            Self::SameFile { file, tasks } => {
                format!("{} name the same file {file}", tasks.join(", "))
            }
            Self::OutdatedReference { task, id, current } => {
                format!("{task} refers to {id}, but the spec has {current}")
            }
            Self::UnknownRequirement { task, id } => {
                format!("{task} refers to {id}, which is not defined")
            }
        }
    }
}

impl ContextReport {
    pub(super) fn new(
        status: FeatureReport,
        tasks: Vec<Task>,
        requirements: Vec<Requirement>,
        sections: Vec<Section>,
        memory: Relevant,
        open_questions: Vec<Question>,
        warnings: Vec<Warning>,
    ) -> Self {
        let next_checks = vec![
            "specknit lint".to_string(),
            format!("specknit trace --feature {}", status.group),
        ];
        Self {
            feature: status.feature,
            group: status.group,
            feature_directory: status.feature_directory,
            tasks_file: status.tasks_file,
            tasks,
            requirements,
            sections,
            memory,
            open_questions,
            warnings,
            next_checks,
        }
    }
}

impl Report for ContextReport {
    fn text(&self) -> String {
        let mut lines = vec![format!(
            "Feature {} (ID group {})",
            self.feature_directory, self.group
        )];
        let mut part = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.extend([String::new(), title.to_string()]);
                lines.extend(entries);
            }
        };
        let warnings = self.warnings.iter().map(|w| format!("  ⚠ {}", w.text()));
        part("Warnings", warnings.collect());

        let mut entries = Vec::new();
        for task in &self.tasks {
            let mark = if task.done { "x" } else { " " };
            let text = task.text.replace('\n', "\n      ");
            entries.push(format!("  [{mark}] {} {text}", task.id));
            let phase = task.phase.as_deref();
            let phase = phase.map_or(String::new(), |phase| format!("  {phase}"));
            entries.push(format!("      {}:{}{phase}", self.tasks_file, task.line));
            if !task.prerequisites.is_empty() {
                let ids = task.prerequisites.join(", ");
                entries.push(format!("      depends on: {ids}"));
            }
            if !task.unknown.is_empty() {
                entries.push(format!("      unknown: {}", task.unknown.join(", ")));
            }
        }
        if entries.is_empty() {
            entries.push("  none are open".to_string());
        }
        part("Tasks", entries);

        let mut entries = Vec::new();
        for requirement in &self.requirements {
            let title = requirement.title.as_deref().unwrap_or_default();
            let (file, line) = (&requirement.file, requirement.line);
            entries.push(format!("  {}  {title}  {file}:{line}", requirement.id));
            let statement = requirement.statement.lines();
            entries.extend(statement.map(|line| format!("      {line}").trim_end().to_string()));
            for link in &requirement.links {
                let state = if link.outdated { "  outdated" } else { "" };
                entries.push(format!(
                    "    • {}  {}:{}{state}",
                    link.id, link.file, link.line
                ));
            }
            let missing = requirement.missing.iter();
            entries.extend(missing.map(|need| format!("    • {need}  missing")));
            // [impl:context/fr-008#1]
            let edges = requirement.dependencies.iter();
            entries.extend(edges.map(|edge| format!("    → {}", edge.text())));
            let edges = requirement.dependents.iter();
            entries.extend(edges.map(|edge| format!("    ← {}", edge.text())));
        }
        part("Requirements", entries);

        let sections = self.sections.iter().map(|section| {
            let heading = section.heading.as_deref().unwrap_or_default();
            let (file, start, end) = (&section.file, section.start_line, section.end_line);
            format!("  {file}:{start}-{end}  {heading}")
                .trim_end()
                .to_string()
        });
        part("Read in the design", sections.collect());
        let mut stack = Vec::new();
        for found in &self.memory.stack {
            let (entry, reasons) = (&found.entry, found.reasons.join("; "));
            let (file, line) = (entry.file, entry.line);
            stack.push(format!(
                "  {}: {}  {file}:{line}  ({reasons})",
                entry.area, entry.technology
            ));
            let evidence = entry.evidence.iter();
            stack.extend(evidence.map(|evidence| format!("      {}", evidence.text())));
        }
        part("Technologies", stack);
        let decisions = self.memory.decisions.iter();
        let mut decisions: Vec<_> = decisions.map(|d| format!("  {}", d.text())).collect();
        let overview = &self.memory.memory;
        decisions.extend(overview.problems.iter().map(|p| format!("  ⚠ {p}")));
        decisions.extend(overview.unrelated().map(|text| format!("  {text}")));
        part(
            "Decisions, read them before you change what they are about",
            decisions,
        );
        let questions = self.open_questions.iter();
        let questions = questions.map(|q| format!("  {}:{}  {}", q.file, q.line, q.text));
        part("Open questions", questions.collect());
        let checks = self.next_checks.iter().map(|check| format!("  {check}"));
        part("Next checks", checks.collect());
        lines.join("\n")
    }
}
