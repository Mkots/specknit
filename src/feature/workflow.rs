//! Where a feature stands: its artifacts and the next step. Only reads.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::error::{Error, Result};
use crate::files;
use crate::ident;
use crate::output::Report;
use crate::project::Project;
use crate::scaffold::templates::{self, Template};

/// What a feature directory may hold. Directories count once they have content.
const ARTIFACTS: [&str; 10] = [
    "spec.md",
    "plan.md",
    "research.md",
    "data-model.md",
    "quickstart.md",
    "contracts/",
    "edges.md",
    "scenarios.md",
    "tasks.md",
    "checklists/",
];

/// The skill to run next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NextStep {
    Specify,
    Clarify,
    Plan,
    Tasks,
    Implement,
    Converge,
}

impl NextStep {
    pub fn skill(self) -> &'static str {
        match self {
            Self::Specify => "/specknit-specify",
            Self::Clarify => "/specknit-clarify",
            Self::Plan => "/specknit-plan",
            Self::Tasks => "/specknit-tasks",
            Self::Implement => "/specknit-implement",
            Self::Converge => "/specknit-converge",
        }
    }
}

/// The active feature and where it stands: the `--json` output of every command here.
/// Paths are relative to the project root and use forward slashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureReport {
    /// Name of the feature directory, e.g. `001-login`.
    pub feature: String,
    /// ID group of the feature's requirements, e.g. `login`.
    pub group: String,
    pub feature_directory: String,
    pub spec_file: String,
    /// Present even while the file does not exist, like `tasks_file`.
    pub plan_file: String,
    pub tasks_file: String,
    pub artifacts: Vec<String>,
    pub next_step: NextStep,
    /// Only for the `setup` commands: false if the file was there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<bool>,
}

impl Report for FeatureReport {
    fn text(&self) -> String {
        let mut text = format!(
            "Feature    {}\nID group   {}\nArtifacts  {}\nNext step  {}",
            self.feature_directory,
            self.group,
            self.artifacts.join(", "),
            self.next_step.skill()
        );
        match self.created {
            Some(true) => text.push_str("\nThe file was created from its template."),
            Some(false) => text.push_str("\nThe file already exists and was left alone."),
            None => {}
        }
        text
    }
}

pub fn status_of(project: &Project, dir: &Path) -> Result<FeatureReport> {
    let feature = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let group = ident::group_for_dir(&feature).map_err(|error| Error::usage(error.to_string()))?;
    let feature_directory = project.relative(dir);
    Ok(FeatureReport {
        spec_file: format!("{feature_directory}/spec.md"),
        plan_file: format!("{feature_directory}/plan.md"),
        tasks_file: format!("{feature_directory}/tasks.md"),
        artifacts: ARTIFACTS
            .iter()
            .filter(|name| has_artifact(dir, name))
            .map(|name| name.to_string())
            .collect(),
        next_step: next_step(project, dir)?,
        created: None,
        feature,
        group,
        feature_directory,
    })
}

fn has_artifact(dir: &Path, name: &str) -> bool {
    let path = dir.join(name);
    if name.ends_with('/') {
        fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_some())
    } else {
        path.is_file()
    }
}

// [impl:core/fr-022#1]
fn next_step(project: &Project, dir: &Path) -> Result<NextStep> {
    // The text of a document, or None if it is missing or not filled in yet.
    let finished = |file: &str, template: Template| -> Result<Option<String>> {
        let Some(text) = files::read_text_optional(&dir.join(file))? else {
            return Ok(None);
        };
        let template = templates::resolve(project, template)?;
        Ok((!templates::has_placeholders(&template, &text)).then_some(text))
    };
    let Some(spec) = finished("spec.md", templates::SPEC)? else {
        return Ok(NextStep::Specify);
    };
    if has_open_question(&spec) {
        return Ok(NextStep::Clarify);
    }
    if finished("plan.md", templates::PLAN)?.is_none() {
        return Ok(NextStep::Plan);
    }
    let Some(tasks) = finished("tasks.md", templates::TASKS)? else {
        return Ok(NextStep::Tasks);
    };
    let open = |line: &str| {
        let line = line.trim_start();
        line.starts_with("- [ ]") || line.starts_with("* [ ]")
    };
    Ok(if tasks.lines().any(open) {
        NextStep::Implement
    } else {
        NextStep::Converge
    })
}

/// Whether a clarification marker is left. One that is quoted as code or sits in
/// a comment is text about markers.
fn has_open_question(spec: &str) -> bool {
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)```.*?```|`[^`\n]*`").expect("the pattern is a valid constant")
    });
    templates::without_comments(&CODE.replace_all(spec, "")).contains("[NEEDS CLARIFICATION")
}
