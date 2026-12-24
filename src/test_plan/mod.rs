//! `specknit tests`: a focused test run for the current change.
//!
//! The selection follows trace links and dependencies between packages, which
//! is a guess about what a change can break. So the report keeps both apart,
//! calls itself partial, and leaves the verdict to `specknit verify`.

mod commands;
mod report;

use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;
use crate::git::{Change, Comparison};
use crate::impact;
use crate::project::Project;
use crate::review::{self, Compared, is_document};
use crate::runners::Registry;
use crate::trace::{Requirements, is_test};
use crate::verify::{Input, inspect};
use crate::workspace::Workspace;

pub use report::{Check, FullSuite, Reason, Scope, SelectedPackage, SuggestedCommand, TestPlan};

/// Requirements and the tests for them.
type Links = BTreeMap<String, BTreeSet<String>>;

/// A test to run because of a requirement.
struct LinkedTest<'a> {
    requirement: &'a str,
    test: &'a str,
    file: &'a str,
    /// The requirement did not change, but relies on one that did.
    is_dependent: bool,
}

/// Plan the tests for what changed since the merge base with `base`, and look
/// at the results that `inputs` name.
pub fn plan(
    project: &Project,
    base: &str,
    runners: &Registry,
    inputs: &[Input],
) -> Result<TestPlan> {
    let comparison = Comparison::new(project, base)?;
    let requirements = Requirements::load(project)?;
    let Compared { review, graph } = review::compare(project, comparison, &requirements)?;
    let effect = impact::of_review(&requirements, &review, &graph, None);
    let workspace = Workspace::load(project)?;
    let inspection = inspect(project, runners, inputs)?;

    let files = &review.comparison.changed_files;
    let sources = files.keys().map(String::as_str);
    let sources: BTreeSet<&str> = sources.filter(|file| !is_document(file)).collect();
    let unlinked = review::unlinked_files(&review, &requirements);

    // Requirements whose text or code changed, and why tests are uncertain.
    let mut uncertain = Vec::new();
    let mut tests: Vec<LinkedTest> = Vec::new();
    for index in effect.changed() {
        // A removed one is below.
        let Some(item) = requirements.items.get(index) else {
            continue;
        };
        let before = tests.len();
        let linked = item.links.iter().filter(|link| link.is_test());
        tests.extend(linked.map(|link| LinkedTest {
            requirement: &item.id,
            test: &link.id,
            file: &link.file,
            is_dependent: false,
        }));
        if tests.len() == before {
            uncertain.push(format!("{} changed and has no linked test", item.id));
        }
    }
    let dependent = effect.dependent_tests();
    tests.extend(dependent.map(|(requirement, test, file)| LinkedTest {
        requirement,
        test,
        file,
        is_dependent: true,
    }));

    // Tests that a removed requirement or need left behind.
    for change in &review.changes {
        let before = tests.len();
        let left = change.evidence.iter();
        let left = left.filter(|e| e.state == review::State::Unlinked && is_test(&e.id));
        tests.extend(left.map(|evidence| LinkedTest {
            requirement: &change.current().id,
            test: &evidence.id,
            file: &evidence.file,
            is_dependent: false,
        }));
        // If the evidence went as well, its files are among the changed ones.
        let is_removed = change.kind == review::Kind::Removed;
        if is_removed && tests.len() == before && change.removed_evidence.is_empty() {
            let id = &change.current().id;
            uncertain.push(format!("{id} was removed and has no linked test"));
        }
    }

    let packages = match &workspace {
        Some(workspace) => select(workspace, &sources, &tests, &mut uncertain),
        None => {
            uncertain.push(
                "the project is no pnpm workspace, so there are no packages to select".into(),
            );
            Vec::new()
        }
    };
    let deleted = |file: &&str| files.get(*file) == Some(&Change::Deleted);
    if let Some(manifest) = sources
        .iter()
        .find(|file| deleted(file) && file.ends_with("package.json"))
    {
        uncertain.push(format!(
            "{manifest} was deleted, so its consumers are unknown"
        ));
    }
    let packages = report::with_reports(packages, &inspection.reports);
    let (commands, suite) = commands::suggest(workspace.as_ref(), &packages, &mut uncertain);
    let recommended = !uncertain.is_empty() && !files.is_empty();
    Ok(TestPlan::new(
        review.comparison,
        packages,
        commands,
        unlinked,
        FullSuite {
            recommended,
            reasons: uncertain,
            command: suite,
        },
        inspection,
        workspace.as_ref(),
    ))
}

