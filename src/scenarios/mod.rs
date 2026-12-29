//! `specknit scenarios`: the outcomes a feature promises, with their evidence.
//!
//! The author lists the outcomes in `scenarios.md`. Tests are named by their
//! flashtrace IDs, so nothing here is syntax of its own for the trace. Whether
//! a test passes is known from its report. Whether it checks the outcome is
//! what a reviewer states, and both are shown apart.
//!
//! `documents` reads the table. `snapshot` is what a review is about, `record`
//! the file with the reviews, `review` compares them, and `approve` records
//! one. `report` holds the result.

mod approve;
mod record;
mod report;
mod review;
mod snapshot;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use crate::approval::{self, Policy};
use crate::documents::{self, Row};
use crate::error::{Error, Result};
use crate::feature::{self, FeatureReport};
use crate::files;
use crate::inputs::Files;
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::trace::{Requirement, Requirements};
use crate::verify::{Declarations, InspectedTag, Inspection, TestReport, TestState};

pub(crate) use approve::ask;
pub use approve::{Preview, confirm, preview, record};
use record::Records;
pub use report::{
    Evidence, Implementation, NamedRequirement, NamedTest, ProjectResult, Reviews, Scenario,
    ScenariosReport,
};
pub use review::{Review, ReviewState};
pub use snapshot::Change;

/// What `specknit.toml` says about reviews.
#[derive(Debug, Clone, Copy, Default)]
pub struct Settings<'a> {
    /// Only a current review counts, not the column Reviewed.
    pub require_current_review: bool,
    /// Set if approvals are enabled.
    pub policy: Option<&'a Policy>,
    /// The IDs of the only requirements whose scenarios matter. A scenario
    /// without a requirement always does.
    pub only: Option<&'a BTreeSet<String>>,
    /// Go on without the reviews, for a caller that found out by
    /// `check_records` that they cannot be read.
    pub ignore_records: bool,
}

/// Whether the reviews of a feature can be read, if it has any.
pub(crate) fn check_records(project: &Project, status: &FeatureReport) -> Result<()> {
    Records::load(project, &reviews_file(status)).map(|_| ())
}

fn reviews_file(status: &FeatureReport) -> String {
    format!("{}/reviews.json", status.feature_directory)
}

/// Read the scenarios of a feature, by default the active one, and the results
/// that the snapshot has.
pub fn scenarios(
    snapshot: &Snapshot,
    feature: Option<&str>,
    settings: Settings,
) -> Result<ScenariosReport> {
    let status = feature::status(&snapshot.project, feature)?;
    let report = of_feature(snapshot, &status, settings)?;
    report.ok_or_else(|| missing(&status))
}

fn missing(status: &FeatureReport) -> Error {
    Error::usage(format!(
        "{}/scenarios.md does not exist; create it with `specknit scenarios setup`",
        status.feature_directory
    ))
}

/// The same with what is loaded already, or `None` if the feature has no
/// `scenarios.md`.
pub(crate) fn of_feature(
    snapshot: &Snapshot,
    status: &FeatureReport,
    settings: Settings,
) -> Result<Option<ScenariosReport>> {
    let context = Context::load(snapshot, status, settings)?;
    let Some(context) = context else {
        return Ok(None);
    };
    let rows = context.rows.iter();
    let rows = rows.filter(|row| settings.only.is_none_or(|only| context.is_about(row, only)));
    let scenarios: Vec<Scenario> = rows.map(|row| context.scenario(row)).collect();
    let prefix = format!("req:{}/", status.group);
    let considered = scenarios
        .iter()
        .filter(|s| s.evidence != Evidence::NotApplicable);
    let considered = considered.filter_map(|s| s.requirement.as_ref());
    let considered: HashSet<&str> = considered.map(|r| r.id.as_str()).collect();
    let named = |item: &Requirement| considered.contains(item.id.as_str());
    let items = context.requirements.items.iter();
    let without = items.filter(|item| item.key.starts_with(&prefix) && !named(item));
    let without = without.map(NamedRequirement::of).collect();
    let reviews = context.compares_reviews().then(|| {
        let obsolete = context.obsolete().map(|review| review.scenario.clone());
        Reviews::new(
            context.reviews_file.clone(),
            context.require_current_review,
            &scenarios,
            obsolete.collect(),
        )
    });
    Ok(Some(ScenariosReport::new(
        status.clone(),
        context.file,
        scenarios,
        without,
        context.inspection.reports.clone(),
        reviews,
    )))
}

