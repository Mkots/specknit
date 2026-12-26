//! Changes that belong together, because `changes.toml` says so.

use serde::Serialize;

use super::RequirementChange;
use crate::error::Result;
use crate::lifecycle::{Record, Records, key, revision};
use crate::project::Project;

/// A record with the changes that it explains.
#[derive(Debug, Serialize)]
pub struct Recorded {
    #[serde(flatten)]
    pub record: Record,
    /// The IDs of the entries in `changes`, old requirements first.
    pub changes: Vec<String>,
    /// Their positions there.
    #[serde(skip)]
    members: Vec<usize>,
}

// [impl:lifecycle/fr-003#1]
/// The records that are new, and those about an old requirement that changed.
/// Each change belongs to one of them at most.
pub(super) fn put_together(
    project: &Project,
    base: &Project,
    changes: &[RequirementChange],
) -> Result<Vec<Recorded>> {
    let now = Records::load(project)?;
    // Someone may be about to repair them.
    let then = Records::load(base).unwrap_or_default();
    let mut taken = vec![false; changes.len()];
    let mut found = Vec::new();
    for record in now.0 {
        let is_new = !then.0.iter().any(|old| old.change == record.change);
        let free = (0..changes.len()).filter(|&at| !taken[at]);
        let (mut members, others): (Vec<usize>, Vec<usize>) =
            free.partition(|&at| is_old(&record, &changes[at]));
        if members.is_empty() && !is_new {
            continue;
        }
        let new = others.into_iter();
        members.extend(new.filter(|&at| is_new_one(&record, &changes[at])));
        for &at in &members {
            taken[at] = true;
        }
        let ids = members.iter().map(|&at| changes[at].current().id.clone());
        found.push(Recorded {
            record,
            changes: ids.collect(),
            members,
        });
    }
    Ok(found)
}

/// Whether a change ended an old requirement of the record, or made the part
/// of it that keeps the ID.
fn is_old(record: &Record, change: &RequirementChange) -> bool {
    let Some(before) = &change.before else {
        return false;
    };
    let Some(old) = record.change.old(key(&before.id)) else {
        return false;
    };
    let ended = match (&change.after, record.change.lives_on(old)) {
        (None, _) => record.change.is_end(),
        (Some(after), Some(next)) => revision(&after.id) >= revision(next),
        (Some(_), None) => false,
    };
    ended && revision(&before.id) <= revision(old)
}

/// Whether a change made a new requirement of the record, or the revision that
/// it had then.
fn is_new_one(record: &Record, change: &RequirementChange) -> bool {
    let Some(after) = &change.after else {
        return false;
    };
    let Some(new) = record.change.new_one(key(&after.id)) else {
        return false;
    };
    let was_before = |before: &super::Version| revision(&before.id) < revision(new);
    revision(&after.id) >= revision(new) && change.before.as_ref().is_none_or(was_before)
}

impl Recorded {
    pub(super) fn has(&self, change: usize) -> bool {
        self.members.contains(&change)
    }

    pub(super) fn text(&self, changes: &[RequirementChange], lines: &mut Vec<String>) {
        let change = &self.record.change;
        lines.push(change.text());
        lines.push(format!("    recorded in {}", self.record.place()));
        if let Some(why) = change.why() {
            lines.push(format!("    because: {why}"));
        }
        for change in self.members.iter().map(|&at| &changes[at]) {
            let mut facts = Vec::new();
            change.facts(&mut facts);
            // The others show both texts.
            if change.before.is_none() || change.after.is_none() {
                let words = change.current().statement.split_whitespace();
                let text = words.collect::<Vec<_>>().join(" ");
                facts.insert(2, format!("    text: {text}"));
            }
            lines.extend(facts.into_iter().map(|line| format!("    {line}")));
        }
        lines.push(if !change.is_end() {
            "    It stays in force, with its code and tests, until a record ends it.".to_string()
        } else if change.to.is_empty() {
            "    Check whether its code and tests should go as well.".to_string()
        } else {
            "    The old code, tests and reviews do not count for the new requirements. Look at them, and tag what fits.".to_string()
        });
    }
}