// [impl:test-plan/fr-002#2]
fn select(
    workspace: &Workspace,
    changed: &BTreeSet<&str>,
    tests: &[LinkedTest],
    uncertain: &mut Vec<String>,
) -> Vec<SelectedPackage> {
    let mut files: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for file in changed {
        match workspace.package_of(file) {
            Some(package) => files
                .entry(&package.name)
                .or_default()
                .push(file.to_string()),
            None => uncertain.push(format!("{file} changed and is in no package")),
        }
    }
    let mut links: BTreeMap<(&str, bool), Links> = BTreeMap::new();
    for LinkedTest {
        requirement,
        test,
        file,
        is_dependent,
    } in tests
    {
        match workspace.package_of(file) {
            Some(package) => {
                let links = links.entry((&package.name, *is_dependent)).or_default();
                let tests = links.entry(requirement.to_string()).or_default();
                tests.insert(test.to_string());
            }
            None => uncertain.push(format!("{test} in {file} is in no package")),
        }
    }
    // Who uses a changed package, directly or through others.
    let mut consumers: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut affected: BTreeSet<&str> = files.keys().copied().collect();
    loop {
        let before = affected.len();
        for package in &workspace.packages {
            let used = package.dependencies.iter();
            let used: Vec<_> = used
                .filter(|name| affected.contains(name.as_str()))
                .collect();
            if !used.is_empty() {
                let entry = consumers.entry(&package.name).or_default();
                entry.extend(used.into_iter().cloned());
                affected.insert(&package.name);
            }
        }
        if affected.len() == before {
            break;
        }
    }
    let mut selected = Vec::new();
    for package in &workspace.packages {
        let name = package.name.as_str();
        let mut reasons = Vec::new();
        if let Some(files) = files.remove(name) {
            reasons.push(Reason::Changed { files });
        }
        let mut linked = |is_dependent| {
            let links = links.remove(&(name, is_dependent))?;
            let tests = links.values().flatten().cloned().collect::<BTreeSet<_>>();
            let requirements: Vec<_> = links.into_keys().collect();
            Some((requirements, tests.into_iter().collect::<Vec<_>>()))
        };
        if let Some((requirements, tests)) = linked(false) {
            reasons.push(Reason::Linked {
                requirements,
                tests,
            });
        }
        let scope = if reasons.is_empty() {
            Scope::Affected
        } else {
            Scope::Direct
        };
        if let Some((requirements, tests)) = linked(true) {
            reasons.push(Reason::Relies {
                requirements,
                tests,
            });
        }
        if let Some(packages) = consumers.remove(name) {
            reasons.push(Reason::DependsOn {
                packages: packages.into_iter().collect(),
            });
        }
        if !reasons.is_empty() {
            selected.push(SelectedPackage {
                name: name.to_string(),
                dir: package.dir.clone(),
                scope,
                reasons,
                scripts: test_scripts(&package.scripts),
                reports: Vec::new(),
            });
        }
    }
    selected
}

/// The script `test`, or else those with names such as `test:unit`.
fn test_scripts(scripts: &BTreeSet<String>) -> Vec<String> {
    let named = |script: &&String| script.as_str() == "test";
    if let Some(script) = scripts.iter().find(named) {
        return vec![script.clone()];
    }
    let scripts = scripts.iter().filter(|script| script.starts_with("test:"));
    scripts.cloned().collect()
}
