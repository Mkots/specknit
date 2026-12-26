//! Rules about what became of requirements, see [`crate::lifecycle`].

use std::collections::{BTreeMap, BTreeSet};

use super::document::Document;
use super::{Finding, Rule, Severity};
use crate::error::Result;
use crate::git;
use crate::lifecycle::{self, Record, Records, key, revision};
use crate::project::Project;

/// What a project has and had.
struct Known<'a> {
    /// The highest revision of each requirement that is defined, by its key.
    defined: BTreeMap<&'a str, &'a str>,
    records: &'a [Record],
}

struct Findings(Vec<Finding>);

impl Findings {
    fn add(&mut self, rule: Rule, severity: Severity, file: &str, line: usize, message: String) {
        self.0.push(Finding {
            rule,
            severity,
            file: file.to_string(),
            line: Some(line),
            message,
            ownership: None,
        });
    }

    fn broken(&mut self, record: &Record, message: String) {
        let (rule, severity) = (Rule::BrokenChange, Severity::Error);
        self.add(rule, severity, &record.file, record.line, message);
    }
}

// [impl:lifecycle/fr-006#1]
pub fn lint(project: &Project, documents: &[Document]) -> Result<Vec<Finding>> {
    let mut findings = Findings(Vec::new());
    let mut records = Records::default();
    for (file, found) in lifecycle::read(project)? {
        match found {
            Ok(found) => records.0.extend(found),
            Err((line, message)) => {
                let (rule, severity) = (Rule::BrokenChange, Severity::Error);
                findings.add(rule, severity, &file, line, message);
            }
        }
    }
    if records.0.is_empty() {
        return Ok(findings.0);
    }
    let mut defined: BTreeMap<&str, &str> = BTreeMap::new();
    for item in documents.iter().flat_map(|document| &document.items) {
        let highest = defined.entry(&item.key).or_insert(&item.id);
        if revision(&item.id) > revision(highest) {
            *highest = &item.id;
        }
    }
    let known = Known {
        defined,
        records: &records.0,
    };
    for (at, record) in records.0.iter().enumerate() {
        known.successors(record, &mut findings);
        known.predecessors(at, record, &mut findings);
    }
    circles(&records.0, &mut findings);
    known.history(project, &mut findings);
    Ok(findings.0)
}

impl<'a> Known<'a> {
    /// The records that end a requirement or give it a new revision, with the
    /// ID that they name.
    fn ends(&self, key: &'a str) -> impl Iterator<Item = (usize, &'a Record, &'a str)> {
        let records = self.records.iter().enumerate();
        let records = records.filter(|(_, record)| record.change.is_end());
        records.filter_map(move |(at, record)| Some((at, record, record.change.old(key)?)))
    }

    /// Whether the new requirements exist, or existed.
    fn successors(&self, record: &Record, findings: &mut Findings) {
        for id in &record.change.to {
            let later = self.ends(key(id)).map(|(_, _, old)| old);
            let mut later = later.chain(self.defined.get(key(id)).copied());
            if later.any(|later| revision(later) >= revision(id)) {
                continue;
            }
            let message = match self.defined.get(key(id)) {
                Some(now) => format!("{id} never existed, the requirement is {now}"),
                None => {
                    format!("there is no requirement {id}, and no record says what became of it")
                }
            };
            findings.broken(record, message);
        }
    }