/// Everything that is known about the scenarios of a feature.
struct Context<'a> {
    status: &'a FeatureReport,
    dir: PathBuf,
    /// `scenarios.md`, from the root of the project like every path here.
    file: String,
    /// Only its reviews are there.
    is_missing: bool,
    rows: Vec<Row>,
    /// The places in `rows` that name a test, by the test.
    rows_of_test: HashMap<String, Vec<usize>>,
    requirements: &'a Requirements,
    inspection: &'a Inspection,
    declarations: &'a Declarations,
    sources: &'a Files,
    root: PathBuf,
    reviews_file: String,
    /// `None` if there is no such file.
    records: Option<Records>,
    /// Why the records do not count, if the project wants them signed.
    not_approved: Option<String>,
    require_current_review: bool,
}

impl<'a> Context<'a> {
    /// `None` if there is no `scenarios.md`. If it is gone and its reviews are
    /// not, they are reviews of scenarios that do not exist.
    fn load(
        snapshot: &'a Snapshot,
        status: &'a FeatureReport,
        settings: Settings,
    ) -> Result<Option<Self>> {
        let project = &snapshot.project;
        let file = format!("{}/scenarios.md", status.feature_directory);
        let reviews_file = reviews_file(status);
        let records = match settings.ignore_records {
            true => None,
            false => Records::load(project, &reviews_file)?,
        };
        let text = files::read_text_optional(&project.root().join(&file))?;
        let has_reviews = records.as_ref().is_some_and(|all| !all.reviews.is_empty());
        if text.is_none() && !has_reviews {
            return Ok(None);
        }
        let is_missing = text.is_none();
        let rows = text.map(|text| documents::scenarios(&text)).transpose();
        let rows = rows
            .map_err(|reason| Error::usage(format!("{file}: {reason}")))?
            .unwrap_or_default();
        let mut rows_of_test: HashMap<String, Vec<usize>> = HashMap::new();
        for (place, row) in rows.iter().enumerate() {
            for test in &row.tests {
                rows_of_test.entry(test.clone()).or_default().push(place);
            }
        }
        let policy = settings
            .policy
            .filter(|policy| policy.protects(&reviews_file));
        let not_approved = match policy.filter(|_| records.is_some()) {
            Some(_) => not_approved(project, settings.policy, &reviews_file)?,
            None => None,
        };
        Ok(Some(Self {
            dir: project.root().join(&status.feature_directory),
            requirements: snapshot.requirements()?,
            inspection: snapshot.inspection()?,
            declarations: snapshot.declarations()?,
            sources: snapshot.files()?,
            root: project.root().to_path_buf(),
            require_current_review: settings.require_current_review,
            status,
            file,
            is_missing,
            rows,
            rows_of_test,
            reviews_file,
            records,
            not_approved,
        }))
    }
}

