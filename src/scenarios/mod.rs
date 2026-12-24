//! `specknit scenarios`: the outcomes a feature promises, with their evidence.
//!
//! The author lists the outcomes in `scenarios.md`. Tests are named by their
//! flashtrace IDs, so nothing here is syntax of its own for the trace. Whether
//! a test passes is known from its report. Whether it checks the outcome is
//! what a reviewer states, and both are shown apart.

mod report;
pub(crate) mod table;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::error::{Error, Result};
use crate::feature::{self, FeatureReport};
use crate::files;
use crate::project::Project;
use crate::runners::Registry;
use crate::trace::{Requirement, Requirements};
use crate::verify::{Input, InspectedTag, Inspection, TestReport, TestState, inspect};

pub use report::{
    Evidence, Implementation, NamedRequirement, NamedTest, ProjectResult, Scenario, ScenariosReport,
};
use table::Row;

/// Read the scenarios of a feature, by default the active one, and the results
/// that `inputs` name.
pub fn scenarios(
    project: &Project,
    feature: Option<&str>,
    runners: &Registry,
    inputs: &[Input],
) -> Result<ScenariosReport> {
    let status = feature::status(project, feature)?;
    let requirements = Requirements::load(project)?;
    let report = of_feature(project, &status, &requirements, runners, inputs)?;
    report.ok_or_else(|| {
        Error::usage(format!(
            "{}/scenarios.md does not exist; create it with `specknit scenarios setup`",
            status.feature_directory
        ))
    })
}

/// The same for requirements that are loaded already, or `None` if the feature
/// has no `scenarios.md`.
pub(crate) fn of_feature(
    project: &Project,
    status: &FeatureReport,
    requirements: &Requirements,
    runners: &Registry,
    inputs: &[Input],
) -> Result<Option<ScenariosReport>> {
    let dir = project.root().join(&status.feature_directory);
    let file = format!("{}/scenarios.md", status.feature_directory);
    let Some(text) = files::read_text_optional(&project.root().join(&file))? else {
        return Ok(None);
    };
    let rows = table::parse(&text).map_err(|reason| Error::usage(format!("{file}: {reason}")))?;
    let context = Context {
        requirements,
        inspection: inspect(project, runners, inputs)?,
        group: &status.group,
        dir: &dir,
        rows: &rows,
    };
    let scenarios: Vec<Scenario> = rows.iter().map(|row| context.scenario(row)).collect();
    let prefix = format!("req:{}/", status.group);
    let named = |item: &Requirement| {
        let mut considered = scenarios
            .iter()
            .filter(|s| s.evidence != Evidence::NotApplicable);
        considered.any(|s| s.requirement.as_ref().is_some_and(|r| r.id == item.id))
    };
    let items = context.requirements.items.iter();
    let without = items.filter(|item| item.key.starts_with(&prefix) && !named(item));
    let without = without.map(NamedRequirement::of).collect();
    Ok(Some(ScenariosReport::new(
        status.clone(),
        file,
        scenarios,
        without,
        context.inspection.reports,
    )))
}

struct Context<'a> {
    requirements: &'a Requirements,
    inspection: Inspection,
    group: &'a str,
    dir: &'a Path,
    rows: &'a [Row],
}

/// What is wrong with the evidence of a scenario.
#[derive(Default)]
struct Notes {
    /// Evidence is missing or not good enough.
    open: Vec<String>,
    /// The table does not fit the spec.
    unclear: Vec<String>,
}

