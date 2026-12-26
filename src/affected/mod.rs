//! Which requirements a change can affect, for the gate and for the plan of a
//! test run.
//!
//! The smallest unit is a package: inside of one nobody can prove that a file
//! does not matter for a test. The packages that depend on a changed one follow
//! from the manifests, and `reach` adds what imports say. Both sides of the
//! comparison count, so that something deleted still has its consumers.
//!
//! In doubt the selection gets larger. If nothing bounds the change, there is
//! a fallback to everything, with the reason.

mod reach;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::Path;

use serde::Serialize;

use crate::bindings::{Bound, Rebound};
use crate::documents;
use crate::error::Result;
use crate::feature;
use crate::files::read_text_optional;
use crate::git::Comparison;
use crate::impact::{self, FileKind, Settings};
use crate::inputs::Declared;
use crate::project::Project;
use crate::review::{self, Compared, Kind};
use crate::scenarios;
use crate::snapshot::Snapshot;
use crate::trace::{Direction, Graph, Link, Requirements};
use crate::workspace::Workspace;
use reach::Reach;

/// Binary formats that nothing here reads. They still count as changed.
const MEDIA: [&str; 18] = [
    "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "bmp", "woff", "woff2", "ttf", "otf",
    "mp3", "mp4", "webm", "pdf", "zip", "gz",
];

/// What a feature has beside its requirements that the gate looks at.
const DOCUMENTS: [&str; 3] = ["scenarios.md", "edges.md", "reviews.json"];

/// The requirements to look at.
#[derive(Debug, Default)]
pub struct Selection {
    /// By ID, each with at least one reason.
    pub requirements: BTreeMap<String, Vec<Reason>>,
    /// Why everything has to be looked at instead, if it has.
    pub fallback: Vec<String>,
    /// The changed files that are no documents.
    pub sources: Sources,
}

/// Changed files with what the settings say about them.
pub type Sources = BTreeMap<String, FileKind>;

/// Why a requirement is selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// Its text, revision or needs.
    Definition { change: Kind },
    /// Code or a test lost its tag, or went with it.
    RemovedLink { id: String, file: String },
    /// A binding says that a changed file belongs to it.
    Bound(Bound),
    /// `bindings.toml` says something else about it than before.
    Binding(Rebound),
    /// Scenarios, edge cases or reviews of its feature.
    Document { file: String },
    /// Its code or a test is or relies on a changed file. The way starts at
    /// the former and ends at the latter.
    File { way: Vec<String> },
    /// Its code or a test is in a changed package, or in one that depends on
    /// it. The way ends at the changed package.
    Package {
        way: Vec<String>,
        file: String,
        /// The setting that makes the file count.
        #[serde(skip_serializing_if = "Option::is_none")]
        declared: Option<String>,
    },
    /// Code or a test leads to an import that nobody can resolve.
    Unresolved { way: Vec<String> },
    /// The test is outside of all packages, so any of them can matter.
    NoPackage { id: String, file: String },
    /// It relies on another selected requirement, the last one of the way.
    Relies { way: Vec<String> },
}

impl Reason {
    pub fn text(&self) -> String {
        match self {
            Self::Definition { change } => format!("its definition: {}", change.label()),
            Self::RemovedLink { id, file } => format!("{id} was removed from {file}"),
            Self::Document { file } => format!("{file} changed"),
            Self::Bound(bound) => format!("{} changed, which {}", bound.file, bound.claim()),
            Self::Binding(binding) => binding.text(),
            Self::File { way } if way.len() == 1 => format!("{} changed", way[0]),
            Self::File { way } => format!("relies on a changed file: {}", way.join(" → ")),
            Self::Package {
                way,
                file,
                declared,
            } => {
                let declared = declared.iter().map(|declared| format!(", {declared}"));
                let declared: String = declared.collect();
                if let [package] = &way[..] {
                    format!("{file} changed in its package {package}{declared}")
                } else {
                    let way = way.join(" → ");
                    format!("depends on a package with a change: {way} ({file}{declared})")
                }
            }
            Self::Unresolved { way } => {
                format!("has an import that cannot be resolved: {}", way.join(" → "))
            }
            Self::NoPackage { id, file } => format!("{id} in {file} is in no package"),
            Self::Relies { way } => format!("relies on another one: {}", way.join(" → ")),
        }
    }
}

/// Compare with everything that the selection needs of the base.
pub fn compare(snapshot: &Snapshot, comparison: Comparison) -> Result<Compared> {
    let is_wanted = |file: &Path| {
        let extension = file.extension().unwrap_or_default().to_string_lossy();
        !MEDIA.contains(&extension.to_ascii_lowercase().as_str())
    };
    review::compare(snapshot, comparison, is_wanted)
}

