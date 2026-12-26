//! What became of requirements that were split, merged, moved, replaced or
//! withdrawn: `changes.toml` of a feature, and the rules for such a change.
//!
//! A record is what a person says about the past. It tells where to look, and
//! is never evidence for code or tests. `gate` only asks whether there is one for
//! each requirement that is gone. The decisions about a baseline have a table of
//! their own and follow the same rules.

use std::collections::BTreeSet;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::error::{Error, Result};
use crate::files;
use crate::ident::Id;
use crate::project::Project;

/// Next to `spec.md`.
pub const FILE: &str = "changes.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Split,
    Merged,
    /// Another ID for the same requirement.
    Moved,
    /// Something else took over.
    Replaced,
    Withdrawn,
    /// Still in force, and not for long.
    Deprecated,
}

/// What became of the requirements in `from`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    #[serde(rename = "type")]
    pub kind: Kind,
    /// IDs, in a record with their revisions.
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub reason: String,
    pub decided_by: String,
}

/// A change in the `changes.toml` of a feature.
#[derive(Debug, Clone, Serialize)]
pub struct Record {
    #[serde(flatten)]
    pub change: Change,
    /// From the root of the project.
    pub file: String,
    pub line: usize,
}

/// The records of all features, in the order of their files.
#[derive(Debug, Default)]
pub struct Records(pub Vec<Record>);

/// What is wrong with a file, with the line.
pub type Problem = (usize, String);

/// The records of a file, or what is wrong with it.
pub type Parsed = std::result::Result<Vec<Record>, Problem>;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Document {
    changes: Vec<Table>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    #[serde(rename = "type")]
    kind: Spanned<Kind>,
    from: Vec<Spanned<String>>,
    #[serde(default)]
    to: Vec<Spanned<String>>,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    decided_by: String,
}

/// An ID without its revision.
pub fn key(id: &str) -> &str {
    id.split_once('#').map_or(id, |(key, _)| key)
}

/// The revision of an ID, to compare it with others. `#1` and `#1.0` are the same.
pub fn revision(id: &str) -> [u64; 3] {
    let mut numbers = [0; 3];
    let layers = id.split_once('#').map_or("", |(_, revision)| revision);
    for (number, layer) in numbers.iter_mut().zip(layers.split('.')) {
        *number = layer.parse().unwrap_or_default();
    }
    numbers
}

impl Change {
    // [impl:lifecycle/fr-002#1]
    /// What is wrong with it, whatever the project has.
    pub fn problem(&self) -> Option<String> {
        let (old, new) = (self.from.len(), self.to.len());
        let (fits, rule) = match self.kind {
            Kind::Split => (
                old == 1 && new > 1,
                "a split makes several requirements of one",
            ),
            Kind::Merged => (
                old > 1 && new == 1,
                "a merge makes one requirement of several",
            ),
            Kind::Moved => (
                old == 1 && new == 1 && key(&self.from[0]) != key(&self.to[0]),
                "a move gives one requirement one other ID",
            ),
            Kind::Replaced => (
                old > 0 && new > 0,
                "a replacement has old and new requirements",
            ),
            Kind::Withdrawn => (
                old > 0 && new == 0,
                "a withdrawal has old requirements and no new ones",
            ),
            Kind::Deprecated => (old > 0, "it does not say which requirement is deprecated"),
        };
        if !fits {
            return Some(rule.to_string());
        }
        for ids in [&self.from, &self.to] {
            let mut seen = BTreeSet::new();
            if let Some(twice) = ids.iter().find(|id| !seen.insert(key(id))) {
                return Some(format!("it names {} twice", key(twice)));
            }
        }
        let is_explained = !self.reason.trim().is_empty() && !self.decided_by.trim().is_empty();
        (self.kind == Kind::Withdrawn && !is_explained)
            .then(|| "a withdrawal needs a reason and the name of who decided it".to_string())
    }

    // [impl:lifecycle/fr-008#1]
    /// Whether the requirements in `from` end with it, unless they live on. A
    /// deprecated one stays in force.
    pub fn is_end(&self) -> bool {
        self.kind != Kind::Deprecated
    }

    /// The ID among the new ones that an old one keeps, such as the rest of a
    /// split.
    pub fn lives_on(&self, id: &str) -> Option<&str> {
        let mut new = self.to.iter().filter(|_| self.is_end());
        new.find(|new| key(new) == key(id)).map(String::as_str)
    }

    /// The entry of `from` about a requirement.
    pub fn old(&self, key_of_old: &str) -> Option<&str> {
        let mut old = self.from.iter().map(String::as_str);
        old.find(|id| key(id) == key_of_old)
    }

    /// The entry of `to` about a requirement.
    pub fn new_one(&self, key_of_new: &str) -> Option<&str> {
        let mut new = self.to.iter().map(String::as_str);
        new.find(|id| key(id) == key_of_new)
    }

