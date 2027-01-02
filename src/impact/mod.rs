//! `specknit impact`: what a change of requirements or files can affect.
//!
//! The question can come before a change, about a requirement or a file, or
//! after it, about everything that differs from a Git revision. The answer is
//! advice. `specknit trace` and `specknit verify` give the verdict.

mod joint;
mod report;
mod settings;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::affected;
use crate::bindings::Bindings;
use crate::error::Result;
use crate::git::Comparison;
use crate::review::{self, Compared, ReviewReport, State};
use crate::snapshot::Snapshot;
use crate::trace::{Direction, Graph, Requirements, Traversal, is_test};

pub use joint::{Code as JointCode, Finding as JointFinding, JointChanges, What, joint};
pub use report::{Affected, Basis, Changed, ImpactReport, Reason, TestToReview};
pub use settings::{FileKind, Settings, has_form_of_document};

/// What changes, or what would.
#[derive(Debug, Clone)]
pub enum Change {
    /// IDs, as for `specknit query`.
    Requirements(Vec<String>),
    Files(Vec<PathBuf>),
    /// The working tree since the merge base with this revision.
    Since(String),
}

// [impl:impact/fr-001#1]
/// What relies on the change, and which tests to look at.
pub fn impact(
    snapshot: &Snapshot,
    cwd: &Path,
    change: &Change,
    depth: Option<usize>,
    settings: &Settings,
) -> Result<ImpactReport> {
    let (project, requirements) = (&snapshot.project, snapshot.requirements()?);
    match change {
        Change::Requirements(names) => {
            let mut changed = Seeds::new();
            for name in names {
                for index in requirements.named(name)? {
                    changed.entry(index).or_default().insert(Reason::Named);
                }
            }
            let effect = Effect::new(requirements, &requirements.graph, changed, depth);
            Ok(effect.report(None, Vec::new()))
        }
        Change::Files(files) => {
            let files = files.iter();
            let files = files.map(|file| requirements.file(project, cwd, file));
            let files = files.collect::<Result<BTreeSet<_>>>()?;
            let mut changed = linked_to(requirements, |file| files.contains(file));
            for (index, item) in requirements.items.iter().enumerate() {
                if files.contains(&item.file) {
                    let file = item.file.clone();
                    let reasons = changed.entry(index).or_default();
                    reasons.insert(Reason::Document { file });
                }
            }
            let bindings = Bindings::load(project)?;
            for file in &files {
                for (key, bound) in bindings.of(file) {
                    for index in with_key(requirements, key) {
                        let reasons = changed.entry(index).or_default();
                        reasons.insert(Reason::Bound(bound.clone()));
                    }
                }
            }
            // One that names an unknown requirement leads nowhere.
            let is_bound = |file: &str| {
                let mut keys = bindings.of(file).map(|(key, _)| key);
                keys.any(|key| with_key(requirements, key).next().is_some())
            };
            let is_untraced = |file: &&String| {
                !is_bound(file)
                    && !requirements.tags.iter().any(|tag| tag.file == **file)
                    && !requirements.items.iter().any(|item| item.file == **file)
            };
            let untraced = files.iter().filter(is_untraced).cloned().collect();
            let effect = Effect::new(requirements, &requirements.graph, changed, depth);
            Ok(effect.report(None, untraced))
        }
        Change::Since(base) => {
            let comparison = Comparison::new(project, base)?;
            let compared = affected::compare(snapshot, comparison)?;
            let Compared { review, graph, .. } = &compared;
            let effect = of_review(requirements, review, graph, depth);
            let sides = [snapshot, &compared.before].map(Snapshot::workspace);
            let is_in_package = |file: &str| {
                sides.iter().any(|side| match side {
                    Ok(side) => side.iter().any(|side| side.package_of(file).is_some()),
                    // More files to look at are better than a missing one.
                    Err(_) => true,
                })
            };
            let untraced = unlinked_files(review, requirements, |file| {
                let is_bound = review.bound.values().flatten().any(|b| b.file == file);
                is_bound || settings.kind(file, || is_in_package(file)) == FileKind::Document
            });
            let together = joint(snapshot, &compared).unwrap_or_else(|error| {
                let reason = error.to_string();
                JointChanges::unknown(base, reason.lines().next().unwrap_or_default().to_string())
            });
            Ok(ImpactReport {
                joint_changes: Some(together),
                ..effect.report(Some(review), untraced)
            })
        }
    }
}

