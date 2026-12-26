//! In which projects of its runner a test has to pass, such as the browsers of
//! Playwright.
//!
//! A test that ran in one project only looks like a test that passed. The
//! settings say which projects count, and a scenario can leave some of them
//! out with a reason. What the runner was configured to leave out is no reason:
//! it looks the same as a mistake.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::source::{Input, Source};
use crate::documents;
use crate::error::{Error, Result};
use crate::files;
use crate::project::{Project, features};
use crate::trace::TestTag;

/// Which tests of a report need a result in each of its projects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coverage {
    /// Those of the features in `verify.matrix`. Any others pass where they ran.
    #[default]
    Listed,
    /// Every linked test, in the projects that apply to it.
    AllApplicableProjects,
}

impl Coverage {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The projects of some features, an entry of `[[verify.matrix]]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureProjects {
    /// The groups in their IDs.
    pub features: Vec<String>,
    pub projects: Vec<String>,
    /// Why the other projects do not apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A project in which a test does not have to pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotApplicable {
    pub project: String,
    pub reason: String,
    /// Where the reason is written.
    pub declared: String,
}

impl NotApplicable {
    pub fn line(&self) -> String {
        let Self {
            project,
            reason,
            declared,
        } = self;
        format!("not applicable in {project}: {reason} ({declared})")
    }
}

/// What the scenarios say about a test.
struct Narrowed {
    projects: BTreeSet<String>,
    reason: String,
    declared: String,
}

/// The tests that need fewer projects than their feature, by ID without the
/// revision.
#[derive(Default)]
pub struct Exceptions(BTreeMap<String, Narrowed>);

/// The projects of one test.
#[derive(Default)]
pub struct Applicable {
    /// What the settings demand.
    pub demanded: Vec<String>,
    /// The part of it that the scenarios keep.
    pub required: Vec<String>,
    pub left_out: Vec<NotApplicable>,
}

impl Exceptions {
    // [impl:reporters/fr-021#1]
    /// Read them, if any of `inputs` demands projects. A feature in the settings
    /// that does not exist is an error, because it would demand nothing.
    pub fn load(project: &Project, inputs: &[Input]) -> Result<Self> {
        let mut found = Self::default();
        let demands = |input: &Input| !input.coverage.is_default() || !input.matrix.is_empty();
        if !inputs.iter().any(demands) {
            return Ok(found);
        }
        let specs = project.specs_dir();
        let groups = features::feature_groups(&specs).map_err(Error::io("read", &specs))?;
        let known: BTreeSet<&str> = groups
            .iter()
            .filter_map(|feature| feature.group.as_deref().ok())
            .collect();
        let mut named = inputs
            .iter()
            .flat_map(|input| &input.matrix)
            .flat_map(|entry| &entry.features);
        if let Some(unknown) = named.find(|name| !known.contains(name.as_str())) {
            return Err(Error::usage(format!(
                "verify.matrix names the feature `{unknown}`, which does not exist in {}",
                project.relative(&specs)
            )));
        }

        let mut everywhere: BTreeSet<String> = BTreeSet::new();
        for feature in &groups {
            let path = feature.dir.join("scenarios.md");
            let Some(text) = files::read_text_optional(&path)? else {
                continue;
            };
            // `specknit scenarios` says what is wrong with a table. Without it,
            // every project stays required.
            let rows = documents::scenarios(&text).unwrap_or_default();
            let rows = rows
                .into_iter()
                .filter(|row| row.applies.eq_ignore_ascii_case("yes"));
            for row in rows {
                for test in &row.tests {
                    let key = key(test).to_string();
                    if row.projects.is_empty() || row.reason.is_empty() {
                        everywhere.insert(key);
                        continue;
                    }
                    let place = format!("{}:{}", project.relative(&path), row.line);
                    let entry = found.0.entry(key).or_insert_with(|| Narrowed {
                        projects: BTreeSet::new(),
                        reason: row.reason.clone(),
                        declared: place,
                    });
                    entry.projects.extend(row.projects.iter().cloned());
                }
            }
        }
        // One scenario that wants all projects is enough.
        found.0.retain(|key, _| !everywhere.contains(key));
        Ok(found)
    }

    /// The projects of `source` in which the test at `tag` has to pass.
    pub fn applicable(&self, source: &Source, tag: &TestTag) -> Applicable {
        let mut found = Applicable::default();
        let mut reasons: Vec<NotApplicable> = Vec::new();
        for group in groups(tag) {
            let mut entries = source.matrix.iter();
            let entry = entries.find(|entry| entry.features.iter().any(|name| name == group));
            for project in &source.projects {
                let demanded = match entry {
                    Some(entry) => entry.projects.contains(project),
                    None => source.coverage == Coverage::AllApplicableProjects,
                };
                if demanded && !found.demanded.contains(project) {
                    found.demanded.push(project.clone());
                }
                if let Some(reason) = entry.and_then(|entry| entry.reason.as_ref())
                    && !demanded
                {
                    reasons.push(NotApplicable {
                        project: project.clone(),
                        reason: reason.clone(),
                        declared: "verify.matrix".to_string(),
                    });
                }
            }
        }
        found.required.clone_from(&found.demanded);
        if let Some(narrowed) = self.0.get(key(&tag.id)) {
            let (required, left_out) = std::mem::take(&mut found.required)
                .into_iter()
                .partition(|project| narrowed.projects.contains(project));
            found.required = required;
            reasons.extend(left_out.into_iter().map(|project| NotApplicable {
                project,
                reason: narrowed.reason.clone(),
                declared: narrowed.declared.clone(),
            }));
        }
        for reason in reasons {
            let is_known = |other: &NotApplicable| other.project == reason.project;
            if !found.required.contains(&reason.project) && !found.left_out.iter().any(is_known) {
                found.left_out.push(reason);
            }
        }
        found
    }
}

/// The features whose requirements need the test. Without one, its own ID says
/// where it belongs.
fn groups(tag: &TestTag) -> BTreeSet<&str> {
    let ids = match tag.wanted_by.as_slice() {
        [] => std::slice::from_ref(&tag.id),
        ids => ids,
    };
    ids.iter()
        .filter_map(|id| Some(id.split_once(':')?.1.rsplit_once('/')?.0))
        .collect()
}

/// An ID without its revision.
fn key(id: &str) -> &str {
    id.split_once('#').map_or(id, |(key, _)| key)
}
