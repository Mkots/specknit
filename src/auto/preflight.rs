//! What stands in the way of a run.

use std::path::Path;

use serde::Serialize;

use super::Environment;
use crate::approval;
use crate::context::questions;
use crate::error::{Error, Result};
use crate::feature::{FeatureReport, NextStep};
use crate::files;
use crate::lint;
use crate::task_graph::{self, Kind};

/// How many lines of one kind are shown.
const SHOWN: usize = 5;

/// Something that a person has to do or to decide first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Blocker {
    pub message: String,
    /// What removes it.
    pub needed: String,
}

impl Blocker {
    fn new(message: impl Into<String>, needed: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            needed: needed.into(),
        }
    }
}

// [impl:auto/fr-001#1]
/// Everything that has to be settled before a task may start.
pub fn blockers(
    env: &Environment,
    status: &FeatureReport,
    accept_checklists: bool,
) -> Result<Vec<Blocker>> {
    let project = &env.project;
    let mut blockers = Vec::new();
    let dir = project.root().join(&status.feature_directory);

    for (name, step) in [
        ("spec.md", NextStep::Specify),
        ("plan.md", NextStep::Plan),
        ("tasks.md", NextStep::Tasks),
    ] {
        if !dir.join(name).is_file() {
            let message = format!("{}/{name} does not exist", status.feature_directory);
            blockers.push(Blocker::new(message, format!("run {}", step.skill())));
        }
    }
    let questions = questions(project, &dir)?;
    for question in &questions {
        blockers.push(Blocker::new(
            format!(
                "open question in {}:{}: {}",
                question.file, question.line, question.text
            ),
            "answer it, for example with /specknit-clarify",
        ));
    }
    let is_ready = matches!(status.next_step, NextStep::Implement | NextStep::Converge);
    if blockers.is_empty() && !is_ready {
        let skill = status.next_step.skill();
        blockers.push(Blocker::new(
            "a document still has parts of its template or an open question",
            format!("finish it with {skill}"),
        ));
    }

    if !accept_checklists {
        for (file, open) in open_checklists(&dir)? {
            blockers.push(Blocker::new(
                format!("{}/checklists/{file} has {open} open items", status.feature_directory),
                "finish the checklist, or ask the user whether to go on and use --accept-checklists",
            ));
        }
    }

    let lint = lint::lint(project, env.config.lint.fail_on)?;
    if !lint.ok {
        let findings: Vec<_> = lint
            .findings
            .iter()
            .map(|f| {
                let line = f.line.map_or(String::new(), |line| format!(":{line}"));
                format!("{}{line} {}", f.file, f.message)
            })
            .collect();
        blockers.push(Blocker::new(
            format!("`specknit lint` fails: {}", shortened(&findings)),
            "correct the documents",
        ));
    }

    if dir.join("tasks.md").is_file() {
        let plan = task_graph::load(project, Some(&status.feature))?;
        let file = &plan.head.tasks_file;
        let references = plan.head.review.iter();
        let references = references.filter(|finding| finding.kind == Kind::RequirementReference);
        for finding in plan.head.problems.iter().chain(references) {
            let line = finding
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            blockers.push(Blocker::new(
                format!("{file}{line}: {}", finding.message),
                "correct the task list with the user",
            ));
        }
    }

    let policy = env.config.approvals.as_ref();
    if let Some(report) = approval::check(project, project.root(), policy, None, env.runners)? {
        for problem in &report.problems {
            blockers.push(Blocker::new(
                format!("approval: {}", problem.line()),
                "a person has to review the file and run `specknit approve`",
            ));
        }
    }
    if policy.is_some_and(|policy| policy.protects(&status.tasks_file)) {
        blockers.push(Blocker::new(
            format!(
                "{} needs an approval, which each check mark would break",
                status.tasks_file
            ),
            "the user has to decide whether `approvals` in specknit.toml should cover task lists",
        ));
    }
    Ok(blockers)
}

fn shortened(lines: &[String]) -> String {
    let mut text = lines
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    if lines.len() > SHOWN {
        text += &format!("; {} more", lines.len() - SHOWN);
    }
    text
}

/// The checklists with open items, and how many.
fn open_checklists(dir: &Path) -> Result<Vec<(String, usize)>> {
    let dir = dir.join("checklists");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut open = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(Error::io("read", &dir))? {
        let path = entry.map_err(Error::io("read", &dir))?.path();
        if path.extension().is_none_or(|extension| extension != "md") {
            continue;
        }
        let text = files::read_text_optional(&path)?.unwrap_or_default();
        let items = text.lines().map(str::trim_start);
        let items = items.filter(|line| line.starts_with("- [ ]") || line.starts_with("* [ ]"));
        let count = items.count();
        if count > 0 {
            let name = path.file_name().unwrap_or_default();
            open.push((name.to_string_lossy().into_owned(), count));
        }
    }
    open.sort();
    Ok(open)
}