    /// Whether the old requirements are gone, and only once.
    fn predecessors(&self, at: usize, record: &Record, findings: &mut Findings) {
        for id in &record.change.from {
            let now = self.defined.get(key(id));
            if !record.change.is_end() {
                match now {
                    Some(now) if revision(now) < revision(id) => findings.broken(
                        record,
                        format!("{id} never existed, the requirement is {now}"),
                    ),
                    None if self.ends(key(id)).next().is_none() => findings.broken(
                        record,
                        format!("{id} is deprecated and does not exist; record what became of it"),
                    ),
                    _ => {}
                }
                continue;
            }
            let next = record.change.lives_on(id);
            if let Some(next) = next
                && revision(next) <= revision(id)
            {
                let message = format!("{next} goes on from {id}, so it needs a higher revision");
                findings.broken(record, message);
            }
            // A requirement can end once, and each of its revisions change once.
            let other = self.ends(key(id)).find(|(other, earlier, old)| {
                *other != at
                    && (revision(old), *other) <= (revision(id), at)
                    && (revision(old) == revision(id) || earlier.change.lives_on(old).is_none())
            });
            if let Some((_, earlier, _)) = other {
                let place = earlier.place();
                findings.broken(record, format!("{place} already says what became of {id}"));
            } else if let (None, Some(now)) = (next, now) {
                let (rule, severity) = (Rule::ReusedId, Severity::Error);
                let message = format!(
                    "{}, but {now} is defined; an ID is not used again",
                    record.change.text()
                );
                findings.add(rule, severity, &record.file, record.line, message);
            }
        }
    }
}

/// Requirements that come from themselves over other ones.
fn circles(records: &[Record], findings: &mut Findings) {
    let mut reported: BTreeSet<&str> = BTreeSet::new();
    for record in records.iter().filter(|record| record.change.is_end()) {
        for start in record.change.from.iter().map(|id| key(id)) {
            let mut way = Vec::new();
            if !reported.contains(start) && leads_to(records, start, start, &mut way) {
                reported.extend(&way);
                way.insert(0, start);
                let way = way.join(" → ");
                findings.broken(record, format!("the changes go in a circle: {way}"));
            }
        }
    }
}

/// Whether the successors of `from` lead to `goal`. `way` has the steps that
/// were looked at, and in the end those that lead there.
fn leads_to<'a>(records: &'a [Record], from: &str, goal: &str, way: &mut Vec<&'a str>) -> bool {
    let mut open: Vec<(&str, Vec<&'a str>)> = vec![(from, Vec::new())];
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    while let Some((at, steps)) = open.pop() {
        let next = records.iter().filter(|record| record.change.is_end());
        let next = next.filter(|record| record.change.old(at).is_some());
        for next in next.flat_map(|record| &record.change.to) {
            let next = key(next);
            // The rest of a split keeps its ID.
            if next == at {
                continue;
            }
            let steps = [&steps[..], &[next]].concat();
            if next == goal {
                *way = steps;
                return true;
            }
            if seen.insert(next) {
                open.push((next, steps));
            }
        }
    }
    false
}

impl Known<'_> {
    /// Whether the old requirements ever existed, which only Git can tell.
    fn history(&self, project: &Project, findings: &mut Findings) {
        // A deprecated one is still there. Only an earlier revision is history.
        let is_past = |record: &Record, id: &str| {
            let now = self.defined.get(key(id));
            record.change.is_end() || now.is_none_or(|now| revision(now) > revision(id))
        };
        let mut old = Vec::new();
        for record in self.records {
            let ids = record.change.from.iter();
            old.extend(
                ids.filter(|id| is_past(record, id))
                    .map(|id| (record, id.as_str())),
            );
        }
        let keys: BTreeSet<&str> = old.iter().map(|(_, id)| key(id)).collect();
        if keys.is_empty() {
            return;
        }
        let history = git::versions_with(project, &keys.into_iter().collect::<Vec<_>>());
        let mut had = BTreeSet::new();
        for text in &history.texts {
            let document = Document::parse(String::new(), text);
            // A sample in a fence or a comment defined nothing.
            let items = document.items.iter();
            let items = items.filter(|item| !document.hidden[item.line]);
            had.extend(items.map(|item| (item.key.clone(), revision(&item.id))));
        }
        for (record, id) in old {
            if had.contains(&(key(id).to_string(), revision(id))) {
                continue;
            }
            let Some(reason) = &history.incomplete else {
                let message = format!("{id} never existed in the history of this branch");
                findings.broken(record, message);
                continue;
            };
            let (rule, severity) = (Rule::UnknownHistory, Severity::Warning);
            let message = format!("whether {id} existed is unknown: {reason}");
            findings.add(rule, severity, &record.file, record.line, message);
        }
    }
}
