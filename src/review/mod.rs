//! `specknit review`: which requirements changed since a Git revision.
//!
//! A trace compares revisions, so it is green when the text of a requirement
//! changed and its revision did not. This command shows such changes together
//! with the code and tests that may no longer fit. It decides nothing: whether
//! a new wording has a new meaning is up to the reviewer.

mod report;

use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;
use crate::git::Comparison;
use crate::project::Project;
use crate::trace::{Link, Requirement, Requirements, can_be_traced, same_id};

pub use report::{Evidence, Kind, RequirementChange, ReviewReport, State, Version};

/// Compare the working tree with the merge base of `HEAD` and `base`.
pub fn review(project: &Project, base: &str) -> Result<ReviewReport> {
    let comparison = Comparison::new(project, base)?;
    let after = Requirements::load(project)?;
    changes(project, comparison, &after)
}

/// Like [`review`], for a project whose requirements are loaded already.
pub fn changes(
    project: &Project,
    comparison: Comparison,
    after: &Requirements,
) -> Result<ReviewReport> {
    let tree = comparison.base_tree(project, can_be_traced)?;
    let before = Requirements::load(&tree.project)?;
    let mut changes = Vec::new();
    for (old, new) in pairs(&before.items, &after.items) {
        changes.extend(change(old, new, &comparison, after));
    }
    changes.sort_by(|a, b| a.place().cmp(&b.place()));
    Ok(ReviewReport::new(comparison, changes))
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
fn kind(old: &Requirement, new: &Requirement) -> Option<Kind> {
    let words =
        |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let title = |item: &Requirement| words(item.title.as_deref().unwrap_or_default());
    if !same_id(&old.id, &new.id) {
        Some(Kind::Revised)
    } else if words(&old.statement) != words(&new.statement) || title(old) != title(new) {
        Some(Kind::Edited)
    } else if old.needs.iter().collect::<BTreeSet<_>>() != new.needs.iter().collect() {
        Some(Kind::Needs)
    } else {
        None
    }
}

// [impl:review/fr-005#1]
fn change(
    old: Option<&Requirement>,
    new: Option<&Requirement>,
    comparison: &Comparison,
    after: &Requirements,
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
        let mut left = after.tags.iter().filter(|tag| tag.key() == link.key());
        match left.next() {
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
        kind,
        before: old.map(Version::of),
        after: new.map(Version::of),
        removed_needs: difference(&old_needs, &new_needs),
        added_needs: difference(&new_needs, &old_needs),
        evidence: found,
        removed_evidence: removed,
    })
}