impl Context<'_> {
    // [impl:scenarios/fr-003#1]
    fn scenario(&self, row: &Row) -> Scenario {
        let mut notes = Notes::default();
        let requirement = requirement(self.requirements, self.group, &row.requirement);
        if requirement.is_none() {
            notes.unclear.push(match row.requirement.as_str() {
                "" => "it names no requirement".to_string(),
                name => format!("the requirement {name} does not exist"),
            });
        }
        if !row.contract.is_empty() {
            let path = row.contract.split('#').next().unwrap_or_default();
            if !self.dir.join(path).exists() {
                let contract = &row.contract;
                notes
                    .unclear
                    .push(format!("the contract {contract} does not exist"));
            }
        }
        if row.tests.is_empty() {
            notes.open.push("it names no test".to_string());
        }
        let tests: Vec<NamedTest> = row
            .tests
            .iter()
            .map(|id| self.test(id, requirement, &row.projects, &mut notes))
            .collect();
        let projects = self.projects(row, &mut notes);
        let answer = row.reviewed.to_ascii_lowercase();
        let reviewed = answer
            .strip_prefix("yes")
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
        if !reviewed {
            self.shared_tests(row, &mut notes);
        }
        let evidence = match row.applies.to_ascii_lowercase().as_str() {
            "no" => Evidence::NotApplicable,
            "yes" if !notes.unclear.is_empty() => Evidence::Unclear,
            "yes" if !notes.open.is_empty() => Evidence::Open,
            "yes" => Evidence::Passed,
            _ => Evidence::Undecided,
        };
        notes.unclear.append(&mut notes.open);
        let decided = !matches!(evidence, Evidence::NotApplicable | Evidence::Undecided);
        Scenario {
            name: row.name.clone(),
            kind: row.kind.clone(),
            line: row.line,
            evidence,
            reviewed,
            review_note: row.reviewed.clone(),
            requirement: requirement.map(NamedRequirement::of),
            contract: Some(row.contract.clone()).filter(|contract| !contract.is_empty()),
            implementation: requirement.map_or_else(Vec::new, |item| {
                let links = item.links.iter().filter(|link| !link.is_test());
                links.map(Implementation::of).collect()
            }),
            tests,
            projects,
            notes: if decided { notes.unclear } else { Vec::new() },
        }
    }

    // [impl:scenarios/fr-004#2]
    fn test(
        &self,
        id: &str,
        requirement: Option<&Requirement>,
        projects: &[String],
        notes: &mut Notes,
    ) -> NamedTest {
        let key = id.split_once('#').map_or(id, |(key, _)| key);
        let is_key = |other: &str| other.split_once('#').is_some_and(|(other, _)| other == key);
        if let Some(requirement) = requirement {
            let link = requirement.links.iter().find(|link| link.key() == key);
            let is_missing = requirement.missing.iter().any(|need| is_key(need));
            if link.is_none() && !is_missing {
                let requirement = &requirement.id;
                notes
                    .unclear
                    .push(format!("{requirement} does not need {key}"));
            } else if link.is_some_and(|link| link.outdated) {
                notes
                    .open
                    .push(format!("{key} was made for another revision"));
            }
        }
        let found = self.inspection.tags.iter().find(|tag| is_key(&tag.tag.id));
        let result = found.map(|found| Counted::of(found, projects));
        match (found, &result) {
            (Some(found), Some(result)) if result.state != TestState::Passed => {
                let mut note = format!("{key}: {}", result.describe());
                if let Some(reason) = &found.reason {
                    note += &format!(", {reason}");
                }
                notes.open.push(note);
            }
            (Some(_), _) => {}
            (None, _) => notes.open.push(format!("{key} does not exist")),
        }
        NamedTest {
            id: key.to_string(),
            file: found.map(|found| found.tag.file.clone()),
            line: found.map(|found| found.tag.line),
            state: result.map(|result| result.state),
        }
    }

    // [impl:scenarios/fr-005#2]
    /// The results in each project that the row asks for.
    fn projects(&self, row: &Row, notes: &mut Notes) -> Vec<ProjectResult> {
        let is_named = |id: &str| {
            let key = id.split_once('#').map_or(id, |(key, _)| key);
            row.tests
                .iter()
                .any(|test| test.split('#').next() == Some(key))
        };
        let tags = self.inspection.tags.iter();
        let tags = tags.filter(|tag| is_named(&tag.tag.id) && tag.state != TestState::Outdated);
        let tests: Vec<_> = tags.flat_map(|tag| &tag.tests).collect();
        let mut results = Vec::new();
        for project in &row.projects {
            let there = tests.iter().filter(|t| t.context.as_ref() == Some(project));
            let there: Vec<_> = there.collect();
            let passed = !there.is_empty() && there.iter().all(|test| test.passed());
            if there.is_empty() {
                notes
                    .open
                    .push(format!("no result for the project {project}"));
            } else if !passed {
                notes
                    .open
                    .push(format!("not passed in the project {project}"));
            }
            results.push(ProjectResult {
                name: project.clone(),
                has_result: !there.is_empty(),
                passed,
            });
        }
        results
    }

    /// One test for two outcomes may check only one of them.
    fn shared_tests(&self, row: &Row, notes: &mut Notes) {
        for other in self.rows.iter().filter(|other| other.line != row.line) {
            let applies = other.applies.eq_ignore_ascii_case("yes");
            if !applies || other.projects != row.projects {
                continue;
            }
            for test in row.tests.iter().filter(|test| other.tests.contains(test)) {
                let name = &other.name;
                notes.unclear.push(format!(
                    "{test} also stands for \"{name}\"; review that it checks both"
                ));
            }
        }
    }
}

/// Look up `FR-001` of the feature with this group, or an ID.
pub(crate) fn requirement<'a>(
    requirements: &'a Requirements,
    group: &str,
    name: &str,
) -> Option<&'a Requirement> {
    if name.contains(':') {
        return requirements.find(name);
    }
    requirements.find(&format!("req:{group}/{}", name.to_ascii_lowercase()))
}

/// What the results of a test say, as far as they count for a scenario.
struct Counted {
    state: TestState,
    /// Where the test did not pass, such as `skipped in phone`.
    places: Vec<String>,
}

impl Counted {
    /// Results in projects that the scenario does not name are left out.
    fn of(found: &InspectedTag, projects: &[String]) -> Self {
        // Without a current result there is nothing to choose from.
        if found.tests.is_empty() || found.state == TestState::Outdated {
            return Self {
                state: found.state,
                places: Vec::new(),
            };
        }
        let counts = |test: &&TestReport| {
            let project = test.context.as_ref();
            projects.is_empty() || project.is_none_or(|project| projects.contains(project))
        };
        let tests: Vec<TestReport> = found.tests.iter().filter(counts).cloned().collect();
        if tests.is_empty() {
            let state = TestState::NoResult;
            return Self {
                state,
                places: vec![format!("{} in {}", state.as_str(), projects.join(", "))],
            };
        }
        let mut by_state: BTreeMap<TestState, BTreeSet<&str>> = BTreeMap::new();
        for test in tests.iter().filter(|test| !test.passed()) {
            if let Some(project) = &test.context {
                let state = TestState::of(std::slice::from_ref(test));
                by_state.entry(state).or_default().insert(project);
            }
        }
        let places = by_state.into_iter().map(|(state, projects)| {
            let projects: Vec<&str> = projects.into_iter().collect();
            format!("{} in {}", state.as_str(), projects.join(", "))
        });
        Self {
            state: TestState::of(&tests),
            places: places.collect(),
        }
    }

    fn describe(&self) -> String {
        if self.places.is_empty() {
            self.state.as_str().to_string()
        } else {
            self.places.join(", ")
        }
    }
}