    /// Whether another change is about what this one left.
    fn comes_before(&self, other: &Self) -> bool {
        let is_later = |id: &String| {
            let later = other.old(key(id));
            later.is_some_and(|later| revision(id) <= revision(later))
        };
        match (self.is_end(), other.is_end()) {
            (true, _) => self.to.iter().any(is_later),
            // It announced the end.
            (false, true) => self.from.iter().any(is_later),
            (false, false) => false,
        }
    }

    /// Without its reason.
    pub fn text(&self) -> String {
        let (from, to) = (self.from.join(", "), self.to.join(", "));
        let (was, is) = match self.from.len() {
            1 => ("was", "is"),
            _ => ("were", "are"),
        };
        match self.kind {
            Kind::Split => format!("{from} {was} split into {to}"),
            Kind::Merged => format!("{from} {was} merged into {to}"),
            Kind::Moved => format!("{from} moved to {to}"),
            Kind::Replaced => format!("{from} {was} replaced by {to}"),
            Kind::Withdrawn => format!("{from} {was} withdrawn"),
            Kind::Deprecated if to.is_empty() => format!("{from} {is} deprecated"),
            Kind::Deprecated => format!("{from} {is} deprecated, use {to}"),
        }
    }

    /// The reason and the name, as far as there are any.
    pub fn why(&self) -> Option<String> {
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (reason, by) = (words(&self.reason), words(&self.decided_by));
        match (reason.is_empty(), by.is_empty()) {
            (true, true) => None,
            (true, false) => Some(format!("decided by {by}")),
            (false, true) => Some(reason),
            (false, false) => Some(format!("{reason} ({by})")),
        }
    }
}

impl Record {
    pub fn place(&self) -> String {
        format!("{}:{}", self.file, self.line)
    }
}

// [impl:lifecycle/fr-001#1]
/// The files of all features, each with its records or with what is wrong.
pub fn read(project: &Project) -> Result<Vec<(String, Parsed)>> {
    let mut found = Vec::new();
    for feature in project.features()? {
        let path = feature.dir.join(FILE);
        if let Some(text) = files::read_text_optional(&path)? {
            let file = project.relative(&path);
            let records = parse(&file, &text);
            found.push((file, records));
        }
    }
    Ok(found)
}

fn parse(file: &str, text: &str) -> Parsed {
    let line = |span: Range<usize>| text[..span.start].matches('\n').count() + 1;
    let document: Document = toml::from_str(text).map_err(|error| {
        let message = error.message().replace('\n', ", ");
        (error.span().map_or(1, line), message)
    })?;
    let mut records = Vec::new();
    for table in document.changes {
        let at = line(table.kind.span());
        let ids = |names: Vec<Spanned<String>>| {
            let ids = names.into_iter().map(|name| {
                let at = line(name.span());
                let name = name.into_inner();
                match Id::parse(&name) {
                    Ok(id) if id.kind == "req" => Ok(name),
                    Ok(_) => Err((at, format!("`{name}` is no requirement"))),
                    Err(error) => Err((at, format!("`{name}` is no ID: {error}"))),
                }
            });
            ids.collect::<std::result::Result<Vec<_>, _>>()
        };
        let change = Change {
            kind: table.kind.into_inner(),
            from: ids(table.from)?,
            to: ids(table.to)?,
            reason: table.reason,
            decided_by: table.decided_by,
        };
        if let Some(problem) = change.problem() {
            return Err((at, problem));
        }
        records.push(Record {
            change,
            file: file.to_string(),
            line: at,
        });
    }
    Ok(records)
}

impl Records {
    /// An error if one of the files cannot be understood.
    pub fn load(project: &Project) -> Result<Self> {
        let mut all = Vec::new();
        for (file, records) in read(project)? {
            let records = records
                .map_err(|(line, message)| Error::usage(format!("{file}:{line}: {message}")))?;
            all.extend(records);
        }
        Ok(Self(all))
    }

    /// Every requirement that a record names, without its revision.
    pub fn keys(&self) -> BTreeSet<&str> {
        let ids = self.0.iter();
        let ids = ids.flat_map(|record| record.change.from.iter().chain(&record.change.to));
        ids.map(|id| key(id)).collect()
    }

    /// The record that ended a requirement as it was at this revision, or later.
    pub fn end_of(&self, id: &str) -> Option<&Record> {
        self.0.iter().find(|Record { change, .. }| {
            let old = change.old(key(id));
            change.is_end()
                && change.lives_on(id).is_none()
                && old.is_some_and(|old| revision(old) >= revision(id))
        })
    }

    /// A requirement that is said to have taken over from an ended one, and is
    /// neither defined nor ended itself. In a circle, that is where it closes.
    pub fn lost_successor(&self, id: &str, is_defined: &dyn Fn(&str) -> bool) -> Option<&str> {
        self.lost_after(id, is_defined, &mut Vec::new())
    }