/// What the change of `compared` can affect. `declared` is what the settings say about their inputs, and `settings` what a
/// change of them means.
pub fn select(
    snapshot: &Snapshot,
    compared: &Compared,
    declared: &[Declared],
    settings: &Settings,
) -> Result<Selection> {
    let changed = &compared.review.comparison.changed_files;
    let (project, requirements) = (&snapshot.project, snapshot.requirements()?);
    let packages = Packages::load(snapshot, &compared.before)
        .map_err(|error| compared.base.describe(error))?;
    let sources = changed.keys().filter_map(|file| {
        let kind = settings.kind(file, || packages.of(file).is_some());
        (kind != FileKind::Document).then(|| (file.clone(), kind))
    });
    let sources: Sources = sources.collect();
    let mut selection = Selection {
        fallback: fallback(&packages, &sources),
        sources,
        ..Selection::default()
    };
    if let Some(error) = &compared.unknown_bindings {
        let reason = format!("the bindings of the base are unknown: {error}");
        selection.fallback.push(reason);
    }
    if !selection.fallback.is_empty() {
        return Ok(selection);
    }

    let sources = &selection.sources;
    let mut seeds = Seeds::default();
    seeds.add_links(requirements, compared);
    let linked = linked_files(project, requirements)?;
    seeds.add_documents(requirements, compared, &linked);

    // [impl:affected/fr-002#2]
    let files = snapshot.files(declared)?;
    let base = compared.before.files(declared)?;
    let starts = linked.values().flat_map(|linked| linked.files.keys());
    let starts: BTreeSet<&str> = starts.map(String::as_str).collect();
    let reach = Reach::new(files, base, &starts);
    let to_change = reach.ways(changed.keys().map(String::as_str));
    let to_doubt = reach.ways(reach.doubtful());
    let affected = packages.affected(sources);
    for (index, linked) in &linked {
        for (file, test) in &linked.files {
            if let Some(way) = to_change.way(file) {
                seeds.add(*index, Reason::File { way });
            }
            match packages.of(file) {
                Some(package) => {
                    if let Some((way, file)) = affected.get(package) {
                        let reason = Reason::Package {
                            way: way.clone(),
                            file: file.clone(),
                            declared: sources[file].declaration(),
                        };
                        seeds.add(*index, reason);
                    }
                }
                None if !sources.is_empty() => {
                    if let Some(id) = test {
                        let (id, file) = (id.clone(), file.clone());
                        seeds.add(*index, Reason::NoPackage { id, file });
                    }
                }
                None => {}
            }
            // [impl:affected/fr-005#2]
            if !sources.is_empty()
                && let Some(way) = to_doubt.way(file)
            {
                seeds.add(*index, Reason::Unresolved { way });
            }
        }
    }
    seeds.add_dependents(&compared.graph);
    for (index, reasons) in seeds.0 {
        // A removed one has nothing to look at.
        if let Some(item) = requirements.items.get(index) {
            let known = selection.requirements.entry(item.id.clone());
            known.or_default().extend(reasons);
        }
    }
    Ok(selection)
}

/// Why nothing bounds the change.
fn fallback(packages: &Packages, sources: &Sources) -> Vec<String> {
    let mut reasons = Vec::new();
    // [impl:impact-inputs/fr-003#1]
    for (file, kind) in sources {
        if matches!(kind, FileKind::GlobalInput(_)) {
            reasons.push(with_declaration(format!("{file} changed"), kind));
        } else if !packages.is_empty() && packages.of(file).is_none() {
            reasons.push(in_no_package(file, kind));
        }
    }
    if packages.is_empty() && !sources.is_empty() {
        reasons.push(NO_PACKAGES.to_string());
    }
    reasons
}

pub const NO_PACKAGES: &str =
    "the project is no pnpm workspace, so there are no packages to select";

pub fn in_no_package(file: &str, kind: &FileKind) -> String {
    with_declaration(format!("{file} changed and is in no package"), kind)
}

// [impl:impact-inputs/fr-004#1]
fn with_declaration(reason: String, kind: &FileKind) -> String {
    match kind.declaration() {
        Some(declaration) => format!("{reason}, {declaration}"),
        None => reason,
    }
}

/// The files behind a requirement.
#[derive(Default)]
struct Linked {
    /// With the ID of a test in it, if there is one.
    files: BTreeMap<String, Option<String>>,
    contracts: BTreeSet<String>,
    /// The tables that name it, also of other features.
    documents: BTreeSet<String>,
}

