//! `specknit review`: which requirements changed since a Git revision.
//!
//! A trace compares revisions, so it is green when the text of a requirement
//! changed and its revision did not. This command shows such changes together
//! with the code and tests that may no longer fit. It decides nothing: whether
//! a new wording has a new meaning is up to the reviewer. `recorded` puts together
//! what a person recorded as one change.

mod recorded;
mod report;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use crate::bindings::{Bindings, Bound};
use crate::error::{Error, Result};
use crate::git::{BaseTree, Comparison};
use crate::snapshot::Snapshot;
use crate::trace::{Graph, Link, Requirement, can_be_traced, same_id};

pub use report::{ChangedNeed, Evidence, Kind, RequirementChange, ReviewReport, State, Version};

/// Compare the working tree with the merge base of `HEAD` and `base`.
pub fn review(snapshot: &Snapshot, base: &str) -> Result<ReviewReport> {
    let project = &snapshot.project;
    let comparison = Comparison::new(project, base)?;
    let Compared {
        mut review, before, ..
    } = compare(snapshot, comparison, can_be_traced)?;
    review.records = recorded::put_together(project, &before.project, &review.changes)?;
    Ok(review)
}

/// The changes, and the links between the items of both sides.
pub struct Compared {
    pub review: ReviewReport,
    /// That of the working tree, see [`Graph::with_base`].
    pub graph: Graph,
    /// The other side.
    pub before: Snapshot<'static>,
    /// Why the bindings of the other side are unknown, if they are.
    pub unknown_bindings: Option<Error>,
    pub base: Rc<BaseTree>,
}

/// What [`review`] shows, and what it comes from. The base has the files that
/// `wanted` accepts, at least what can be traced.
pub fn compare(
    snapshot: &Snapshot,
    comparison: Comparison,
    wanted: fn(&Path) -> bool,
) -> Result<Compared> {
    let (project, after) = (&snapshot.project, snapshot.requirements()?);
    let tree = comparison.base_tree(project, wanted)?;
    let tree = Rc::new(tree);
    let base = snapshot.beside(&tree);
    let before = base.requirements()?;
    // The first tag with each ID.
    let mut tags: HashMap<&str, &Link> = HashMap::new();
    for tag in &after.tags {
        tags.entry(tag.key()).or_insert(tag);
    }
    let mut changes = Vec::new();
    for (old, new) in pairs(&before.items, &after.items) {
        changes.extend(change(old, new, &comparison, &tags));
    }
    changes.sort_by(|a, b| a.place().cmp(&b.place()));
    let graph = after.graph.with_base(&before.graph);
    let now = Bindings::load(project)?;
    // Someone may be about to repair them.
    let (then, unknown_bindings) = match Bindings::load(&tree.project) {
        Ok(then) => (then, None),
        Err(error) => (Bindings::default(), Some(error)),
    };
    let mut rebound = match unknown_bindings {
        None => Bindings::differences(&then, &now),
        Some(_) => BTreeMap::new(),
    };
    let mut bound = bound(&comparison, &[now, then]);
    // A claim about a requirement of neither side leads nowhere.
    bound.retain(|key, _| graph.position(key).is_some());
    rebound.retain(|key, _| graph.position(key).is_some());
    for change in &mut changes {
        let id = &change.current().id;
        let key = id.split_once('#').map_or(id.as_str(), |(key, _)| key);
        let files = bound.get(key).into_iter().flatten();
        let files = files.cloned().collect();
        let position = graph.position(key);
        change.bound_files = files;
        if let Some(index) = position {
            change.dependents = graph.dependents(index);
        }
    }
    Ok(Compared {
        review: ReviewReport::new(comparison, changes, bound, rebound),
        graph,
        before: base,
        unknown_bindings,
        base: tree,
    })
}

// [impl:bindings/fr-002#2]
/// The changed files that a side binds to a requirement, by its key.
fn bound(comparison: &Comparison, sides: &[Bindings]) -> BTreeMap<String, BTreeSet<Bound>> {
    let mut found: BTreeMap<String, BTreeSet<Bound>> = BTreeMap::new();
    for file in comparison.changed_files.keys() {
        for (key, bound) in sides.iter().flat_map(|side| side.of(file)) {
            found.entry(key.to_string()).or_default().insert(bound);
        }
    }
    found
}

type Pair<'a> = (Option<&'a Requirement>, Option<&'a Requirement>);

