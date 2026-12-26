//! Requirements that the base has and the project does not, held against the
//! records of what became of them.
//!
//! Nothing that is left of a removed requirement can fail, so nobody would
//! notice. A record keeps that from happening. It says what became of the
//! requirement, and is no evidence for a successor.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::report::{Check, Finding};
use crate::lifecycle::{Record, Records, key, revision};
use crate::trace::Requirement;

const ADVICE: &str = "Record in the `changes.toml` of a feature whether it was split, merged, \
                      moved, replaced or withdrawn, or put it back";

/// A requirement that is gone, as the base had it.
#[derive(Debug, Serialize)]
pub struct Removed {
    pub id: String,
    pub title: Option<String>,
    /// Where the base has it. The file can be gone, too.
    pub file: String,
    pub line: usize,
    /// `None` if nobody recorded what became of it.
    pub record: Option<Record>,
}

// [impl:lifecycle/fr-009#1]
/// What was removed, in the order of the base. The revision of an ID does not
/// matter, and neither does the file. Only requirements can be recorded.
pub(super) fn since(before: &[Requirement], now: &[Requirement]) -> Vec<Removed> {
    let now: BTreeSet<&str> = now.iter().map(|item| item.key.as_str()).collect();
    let is_gone =
        |item: &&Requirement| item.key.starts_with("req:") && !now.contains(item.key.as_str());
    let mut found: Vec<&Requirement> = Vec::new();
    let mut places: BTreeMap<&str, usize> = BTreeMap::new();
    for item in before.iter().filter(is_gone) {
        // One that is defined twice was the one with the higher revision.
        match places.get(item.key.as_str()) {
            Some(&at) if revision(&item.id) > revision(&found[at].id) => found[at] = item,
            Some(_) => {}
            None => {
                places.insert(&item.key, found.len());
                found.push(item);
            }
        }
    }
    let removed = found.into_iter().map(|item| Removed {
        id: item.id.clone(),
        title: item.title.clone(),
        file: item.file.clone(),
        line: item.line,
        record: None,
    });
    removed.collect()
}

impl Removed {
    /// Look for the record, and return what is wrong if there is none that
    /// explains the removal. `now` has the requirements of the project.
    pub(super) fn explain(&mut self, records: &Records, now: &[Requirement]) -> Option<Finding> {
        let is_defined = |wanted: &str| now.iter().any(|item| item.key == wanted);
        self.record = records.end_of(&self.id).cloned();
        let id = &self.id;
        let finding = match &self.record {
            None => {
                let message = "it was removed, and no record says what became of it";
                let mut finding =
                    Finding::new("removed.unrecorded", Check::Trace, message).at(&self.file, None);
                let earlier = records.0.iter().find_map(|record| {
                    let old = record.change.old(key(id))?;
                    Some(format!("{} is about {old}", record.place()))
                });
                finding.notes.extend(earlier);
                finding.notes.push(ADVICE.to_string());
                finding
            }
            Some(record) => {
                let lost = records.lost_successor(id, &is_defined)?;
                let message =
                    format!("it was removed, and its record leads to {lost}, which does not exist");
                Finding::new("removed.no_successor", Check::Trace, message)
                    .at(&record.file, Some(record.line))
            }
        };
        Some(finding.about(Some(id)))
    }

    /// What became of it, with the reason on a line of its own.
    pub fn lines(&self) -> Vec<String> {
        let Some(record) = &self.record else {
            return vec![format!("{}  has no record", self.id)];
        };
        let why = record.change.why().map(|why| format!("because: {why}"));
        let first = format!("{}  {}  {}", self.id, record.change.text(), record.place());
        [first].into_iter().chain(why).collect()
    }
}
