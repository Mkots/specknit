//! The table in `edges.md` as written.

use crate::scenarios::table::{plain, records};

/// One line of the table.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub line: usize,
    pub name: String,
    pub requirement: String,
    pub decision: String,
    pub expected: String,
    pub source: String,
    pub reason: String,
    pub decided_by: String,
    pub checked_against: String,
}

const REQUIRED: [&str; 8] = [
    "case",
    "requirement",
    "decision",
    "expected",
    "source",
    "reason",
    "decided by",
    "checked against",
];

// [impl:edges/fr-003#1]
/// The lines of every table with the columns of the template. An error says
/// what is wrong with the document.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let entries = records(text, &REQUIRED)?.into_iter().map(|record| {
        let mut entry = Entry {
            line: record.line,
            ..Entry::default()
        };
        for (name, cell) in record.cells {
            match name.as_str() {
                "case" => entry.name = cell,
                "requirement" => entry.requirement = plain(&cell),
                "decision" => entry.decision = plain(&cell).to_ascii_lowercase(),
                "expected" => entry.expected = cell,
                "source" => entry.source = cell,
                "reason" => entry.reason = cell,
                "decided by" => entry.decided_by = cell,
                "checked against" => entry.checked_against = plain(&cell),
                _ => {}
            }
        }
        entry
    });
    Ok(entries.collect())
}