// [impl:scenario-review/fr-007#1]
/// Why a protected file is not approved, if it is not.
fn not_approved(project: &Project, policy: Option<&Policy>, file: &str) -> Result<Option<String>> {
    let report = approval::check(project, project.root(), policy, None)?;
    let Some(report) = report else {
        return Ok(None);
    };
    // Only this proves it. The problem need not name the file: it can be that a
    // directory above it is a link.
    if report.approved.iter().any(|approved| approved.path == file) {
        return Ok(None);
    }
    let mut problems = report.problems.iter();
    let problem = problems.find(|problem| {
        problem.path.starts_with(file) || file.starts_with(&format!("{}/", problem.path))
    });
    Ok(Some(match problem {
        Some(problem) => format!("{file} is not approved: {}", problem.line()),
        None => format!("{file} is not approved"),
    }))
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
    fn is_about(&self, row: &Row, only: &BTreeSet<String>) -> bool {
        requirement(self.requirements, &self.status.group, &row.requirement)
            .is_none_or(|item| only.contains(&item.id))
    }

    // [impl:scenarios/fr-003#1]
    fn scenario(&self, row: &Row) -> Scenario {
        let mut notes = Notes::default();
        let requirement = requirement(self.requirements, &self.status.group, &row.requirement);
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
            .flat_map(|id| self.tests(id, requirement, &row.projects, &mut notes))
            .collect();
        let projects = self.projects(row, requirement, &mut notes);
        let answer = row.reviewed.to_ascii_lowercase();
        let reviewed = answer
            .strip_prefix("yes")
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
        let review = self.review(row);
        // [impl:scenario-review/fr-006#1]
        let counts = if self.require_current_review {
            review.as_ref().is_some_and(Review::is_current)
        } else {
            reviewed
        };
        if !counts {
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
            id: Some(row.id.clone()).filter(|id| !id.is_empty()),
            name: row.name.clone(),
            kind: row.kind.clone(),
            line: row.line,
            evidence,
            reviewed,
            review_note: row.reviewed.clone(),
            review,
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

    // [impl:scenarios/fr-004#3]
    /// Every test with this ID. The first one is no answer: which one that is
    /// depends on the names of the files.
    fn tests(
        &self,
        id: &str,
        requirement: Option<&Requirement>,
        projects: &[String],
        notes: &mut Notes,
    ) -> Vec<NamedTest> {
        let key = id.split_once('#').map_or(id, |(key, _)| key);
        let is_key = |other: &str| other.split_once('#').is_some_and(|(other, _)| other == key);
        if let Some(requirement) = requirement
            && !requirement.links.iter().any(|link| link.key() == key)
            && !requirement.missing.iter().any(|need| is_key(need))
        {
            let requirement = &requirement.id;
            notes
                .unclear
                .push(format!("{requirement} does not need {key}"));
        }
        let found: Vec<&InspectedTag> = self.inspection.with_key(key).collect();
        if found.is_empty() {
            notes.open.push(format!("{key} does not exist"));
            return vec![NamedTest {
                id: key.to_string(),
                file: None,
                line: None,
                state: None,
                outdated: false,
            }];
        }
        let is_single = found.len() == 1;
        let tests = found.into_iter().map(|found| {
            let tag = &found.tag;
            let name = match is_single {
                true => key.to_string(),
                false => format!("{key} ({}:{})", tag.file, tag.line),
            };
            let outdated = is_of_another_revision(found, requirement);
            let state = if outdated {
                notes
                    .open
                    .push(format!("{name} was made for another revision"));
                None
            } else {
                let result = Counted::of(found, projects);
                if result.state != TestState::Passed {
                    let mut note = format!("{name}: {}", result.describe());
                    if let Some(reason) = &found.reason {
                        note += &format!(", {reason}");
                    }
                    notes.open.push(note);
                }
                Some(result.state)
            };
            NamedTest {
                id: key.to_string(),
                file: Some(tag.file.clone()),
                line: Some(tag.line),
                state,
                outdated,
            }
        });
        tests.collect()
    }

    // [impl:scenarios/fr-005#3]
    /// The results in each project that the row asks for, or else the settings.
    fn projects(
        &self,
        row: &Row,
        requirement: Option<&Requirement>,
        notes: &mut Notes,
    ) -> Vec<ProjectResult> {
        let named = row.tests.iter().filter_map(|test| test.split('#').next());
        let tags = named.flat_map(|key| self.inspection.with_key(key));
        let tags = tags.filter(|tag| {
            tag.state != TestState::Outdated && !is_of_another_revision(tag, requirement)
        });
        let tags: Vec<_> = tags.collect();
        let demanded: BTreeSet<&String> = tags.iter().flat_map(|tag| &tag.demanded).collect();
        let left_out: Vec<&str> = demanded
            .iter()
            .filter(|project| !row.projects.contains(project))
            .map(|project| project.as_str())
            .collect();
        let named: Vec<&String> = match row.projects.as_slice() {
            [] => demanded.into_iter().collect(),
            projects => projects.iter().collect(),
        };
        if !row.projects.is_empty() && !left_out.is_empty() && row.reason.is_empty() {
            notes.unclear.push(format!(
                "it leaves out {}, which specknit.toml demands; say why in a column Reason",
                left_out.join(", ")
            ));
        }
        let tests: Vec<_> = tags.iter().flat_map(|tag| &tag.tests).collect();
        let mut results = Vec::new();
        for project in named {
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
        let others = row
            .tests
            .iter()
            .filter_map(|test| self.rows_of_test.get(test));
        let others: BTreeSet<usize> = others.flatten().copied().collect();
        let others = others.into_iter().map(|place| &self.rows[place]);
        for other in others.filter(|other| other.line != row.line) {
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

/// Whether a tag was made for another revision than the requirement has now.
/// Without a requirement, nobody can tell.
fn is_of_another_revision(found: &InspectedTag, requirement: Option<&Requirement>) -> bool {
    let tag = &found.tag;
    let mut links = requirement.into_iter().flat_map(|item| &item.links);
    let link = links.find(|link| link.place() == (tag.id.as_str(), tag.file.as_str(), tag.line));
    link.is_some_and(|link| link.outdated)
}

/// Look up `FR-001` of the feature with this group, or an ID.
pub(crate) fn requirement<'a>(
    requirements: &'a Requirements,
    group: &str,
    name: &str,
) -> Option<&'a Requirement> {
    position(requirements, group, name).map(|at| &requirements.items[at])
}

/// Its place in the list of requirements.
pub(crate) fn position(requirements: &Requirements, group: &str, name: &str) -> Option<usize> {
    if name.contains(':') {
        return requirements.position(name);
    }
    requirements.position(&format!("req:{group}/{}", name.to_ascii_lowercase()))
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
        let state = match TestState::of(&tests) {
            // `verify` refuses them for another reason than their results.
            TestState::Passed if found.reason.is_some() => TestState::Unresolved,
            state => state,
        };
        Self {
            state,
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
