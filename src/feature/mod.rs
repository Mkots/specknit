//! The feature lifecycle: `feature new`, `feature status`, and the `setup` of
//! the plan, the tasks, the edge cases and the scenarios.
//!
//! [`new`], [`plan_setup`], [`tasks_setup`], [`edges_setup`] and [`scenarios_setup`]
//! change the project, [`status`] and [`active`] only read it.

mod active;
mod documents;
mod naming;
mod workflow;

use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;
use crate::scaffold::templates::{self, Template};

pub(crate) use active::lock;
use active::set_active;
use documents::{render, spec_title, title_from_slug};
pub(crate) use naming::slug;
use naming::{derived_slug, next_number, requested_slug};
use workflow::status_of;

pub use active::{active, select};
pub use workflow::{FeatureReport, NextStep};

// [impl:core/fr-017#1]
/// Creates the next feature directory with its `spec.md` and makes it active.
pub fn new(
    project: &Project,
    description: &str,
    short_name: Option<&str>,
) -> Result<FeatureReport> {
    // One line, so that no line of the description can be read as an ID.
    let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
    if description.is_empty() {
        return Err(Error::usage("the feature description is empty"));
    }
    // Different names can share a number or a group (`2fa` and `f-2fa`), so
    // choosing them, creating the directory and activating it are one step.
    let _lock = lock(project)?;
    let specs = project.specs_dir();
    let (slug, group) = match short_name {
        Some(name) => requested_slug(&specs, name)?,
        None => derived_slug(&specs, &description)?,
    };
    let template = templates::resolve(project, templates::SPEC)?;

    let feature = format!("{:03}-{slug}", next_number(&specs)?);
    let dir = specs.join(&feature);
    // Refuse a bad destination before the first change.
    files::target(project.root(), &project.feature_json())?;

    let title = if description.chars().count() <= 80 {
        description.clone()
    } else {
        title_from_slug(&slug)
    };
    let text = render(&template, &feature, &group, &title, &description);
    files::create_dir_with(project.root(), &dir, "spec.md", &text)?;
    set_active(project, &feature)?;
    status_of(project, &dir)
}

/// The state of a feature, by default the active one, see [`select`].
pub fn status(project: &Project, feature: Option<&str>) -> Result<FeatureReport> {
    status_of(project, &select(project, feature)?)
}

/// Creates `plan.md` for a feature, by default the active one. An existing
/// file is kept.
pub fn plan_setup(project: &Project, feature: Option<&str>) -> Result<FeatureReport> {
    setup(
        project,
        feature,
        "plan.md",
        templates::PLAN,
        "spec.md",
        NextStep::Specify,
    )
}

/// Creates `tasks.md` for a feature, by default the active one. An existing
/// file is kept.
pub fn tasks_setup(project: &Project, feature: Option<&str>) -> Result<FeatureReport> {
    setup(
        project,
        feature,
        "tasks.md",
        templates::TASKS,
        "plan.md",
        NextStep::Plan,
    )
}

// [impl:scenarios/fr-001#1]
/// Creates `scenarios.md` for a feature, by default the active one. An
/// existing file is kept.
pub fn scenarios_setup(project: &Project, feature: Option<&str>) -> Result<FeatureReport> {
    setup(
        project,
        feature,
        "scenarios.md",
        templates::SCENARIOS,
        "spec.md",
        NextStep::Specify,
    )
}

/// Creates `edges.md` for a feature, by default the active one. An existing
/// file is kept.
pub fn edges_setup(project: &Project, feature: Option<&str>) -> Result<FeatureReport> {
    setup(
        project,
        feature,
        "edges.md",
        templates::EDGES,
        "spec.md",
        NextStep::Specify,
    )
}

// [impl:core/fr-021#1]
fn setup(
    project: &Project,
    feature: Option<&str>,
    file: &str,
    template: Template,
    prerequisite: &str,
    prerequisite_step: NextStep,
) -> Result<FeatureReport> {
    let dir = select(project, feature)?;
    let current = status_of(project, &dir)?;
    if !dir.join(prerequisite).is_file() {
        return Err(Error::usage(format!(
            "{}/{prerequisite} does not exist; run {} first",
            current.feature_directory,
            prerequisite_step.skill()
        )));
    }
    let path = dir.join(file);
    let mut created = !path.try_exists().map_err(Error::io("read", &path))?;
    if created {
        let template = templates::resolve(project, template)?;
        let title = spec_title(&dir).unwrap_or_else(|| title_from_slug(&current.group));
        let text = render(&template, &current.feature, &current.group, &title, "");
        created = files::create(project.root(), &path, &text)?;
    } else if !path.is_file() {
        return Err(Error::usage(format!(
            "{}/{file} exists and is not a file",
            current.feature_directory
        )));
    }
    let mut status = status_of(project, &dir)?;
    status.created = Some(created);
    Ok(status)
}