/// Match the items by ID, whatever their revision and file. If an ID is
/// defined several times, equal items belong together.
fn pairs<'a>(before: &'a [Requirement], after: &'a [Requirement]) -> Vec<Pair<'a>> {
    let mut keys: BTreeMap<&str, (Vec<_>, Vec<_>)> = BTreeMap::new();
    for item in before {
        keys.entry(&item.key).or_default().0.push(item);
    }
    for item in after {
        keys.entry(&item.key).or_default().1.push(item);
    }
    let mut pairs = Vec::new();
    for (mut old, mut new) in keys.into_values() {
        old.retain(|old| {
            let equal = |new: &&Requirement| kind(old, new).is_none();
            let Some(at) = new.iter().position(equal) else {
                return true;
            };
            pairs.push((Some(*old), Some(new.remove(at))));
            false
        });
        for at in 0..old.len().max(new.len()) {
            pairs.push((old.get(at).copied(), new.get(at).copied()));
        }
    }
    pairs
}

// [impl:review/fr-004#1]
/// How the definition changed, if it did.
pub(crate) fn kind(old: &Requirement, new: &Requirement) -> Option<Kind> {
    if !same_id(&old.id, &new.id) {
        Some(Kind::Revised)
    } else if !same_text(old, new) {
        Some(Kind::Edited)
    } else if old.needs.iter().collect::<BTreeSet<_>>() != new.needs.iter().collect() {
        Some(Kind::Needs)
    } else {
        None
    }
}

/// Whether the title and the text are the same, apart from line breaks.
pub(crate) fn same_text(old: &Requirement, new: &Requirement) -> bool {
    let title = |item: &Requirement| item.title.clone().unwrap_or_default();
    old.statement
        .split_whitespace()
        .eq(new.statement.split_whitespace())
        && title(old)
            .split_whitespace()
            .eq(title(new).split_whitespace())
}

// [impl:review/fr-005#1]
fn change(
    old: Option<&Requirement>,
    new: Option<&Requirement>,
    comparison: &Comparison,
    tags: &HashMap<&str, &Link>,
) -> Option<RequirementChange> {
    let old_links = old.map_or(&[][..], |old| &old.links);
    let new_links = new.map_or(&[][..], |new| &new.links);
    let evidence = |link: &Link, state| Evidence {
        file_changed: comparison.changed_files.contains_key(&link.file),
        id: link.id.clone(),
        file: link.file.clone(),
        line: link.line,
        state,
    };
    let mut found: Vec<Evidence> = new_links
        .iter()
        .map(|link| {
            let state = if link.outdated {
                State::Outdated
            } else {
                State::Linked
            };
            evidence(link, state)
        })
        .collect();
    // What the requirement had: it is still there without a link, or gone.
    let mut removed = Vec::new();
    for link in old_links {
        if new_links.iter().any(|new| new.key() == link.key()) {
            continue;
        }
        match tags.get(link.key()) {
            Some(tag) => found.push(evidence(tag, State::Unlinked)),
            None => removed.push(evidence(link, State::Removed)),
        }
    }
    let kind = match (old, new) {
        (Some(old), Some(new)) => match kind(old, new) {
            None if removed.is_empty() => return None,
            kind => kind.unwrap_or(Kind::Evidence),
        },
        (None, _) => Kind::Added,
        (_, None) => Kind::Removed,
    };
    let key = |need: &str| {
        need.split_once('#')
            .map_or(need, |(key, _)| key)
            .to_string()
    };
    let needs = |item: Option<&Requirement>| -> BTreeSet<String> {
        let needs = item.into_iter().flat_map(|item| &item.needs);
        needs.map(|need| key(need)).collect()
    };
    let (old_needs, new_needs) = (needs(old), needs(new));
    let both = old.is_some() && new.is_some();
    let difference = |a: &BTreeSet<String>, b: &BTreeSet<String>| {
        let missing = a.difference(b).filter(|_| both);
        missing.cloned().collect()
    };
    Some(RequirementChange {
        bound_files: Vec::new(),
        kind,
        before: old.map(Version::of),
        after: new.map(Version::of),
        removed_needs: difference(&old_needs, &new_needs),
        added_needs: difference(&new_needs, &old_needs),
        changed_needs: old
            .zip(new)
            .map_or(Vec::new(), |(old, new)| changed_needs(old, new)),
        dependents: Vec::new(),
        evidence: found,
        removed_evidence: removed,
    })
}

/// Needs that ask for another revision, such as a pin that was raised. Those
/// without a revision of their own follow the requirement.
fn changed_needs(old: &Requirement, new: &Requirement) -> Vec<ChangedNeed> {
    let revision = |id: &str| id.split_once('#').map(|(_, revision)| revision.to_string());
    let follows = |need: &str, item: &Requirement| revision(need) == revision(&item.id);
    let mut changed = Vec::new();
    for before in old.needs.iter().filter(|need| !new.needs.contains(need)) {
        let same = |after: &&String| {
            let key = |need: &str| need.split_once('#').map(|(key, _)| key.to_string());
            key(after) == key(before) && !old.needs.contains(after)
        };
        if let Some(after) = new.needs.iter().find(same)
            && !(follows(before, old) && follows(after, new))
        {
            changed.push(ChangedNeed {
                before: before.clone(),
                after: after.clone(),
            });
        }
    }
    changed
}