/// The files of links, and what scenarios name for a requirement. A scenario
/// can rely on a test of another requirement.
fn linked_files(project: &Project, requirements: &Requirements) -> Result<BTreeMap<usize, Linked>> {
    let mut linked: BTreeMap<usize, Linked> = BTreeMap::new();
    let mut add = |index: usize, id: &str, file: &str, is_test: bool| {
        let files = &mut linked.entry(index).or_default().files;
        let known = files.entry(file.to_string()).or_default();
        if is_test && known.is_none() {
            *known = Some(id.to_string());
        }
    };
    for (index, item) in requirements.items.iter().enumerate() {
        for link in &item.links {
            add(index, &link.id, &link.file, link.is_test());
        }
    }
    let mut tags: HashMap<&str, Vec<&Link>> = HashMap::new();
    for tag in &requirements.tags {
        tags.entry(tag.key()).or_default().push(tag);
    }
    let mut named = Vec::new();
    for feature in project.features()? {
        let dir = project.relative(&feature.dir);
        let Ok(status) = feature::status(project, Some(&dir)) else {
            continue;
        };
        let text = read_text_optional(&feature.dir.join("scenarios.md"))?;
        // A broken table is a finding of the gate.
        let rows = text.and_then(|text| documents::scenarios(&text).ok());
        for row in rows.into_iter().flatten() {
            let index = scenarios::position(requirements, &status.group, &row.requirement);
            let Some(index) = index else {
                continue;
            };
            for id in &row.tests {
                let key = id.split_once('#').map_or(id.as_str(), |(key, _)| key);
                for tag in tags.get(key).into_iter().flatten() {
                    add(index, &tag.id, &tag.file, true);
                }
            }
            let path = row.contract.split('#').next().unwrap_or_default();
            let contract = (!path.is_empty()).then(|| {
                let path = crate::files::normalize(&feature.dir.join(path));
                project.relative(&path)
            });
            named.push((index, dir.clone(), contract));
        }
    }
    for (index, dir, contract) in named {
        let linked = linked.entry(index).or_default();
        linked.contracts.extend(contract);
        for name in DOCUMENTS {
            linked.documents.insert(format!("{dir}/{name}"));
        }
    }
    Ok(linked)
}

/// The tests that count for a requirement, by file: its own, and those that
/// its scenarios name.
pub fn test_files(snapshot: &Snapshot, ids: &BTreeSet<String>) -> Result<BTreeSet<String>> {
    let (project, requirements) = (&snapshot.project, snapshot.requirements()?);
    let linked = linked_files(project, requirements)?.into_iter();
    let linked = linked.filter(|(index, _)| ids.contains(&requirements.items[*index].id));
    let files = linked.flat_map(|(_, linked)| linked.files);
    Ok(files
        .filter_map(|(file, test)| test.map(|_| file))
        .collect())
}

/// Reasons by the position in the graph of both sides.
#[derive(Default)]
struct Seeds(BTreeMap<usize, Vec<Reason>>);

impl Seeds {
    /// One example of each kind is enough, except for what changed in the
    /// requirement itself.
    fn add(&mut self, index: usize, reason: Reason) {
        let reasons = self.0.entry(index).or_default();
        let is_own = matches!(
            reason,
            Reason::Definition { .. }
                | Reason::RemovedLink { .. }
                | Reason::Document { .. }
                | Reason::Binding(_)
        );
        let same = |other: &Reason| {
            if let (Reason::Bound(other), Reason::Bound(reason)) = (other, &reason) {
                return other.relation == reason.relation;
            }
            *other == reason
                || !is_own && std::mem::discriminant(other) == std::mem::discriminant(&reason)
        };
        if !reasons.iter().any(same) {
            reasons.push(reason);
        }
    }

    /// What the comparison of the links says.
    fn add_links(&mut self, requirements: &Requirements, compared: &Compared) {
        let effect = impact::of_review(requirements, &compared.review, &compared.graph, None);
        for (index, reason) in effect.reasons() {
            let reason = match reason.clone() {
                impact::Reason::Definition { change } => Reason::Definition { change },
                impact::Reason::RemovedEvidence { id, file } => Reason::RemovedLink { id, file },
                impact::Reason::Code { file, .. } | impact::Reason::Test { file, .. } => {
                    Reason::File { way: vec![file] }
                }
                impact::Reason::Document { file } => Reason::Document { file },
                impact::Reason::Bound(bound) => Reason::Bound(bound),
                impact::Reason::Binding(binding) => Reason::Binding(binding),
                impact::Reason::Named => continue,
            };
            self.add(index, reason);
        }
    }