// [impl:test-plan/fr-003#2]
/// Changed files, apart from documents, that have no tag and had none that is
/// gone.
pub fn unlinked_files(
    review: &ReviewReport,
    requirements: &Requirements,
    is_document: impl Fn(&str) -> bool,
) -> Vec<String> {
    let is_linked = |file: &String| {
        let mut removed = review.changes.iter().flat_map(|c| &c.removed_evidence);
        requirements.tags.iter().any(|tag| tag.file == *file)
            || removed.any(|evidence| evidence.file == *file)
    };
    let files = review.comparison.changed_files.keys();
    let files = files.filter(|file| !is_document(file) && !is_linked(file));
    files.cloned().collect()
}

/// The items that a change is about, by their index in the graph.
type Seeds = BTreeMap<usize, BTreeSet<Reason>>;

/// The items with code or a test in one of the files.
fn linked_to(requirements: &Requirements, is_changed: impl Fn(&str) -> bool) -> Seeds {
    let mut seeds = Seeds::new();
    for (index, item) in requirements.items.iter().enumerate() {
        for link in item.links.iter().filter(|link| is_changed(&link.file)) {
            let (id, file) = (link.id.clone(), link.file.clone());
            let reason = if link.is_test() {
                Reason::Test { id, file }
            } else {
                Reason::Code { id, file }
            };
            seeds.entry(index).or_default().insert(reason);
        }
    }
    seeds
}

/// The items with an ID, whatever their revision.
fn with_key(requirements: &Requirements, key: &str) -> impl Iterator<Item = usize> {
    let items = requirements.items.iter().enumerate();
    let items = items.filter(move |(_, item)| item.key == key);
    items.map(|(index, _)| index)
}

/// The effect of what `review` found. `graph` is that of both sides.
pub fn of_review<'a>(
    requirements: &'a Requirements,
    review: &ReviewReport,
    graph: &'a Graph,
    depth: Option<usize>,
) -> Effect<'a> {
    let files = &review.comparison.changed_files;
    let mut changed = linked_to(requirements, |file| files.contains_key(file));
    for change in &review.changes {
        let current = change.current();
        let key = current.id.split_once('#').map_or("", |(key, _)| key);
        let defined = graph.defined_at(&current.id, &current.file, current.line);
        let defined = defined.filter(|&index| index < requirements.items.len());
        let Some(index) = defined.or_else(|| graph.position(key)) else {
            continue;
        };
        let reasons = changed.entry(index).or_default();
        if change.kind != review::Kind::Evidence {
            reasons.insert(Reason::Definition {
                change: change.kind,
            });
        }
        let removed = change.removed_evidence.iter();
        reasons.extend(removed.map(|evidence| Reason::RemovedEvidence {
            id: evidence.id.clone(),
            file: evidence.file.clone(),
        }));
    }
    for (key, bound) in &review.bound {
        for index in with_key(requirements, key) {
            let reasons = changed.entry(index).or_default();
            reasons.extend(bound.iter().cloned().map(Reason::Bound));
        }
    }
    for (key, bindings) in &review.rebound {
        for index in with_key(requirements, key) {
            let reasons = changed.entry(index).or_default();
            reasons.extend(bindings.iter().cloned().map(Reason::Binding));
        }
    }
    let mut effect = Effect::new(requirements, graph, changed, depth);
    // Tests that a removed requirement or need left behind.
    for change in &review.changes {
        let left = change.evidence.iter();
        let left = left.filter(|e| e.state == State::Unlinked && is_test(&e.id));
        for evidence in left {
            let basis = Basis::Explicit;
            let (id, file) = (evidence.id.clone(), evidence.file.clone());
            let by = change.current().id.clone();
            effect.add_test((id, file, evidence.line), by, basis, true);
        }
    }
    effect
}

/// ID, file and line.
type Place = (String, String, usize);

/// What follows from a change, by index.
pub struct Effect<'a> {
    requirements: &'a Requirements,
    graph: &'a Graph,
    changed: Seeds,
    /// Everything that relies on the changed items, themselves included.
    pub reached: Traversal,
    /// Those that are reached from an item whose definition changes.
    explicit: BTreeSet<usize>,
    tests: BTreeMap<Place, TestToReview>,
}

