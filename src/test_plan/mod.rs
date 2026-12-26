//! `specknit tests`: a focused test run for the current change.
//!
//! The selection follows trace links and dependencies between packages, which
//! is a guess about what a change can break. So the report keeps both apart,
//! calls itself partial, and leaves the verdict to `specknit verify`.

mod commands;
mod report;

use std::collections::{BTreeMap, BTreeSet};

use crate::affected::{self, Sources};
use crate::error::Result;
use crate::git::{Change, Comparison};
use crate::impact::{self, FileKind, Settings};
use crate::inputs::{Declared, Files};
use crate::project::Project;
use crate::review::{self, Compared};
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
    declared: &[Declared],
    settings: &Settings,
) -> Result<TestPlan> {
    let comparison = Comparison::new(project, base)?;
    let requirements = Requirements::load(project)?;
    let compared = affected::compare(project, comparison, &requirements)?;
    let files = Files::new(project, &requirements, declared);
    let selection = affected::select(
        project,
        &requirements,
        &compared,
        &files,
        declared,
        settings,
    )?;
    let Compared { review, graph, .. } = compared;
    let effect = impact::of_review(&requirements, &review, &graph, None);
    let workspace = Workspace::load(project)?;
    let inspection = inspect(project, runners, inputs)?;

    let files = &review.comparison.changed_files;
    let sources = &selection.sources;
    let unlinked =
        impact::unlinked_files(&review, &requirements, |file| !sources.contains_key(file));

    // Requirements whose text or code changed, and why tests are uncertain.
    let mut uncertain = selection.fallback;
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

    // [impl:affected/fr-007#1]
    // The gate evaluates every test of a selected requirement.
    let ids = selection.requirements.into_keys().collect();
    let needed = affected::test_files(project, &requirements, &ids)?;
    let packages = match &workspace {
        Some(workspace) => {
            let mut packages = select(workspace, sources, &tests, &mut uncertain);
            let is_needed = |file: &str| needed.contains(file);
            add_needed(
                workspace,
                &requirements,
                &ids,
                is_needed,
                &mut packages,
                &mut uncertain,
            );
            packages
        }
        None => {
            uncertain.push(affected::NO_PACKAGES.to_string());
            Vec::new()
        }
    };
    let deleted = |file: &&String| files.get(*file) == Some(&Change::Deleted);
    if let Some(manifest) = sources
        .keys()
        .find(|file| deleted(file) && file.ends_with("package.json"))
    {
        uncertain.push(format!(
            "{manifest} was deleted, so its consumers are unknown"
        ));
    }
    let mut seen = BTreeSet::new();
    uncertain.retain(|reason| seen.insert(reason.clone()));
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

// [impl:test-plan/fr-002#3]
fn select(
    workspace: &Workspace,
    changed: &Sources,
    tests: &[LinkedTest],
    uncertain: &mut Vec<String>,
) -> Vec<SelectedPackage> {
    let mut files: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut declared: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
    for (file, kind) in changed {
        match workspace.package_of(file) {
            Some(package) => {
                let name = package.name.as_str();
                files.entry(name).or_default().push(file.clone());
                if let Some(declaration) = kind.declaration() {
                    let declared = declared.entry(name).or_default();
                    declared.insert(file.clone(), declaration);
                }
            }
            // The selection has a reason for it already.
            None if matches!(kind, FileKind::GlobalInput(_)) => {}
            None => uncertain.push(affected::in_no_package(file, kind)),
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
            let declared = declared.remove(name).unwrap_or_default();
            reasons.push(Reason::Changed { files, declared });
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

/// Add the packages that only have tests which the gate needs, such as those of
/// a scenario of a selected requirement.
fn add_needed(
    workspace: &Workspace,
    requirements: &Requirements,
    ids: &BTreeSet<String>,
    is_needed: impl Fn(&str) -> bool,
    packages: &mut Vec<SelectedPackage>,
    uncertain: &mut Vec<String>,
) {
    let mut missing: BTreeMap<&str, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for tag in requirements.tags.iter().filter(|tag| tag.is_test()) {
        if !is_needed(&tag.file) {
            continue;
        }
        let Some(package) = workspace.package_of(&tag.file) else {
            uncertain.push(format!("{} in {} is in no package", tag.id, tag.file));
            continue;
        };
        if packages.iter().any(|known| known.name == package.name) {
            continue;
        }
        let (items, tests) = missing.entry(&package.name).or_default();
        tests.insert(tag.id.clone());
        let linked = requirements.items.iter().filter(|item| {
            ids.contains(&item.id) && item.links.iter().any(|link| link.place() == tag.place())
        });
        items.extend(linked.map(|item| item.id.clone()));
    }
    for package in &workspace.packages {
        let Some((requirements, tests)) = missing.remove(package.name.as_str()) else {
            continue;
        };
        packages.push(SelectedPackage {
            name: package.name.clone(),
            dir: package.dir.clone(),
            scope: Scope::Affected,
            reasons: vec![Reason::Relies {
                requirements: requirements.into_iter().collect(),
                tests: tests.into_iter().collect(),
            }],
            scripts: test_scripts(&package.scripts),
            reports: Vec::new(),
        });
    }
    let position = |name: &str| workspace.packages.iter().position(|p| p.name == name);
    packages.sort_by_key(|package| position(&package.name));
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