    /// Changed scenarios, edge cases and reviews select their feature, and a
    /// contract the requirements of its scenarios.
    fn add_documents(
        &mut self,
        requirements: &Requirements,
        compared: &Compared,
        linked: &BTreeMap<usize, Linked>,
    ) {
        let changed = &compared.review.comparison.changed_files;
        for file in changed.keys() {
            let Some((dir, name)) = file.rsplit_once('/') else {
                continue;
            };
            let document = || Reason::Document { file: file.clone() };
            if dir.starts_with("specs/") && DOCUMENTS.contains(&name) {
                let dir = format!("{dir}/");
                for (index, item) in requirements.items.iter().enumerate() {
                    if item.file.starts_with(&dir) {
                        self.add(index, document());
                    }
                }
                for (index, linked) in linked {
                    if linked.documents.contains(file) {
                        self.add(*index, document());
                    }
                }
            }
            for (index, linked) in linked {
                if linked.contracts.contains(file) {
                    self.add(*index, document());
                }
            }
        }
    }

    // [impl:affected/fr-003#1]
    /// What relies on a selected requirement, on either side and at any
    /// revision.
    fn add_dependents(&mut self, graph: &Graph) {
        let seeds: Vec<usize> = self.0.keys().copied().collect();
        let reached = graph.traverse(&seeds, Direction::Downstream, None);
        let mut users: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &reached.edges {
            if let Some(to) = &edge.to {
                users.entry(&to.id).or_default().push(&edge.from);
            }
        }
        let mut next: HashMap<&str, &str> = HashMap::new();
        let mut open: VecDeque<&str> = VecDeque::new();
        for index in &seeds {
            open.push_back(&graph.node(*index).id);
        }
        let starts: BTreeSet<&str> = open.iter().copied().collect();
        while let Some(id) = open.pop_front() {
            for user in users.get(id).into_iter().flatten() {
                if !starts.contains(user) && !next.contains_key(user) {
                    next.insert(user, id);
                    open.push_back(user);
                }
            }
        }
        for node in &reached.nodes {
            if self.0.contains_key(&node.index) {
                continue;
            }
            let start = node.node.id.as_str();
            let way = std::iter::successors(Some(start), |id| next.get(id).copied());
            let way = way.map(str::to_string).collect();
            self.add(node.index, Reason::Relies { way });
        }
    }
}

/// The packages of both sides.
struct Packages<'a> {
    now: Option<&'a Workspace>,
    before: Option<&'a Workspace>,
}

/// A way that ends at a changed package, and a file that changed there.
type Cause = (Vec<String>, String);

impl<'a> Packages<'a> {
    fn load(snapshot: &'a Snapshot, base: &'a Snapshot) -> Result<Self> {
        Ok(Self {
            now: snapshot.workspace()?,
            before: base.workspace()?,
        })
    }

    fn sides(&self) -> impl Iterator<Item = &'a Workspace> {
        self.now.into_iter().chain(self.before)
    }

    fn is_empty(&self) -> bool {
        self.now.is_none()
    }

    /// The name of the package with a file, also of one that is gone.
    fn of(&self, file: &str) -> Option<&str> {
        let mut sides = self.sides();
        sides.find_map(|side| side.package_of(file).map(|package| package.name.as_str()))
    }

    /// The packages with a change and those that depend on them, nearest first.
    fn affected(&self, changed: &Sources) -> BTreeMap<String, Cause> {
        let mut affected: BTreeMap<String, Cause> = BTreeMap::new();
        let mut open = VecDeque::new();
        // A file can have been in another package before.
        for file in changed.keys() {
            for package in self.sides().filter_map(|side| side.package_of(file)) {
                affected.entry(package.name.clone()).or_insert_with(|| {
                    open.push_back(package.name.clone());
                    (vec![package.name.clone()], file.to_string())
                });
            }
        }
        while let Some(name) = open.pop_front() {
            let (way, file) = affected[&name].clone();
            let packages = self.sides().flat_map(|side| &side.packages);
            for user in packages.filter(|package| package.dependencies.contains(&name)) {
                affected.entry(user.name.clone()).or_insert_with(|| {
                    open.push_back(user.name.clone());
                    let way = [user.name.clone()].into_iter().chain(way.clone());
                    (way.collect(), file.clone())
                });
            }
        }
        affected
    }
}
