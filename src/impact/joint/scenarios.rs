//! Scenarios that the base has and the project has not.

use std::collections::BTreeMap;

use super::report::{Code, Finding, Part, What};
use crate::documents::{self, Row};
use crate::error::Result;
use crate::feature;
use crate::files::read_text_optional;
use crate::project::Project;
use crate::review::Compared;
use crate::scenarios::position;
use crate::snapshot::Snapshot;

/// The ID group and the table of a feature, or why there is none.
struct Table {
    group: String,
    rows: std::result::Result<Vec<Row>, String>,
}

// [impl:joint-change/fr-004#1]
/// Add one finding for each scenario of a requirement that is still there.
pub(super) fn removed(
    snapshot: &Snapshot,
    compared: &Compared,
    found: &mut Vec<Finding>,
) -> Result<()> {
    let changed = &compared.review.comparison.changed_files;
    let is_changed = |dir: &str| changed.contains_key(&file_in(dir));
    let earlier = tables(&compared.before.project, is_changed)?;
    let now = tables(&snapshot.project, is_changed)?;
    let requirements = snapshot.requirements()?;
    // A feature can move to another directory.
    let about = |table: &Table, row: &Row| {
        let index = position(requirements, &table.group, &row.requirement);
        index.map(|index| requirements.items[index].key.clone())
    };
    let mut all: Vec<(&Row, Option<String>)> = Vec::new();
    for (dir, table) in &now {
        match &table.rows {
            Ok(rows) => {
                let rows = rows.iter().filter(|row| applies(row));
                all.extend(rows.map(|row| (row, about(table, row))));
            }
            Err(reason) => found.push(unreadable(dir, reason)),
        }
    }
    for (dir, table) in &earlier {
        let rows = match &table.rows {
            Ok(rows) => rows,
            Err(reason) => {
                found.push(unreadable(dir, &format!("in the base, {reason}")));
                continue;
            }
        };
        if now.get(dir).is_some_and(|now| now.rows.is_err()) {
            continue;
        }
        for row in rows.iter().filter(|row| applies(row)) {
            let is_same = |other: &Row| match (row.id.as_str(), other.id.as_str()) {
                ("", _) | (_, "") => other.name == row.name,
                (id, other) => id == other,
            };
            // With the same requirement and tests, it only has another name.
            let is_renamed = |other: &Row| {
                !row.tests.is_empty()
                    && other.tests == row.tests
                    && !rows.iter().any(|earlier| earlier.name == other.name)
            };
            let key = about(table, row);
            let mut others = all.iter().filter(|(_, other)| *other == key);
            if others.any(|(other, _)| is_same(other) || is_renamed(other)) {
                continue;
            }
            let Some(index) = position(requirements, &table.group, &row.requirement) else {
                continue;
            };
            let reason = "a scenario of it is gone or does not apply any more";
            let part = Part::new(What::RemovedScenario, &file_in(dir), row.line);
            found.push(Finding {
                scenario: Some(row.name.clone()),
                test_changes: vec![part.saying(&format!("\"{}\"", row.name))],
                notes: match row.tests.is_empty() {
                    true => Vec::new(),
                    false => vec![format!("it named {}", row.tests.join(", "))],
                },
                ..Finding::new(
                    Code::ScenarioRemoved,
                    Some(&requirements.items[index]),
                    reason,
                )
            });
        }
    }
    Ok(())
}

fn applies(row: &Row) -> bool {
    !row.applies.eq_ignore_ascii_case("no")
}

fn file_in(dir: &str) -> String {
    format!("{dir}/scenarios.md")
}

fn unreadable(dir: &str, reason: &str) -> Finding {
    let file = file_in(dir);
    Finding {
        needs_review: true,
        notes: vec![reason.to_string()],
        test_changes: vec![Part::new(What::File, &file, 1)],
        ..Finding::new(
            Code::Unknown,
            None,
            format!("nobody can tell which scenarios {file} lost"),
        )
    }
}

/// The tables of the features, by directory.
fn tables(project: &Project, is_wanted: impl Fn(&str) -> bool) -> Result<BTreeMap<String, Table>> {
    let mut tables = BTreeMap::new();
    for feature in project.features()? {
        let dir = project.relative(&feature.dir);
        if !is_wanted(&dir) {
            continue;
        }
        let text = match read_text_optional(&feature.dir.join("scenarios.md")) {
            Ok(Some(text)) => text,
            Ok(None) => continue,
            Err(error) => {
                let (group, rows) = (String::new(), Err(error.to_string()));
                tables.insert(dir, Table { group, rows });
                continue;
            }
        };
        let status = feature::status(project, Some(&dir));
        let (group, rows) = match status {
            Ok(status) => (status.group, documents::scenarios(&text)),
            Err(error) => (String::new(), Err(error.to_string())),
        };
        tables.insert(dir, Table { group, rows });
    }
    Ok(tables)
}