impl<'a> Effect<'a> {
    // [impl:impact/fr-002#1]
    fn new(
        requirements: &'a Requirements,
        graph: &'a Graph,
        changed: Seeds,
        depth: Option<usize>,
    ) -> Self {
        let walk = |wanted: fn(&Reason) -> bool| {
            let seeds = changed.iter();
            let seeds = seeds.filter(|(_, reasons)| reasons.iter().any(wanted));
            let seeds: Vec<usize> = seeds.map(|(&index, _)| index).collect();
            graph.traverse(&seeds, Direction::Downstream, depth)
        };
        let reached = walk(Reason::has_effect);
        let explicit = walk(|reason| reason.basis() == Basis::Explicit);
        let explicit = explicit.nodes.iter().map(|reached| reached.index);
        let mut effect = Self {
            requirements,
            graph,
            explicit: explicit.collect(),
            tests: BTreeMap::new(),
            reached,
            changed,
        };
        let own = effect.changed.keys().map(|&index| (index, true));
        let others = effect.dependents().map(|(index, _)| (index, false));
        let all: Vec<_> = own.chain(others).collect();
        for (index, is_changed) in all {
            // A removed item has no links any more.
            let Some(item) = requirements.items.get(index) else {
                continue;
            };
            let basis = effect.basis(index);
            for link in item.links.iter().filter(|link| link.is_test()) {
                let place = (link.id.clone(), link.file.clone(), link.line);
                effect.add_test(place, item.id.clone(), basis, is_changed);
            }
        }
        effect
    }

    /// The items that rely on a change, with their distance. One of which only
    /// a test changes itself is among them.
    pub fn dependents(&self) -> impl Iterator<Item = (usize, usize)> {
        let nodes = self.reached.nodes.iter();
        let nodes = nodes.map(|reached| (reached.index, reached.depth));
        nodes.filter(|(index, _)| {
            let reasons = self.changed.get(index);
            !reasons.is_some_and(|reasons| reasons.iter().any(Reason::has_effect))
        })
    }

    fn basis(&self, index: usize) -> Basis {
        if self.explicit.contains(&index) {
            Basis::Explicit
        } else {
            Basis::Possible
        }
    }

    // [impl:impact/fr-004#1]
    fn add_test(&mut self, place: Place, requirement: String, basis: Basis, is_direct: bool) {
        let (id, file, line) = place.clone();
        let test = self.tests.entry(place).or_insert(TestToReview {
            id,
            file,
            line,
            requirements: BTreeSet::new(),
            basis,
            direct: is_direct,
        });
        test.requirements.insert(requirement);
        test.basis = test.basis.min(basis);
        test.direct |= is_direct;
    }

    // [impl:impact/fr-005#1]
    fn report(self, review: Option<&ReviewReport>, untraced_files: Vec<String>) -> ImpactReport {
        let changed = self.changed.iter().map(|(&index, reasons)| Changed {
            node: self.graph.node(index).clone(),
            basis: reasons
                .iter()
                .map(Reason::basis)
                .min()
                .unwrap_or(Basis::Possible),
            reasons: reasons.iter().cloned().collect(),
        });
        let changed: Vec<Changed> = changed.collect();
        let affected = self.dependents().map(|(index, depth)| Affected {
            node: self.graph.node(index).clone(),
            depth,
            basis: self.basis(index),
        });
        let affected: Vec<Affected> = affected.collect();
        ImpactReport::new(
            review.map(|review| review.comparison.clone()),
            changed,
            affected,
            self.reached,
            self.graph.removed_links(),
            self.tests.into_values().collect(),
            untraced_files,
        )
    }

    /// The tests of the requirements that rely on a change, with the
    /// requirement.
    pub fn dependent_tests(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        let items = self.dependents();
        let items = items.filter_map(|(index, _)| self.requirements.items.get(index));
        items.flat_map(|item| {
            let tests = item.links.iter().filter(|link| link.is_test());
            tests.map(|test| (item.id.as_str(), test.id.as_str(), test.file.as_str()))
        })
    }

    /// Everything that the change is about, with its reasons.
    pub fn reasons(&self) -> impl Iterator<Item = (usize, &Reason)> {
        let seeds = self.changed.iter();
        seeds.flat_map(|(&index, reasons)| reasons.iter().map(move |reason| (index, reason)))
    }

    /// The definitions that the change is about, apart from those of which only
    /// a test is touched. A test says nothing about other tests.
    pub fn changed(&self) -> impl Iterator<Item = usize> {
        let seeds = self.changed.iter();
        let seeds = seeds.filter(|(_, reasons)| reasons.iter().any(Reason::has_effect));
        seeds.map(|(&index, _)| index)
    }
}
