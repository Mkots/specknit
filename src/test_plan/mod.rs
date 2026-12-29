//! `specknit tests`: a focused test run for the current change.
//!
//! The selection follows trace links and dependencies between packages, which
//! is a guess about what a change can break. So the report keeps both apart,
//! calls itself partial, and leaves the verdict to `specknit verify`.

mod commands;
mod execution;
mod report;
mod repository;

use std::collections::{BTreeMap, BTreeSet};

use crate::affected::{self, Sources};
use crate::config::Config;
use crate::error::Result;
use crate::git::{self, Change, Comparison};
use crate::impact::{self, FileKind};
use crate::review::{self, Compared};
use crate::snapshot::Snapshot;
use crate::trace::{Requirements, is_test};
use execution::{Execution, Extent, Planner, State, Wanted};
use repository::Repository;

pub use commands::quote;
pub use report::{FullSuite, Reason, Scope, SelectedPackage, TestPlan};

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
/// at the results that the snapshot has.
pub fn plan(snapshot: &Snapshot, base: &str, config: &Config) -> Result<TestPlan> {
    let comparison = Comparison::new(&snapshot.project, base)?;
    let requirements = snapshot.requirements()?;
    let compared = affected::compare(snapshot, comparison)?;
    let selection = affected::select(snapshot, &compared, &config.impact)?;
    let Compared { review, graph, .. } = compared;
    let effect = impact::of_review(requirements, &review, &graph, None);
    let workspace = snapshot.workspace()?;
    let reports = &config.verify.reports;
    let repository = workspace.map(|w| Repository::new(&snapshot.project, w, reports));
    let repository = repository.transpose()?;
    let inspection = snapshot.inspection()?;

    let files = &review.comparison.changed_files;
    let sources = &selection.sources;
    let unlinked =
        impact::unlinked_files(&review, requirements, |file| !sources.contains_key(file));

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
    let ids = selection.requirements.keys().cloned().collect();
    let needed = affected::test_files(snapshot, &ids)?;
    let packages = match &repository {
        Some(repository) => {
            let mut packages = select(repository, sources, &tests, &mut uncertain);
            let is_needed = |file: &str| needed.contains(file);
            add_needed(
                repository,
                requirements,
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
    let tagged = requirements.tags.iter().filter(|tag| tag.is_test());
    let tagged: BTreeSet<String> = tagged.map(|tag| tag.file.clone()).collect();
    if let Some(repository) = &repository {
        uncertain.extend(without_a_script(repository, &packages, &tagged));
    }
    let mut seen = BTreeSet::new();
    uncertain.retain(|reason| seen.insert(reason.clone()));
    let packages = report::with_reports(packages, &inspection.reports);
    let recommended = !uncertain.is_empty() && !files.is_empty();

    let head = git::head(&snapshot.project)?;
    let is_removed = |change: &review::RequirementChange| {
        change.kind == review::Kind::Removed && change.current().id.starts_with("req:")
    };
    // Without packages everything is uncertain, a change of a document as well.
    let scope = if recommended && (repository.is_some() || !sources.is_empty()) {
        Extent::Full
    } else if !ids.is_empty() {
        Extent::Affected
    } else if review.changes.iter().any(is_removed) {
        Extent::OnlyRemoved
    } else {
        Extent::NoImpact
    };
    let state = match scope {
        Extent::NoImpact | Extent::OnlyRemoved if packages.is_empty() => State::Nothing,
        _ => State::Ready,
    };
    let mut execution = Execution::new(
        state,
        scope,
        [review.comparison.merge_base.clone(), head.clone()],
        !git::changed_since(&snapshot.project, &head)?.is_empty(),
        selection.requirements,
        match scope {
            Extent::Full => uncertain.clone(),
            _ => Vec::new(),
        },
    );
    match &repository {
        Some(repository) => {
            let planner = Planner {
                repository,
                runners: snapshot.runners,
                tagged: &tagged,
            };
            let wanted = Wanted {
                packages: packages.iter().map(|p| p.dir.as_str()).collect(),
                tests: &needed,
            };
            execution.resolve(&planner, &wanted);
        }
        None if state == State::Nothing => {}
        None => execution.unresolved(vec![format!(
            "{}; run all its tests, and `specknit gate` without `--base`",
            affected::NO_PACKAGES
        )]),
    }
    let suite = repository.as_ref().map(commands::full_suite);
    let commands = repository.as_ref().map(|r| commands::suggest(r, &packages));
    let (checks, summary) = report::checks(inspection, workspace, &packages);
    Ok(TestPlan {
        partial: true,
        comparison: review.comparison,
        packages,
        commands: commands.unwrap_or_default(),
        unlinked_changes: unlinked,
        full_suite: FullSuite {
            recommended,
            reasons: uncertain,
            command: suite.iter().flatten().next().cloned(),
            commands: suite.unwrap_or_default(),
        },
        reports: inspection.reports.clone(),
        checks,
        summary,
        execution,
    })
}

/// Why the tests of a selected package cannot run. One without any tests is
/// complete without a script.
fn without_a_script(
    repository: &Repository,
    packages: &[SelectedPackage],
    tagged: &BTreeSet<String>,
) -> Vec<String> {
    let workspace = repository.workspace;
    let of = |file: &str| workspace.package_of(file).map(|package| &package.dir);
    let is_tested = |package: &&SelectedPackage| {
        let sources = &repository.sources;
        let mut dirs = sources.iter().filter_map(|source| source.package);
        dirs.any(|found| found.dir == package.dir)
            || tagged.iter().any(|file| of(file) == Some(&package.dir))
    };
    let packages = packages.iter().filter(|package| package.scripts.is_empty());
    let reasons = packages
        .filter(is_tested)
        .map(|package| format!("{} has no script for its tests", package.name));
    reasons.collect()
}

// [impl:test-plan/fr-002#3]
fn select(
    repository: &Repository,
    changed: &Sources,
    tests: &[LinkedTest],
    uncertain: &mut Vec<String>,
) -> Vec<SelectedPackage> {
    let workspace = repository.workspace;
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
                scripts: repository.scripts(package),
                reports: Vec::new(),
            });
        }
    }
    selected
}

/// Add the packages that only have tests which the gate needs, such as those of
/// a scenario of a selected requirement.
fn add_needed(
    repository: &Repository,
    requirements: &Requirements,
    ids: &BTreeSet<String>,
    is_needed: impl Fn(&str) -> bool,
    packages: &mut Vec<SelectedPackage>,
    uncertain: &mut Vec<String>,
) {
    let workspace = repository.workspace;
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
            scripts: repository.scripts(package),
            reports: Vec::new(),
        });
    }
    let position = |name: &str| workspace.packages.iter().position(|p| p.name == name);
    packages.sort_by_key(|package| position(&package.name));
}