    /// `way` has the requirements that lead to `id`.
    fn lost_after(
        &self,
        id: &str,
        is_defined: &dyn Fn(&str) -> bool,
        way: &mut Vec<String>,
    ) -> Option<&str> {
        way.push(key(id).to_string());
        let successors = self.end_of(id).into_iter();
        let mut successors = successors.flat_map(|record| &record.change.to);
        let lost = successors.find_map(|next| {
            if is_defined(key(next)) {
                None
            } else if self.end_of(next).is_none() || way.iter().any(|before| before == key(next)) {
                Some(next.as_str())
            } else {
                self.lost_after(next, is_defined, way)
            }
        });
        way.pop();
        lost
    }

    // [impl:lifecycle/fr-005#1]
    /// The records that lead to one of the requirements, the earliest first,
    /// and those that lead on from there. Each step has its own direction, so
    /// that the other parts of a split do not bring their history along.
    pub fn history(&self, keys: &BTreeSet<String>) -> Vec<Record> {
        let old = |change: &Change| change.from.clone();
        let new = |change: &Change| change.to.clone();
        let mut found = self.walk(keys, new, old);
        found.extend(self.walk(keys, old, new));
        // Each time the first one that no other one comes before. In a circle,
        // which the lint reports, that is the first of all.
        let mut order = Vec::new();
        while let Some(&first) = found.first() {
            let comes_before =
                |a: usize, b: usize| a != b && self.0[a].change.comes_before(&self.0[b].change);
            let mut free = found.iter().copied();
            let next = free.find(|&at| !found.iter().any(|&other| comes_before(other, at)));
            let next = next.unwrap_or(first);
            found.remove(&next);
            order.push(self.0[next].clone());
        }
        order
    }

    /// The records in reach, by distance: those with a wanted requirement on
    /// the side `near`, and then those with one of their side `far`.
    fn walk(
        &self,
        keys: &BTreeSet<String>,
        near: fn(&Change) -> Vec<String>,
        far: fn(&Change) -> Vec<String>,
    ) -> BTreeSet<usize> {
        let mut wanted = keys.clone();
        let mut found = BTreeSet::new();
        loop {
            let mut next = BTreeSet::new();
            for (at, record) in self.0.iter().enumerate() {
                let is_near = near(&record.change)
                    .iter()
                    .any(|id| wanted.contains(key(id)));
                if is_near && found.insert(at) {
                    let far = far(&record.change);
                    next.extend(far.iter().map(|id| key(id).to_string()));
                }
            }
            if next.is_empty() {
                return found;
            }
            wanted = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisions_compare_as_numbers() {
        assert!(revision("req:a#10") > revision("req:a#9"));
        assert_eq!(revision("req:a#1"), revision("req:a#1.0"));
        assert!(revision("req:a#1.2") < revision("req:a#2"));
    }

    fn moves(steps: &[(&str, &[&str])]) -> Records {
        let records = steps.iter().map(|(from, to)| Record {
            change: Change {
                kind: Kind::Replaced,
                from: vec![(*from).to_string()],
                to: to.iter().map(ToString::to_string).collect(),
                reason: String::new(),
                decided_by: String::new(),
            },
            file: FILE.to_string(),
            line: 1,
        });
        Records(records.collect())
    }

    #[test]
    fn successors_have_to_lead_somewhere() {
        let is_defined = |key: &str| key == "req:z";
        let lost = |steps: &[(&str, &[&str])]| {
            let records = moves(steps);
            let lost = records.lost_successor("req:a#1", &is_defined);
            lost.map(str::to_string)
        };
        assert_eq!(lost(&[("req:a#1", &["req:z#1"])]), None);
        // two ways to the same requirement are no circle
        let both = ("req:a#1", &["req:b#1", "req:c#1"][..]);
        let ends = [("req:b#1", &["req:d#1"][..]), ("req:c#1", &["req:d#1"])];
        let steps = [both, ends[0], ends[1], ("req:d#1", &["req:z#1"])];
        assert_eq!(lost(&steps), None);
        assert_eq!(lost(&steps[..3]).as_deref(), Some("req:d#1"));
        let circle = [("req:a#1", &["req:b#1"][..]), ("req:b#1", &["req:a#1"])];
        assert_eq!(lost(&circle).as_deref(), Some("req:a#1"));
    }

    #[test]
    fn a_record_ends_only_the_revisions_up_to_its_own() {
        let records = moves(&[("req:a#2", &["req:z#1"]), ("req:b#1", &["req:b#2"])]);
        assert!(records.end_of("req:a#1").is_some());
        assert!(records.end_of("req:a#2").is_some());
        assert!(records.end_of("req:a#3").is_none());
        // it lives on
        assert!(records.end_of("req:b#1").is_none());
    }
}
