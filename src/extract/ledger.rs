//! The tables in `evidence.md` and `inventory.md` as written.

use crate::scenarios::table::{plain, records};

/// One line of `evidence.md`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Candidate {
    pub line: usize,
    pub requirement: String,
    pub basis: String,
    /// With its markup.
    pub evidence: String,
    pub flag: String,
    pub decision: String,
    pub reason: String,
    pub decided_by: String,
    pub checked_against: String,
}

/// One line of `inventory.md`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub line: usize,
    pub name: String,
    pub kind: String,
    pub state: String,
    pub requirements: Vec<String>,
    pub reason: String,
}

const CANDIDATE: [&str; 8] = [
    "requirement",
    "basis",
    "evidence",
    "flag",
    "decision",
    "reason",
    "decided by",
    "checked against",
];
const ENTRY: [&str; 5] = ["entry", "kind", "state", "requirements", "reason"];

fn word(cell: &str) -> String {
    plain(cell).to_lowercase()
}

/// The ID in a cell, in the form of a key: with its kind, without a revision.
pub fn key(cell: &str) -> String {
    let id = plain(cell);
    let id = id.split('#').next().unwrap_or_default();
    match id.contains(':') || id.is_empty() {
        true => id.to_string(),
        false => format!("req:{id}"),
    }
}

/// The IDs in a cell, separated by commas.
pub fn keys(cell: &str) -> Vec<String> {
    let keys = cell.split(',').map(key);
    keys.filter(|key| !key.is_empty()).collect()
}

// [impl:extract/fr-003#1]
/// The lines of `evidence.md`. An error says what is wrong with the document.
pub fn candidates(text: &str) -> Result<Vec<Candidate>, String> {
    let lines = records(text, &CANDIDATE)?.into_iter().map(|record| {
        let mut line = Candidate {
            line: record.line,
            ..Candidate::default()
        };
        for (name, cell) in record.cells {
            match name.as_str() {
                "requirement" => line.requirement = key(&cell),
                "basis" => line.basis = word(&cell),
                "evidence" => line.evidence = cell,
                "flag" => line.flag = word(&cell),
                "decision" => line.decision = word(&cell),
                "reason" => line.reason = cell,
                "decided by" => line.decided_by = cell,
                "checked against" => line.checked_against = plain(&cell),
                _ => {}
            }
        }
        line
    });
    Ok(lines.collect())
}

/// The lines of `inventory.md`.
pub fn entries(text: &str) -> Result<Vec<Entry>, String> {
    let lines = records(text, &ENTRY)?.into_iter().map(|record| {
        let mut line = Entry {
            line: record.line,
            ..Entry::default()
        };
        for (name, cell) in record.cells {
            match name.as_str() {
                "entry" => line.name = plain(&cell),
                "kind" => line.kind = word(&cell),
                "state" => line.state = word(&cell),
                "requirements" => line.requirements = keys(&cell),
                "reason" => line.reason = cell,
                _ => {}
            }
        }
        line
    });
    Ok(lines.collect())
}
