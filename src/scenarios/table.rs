//! The table in `scenarios.md` as written.

use crate::lint::hidden_lines;

/// One line of the table.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub line: usize,
    /// From an optional column. Empty if there is none.
    pub id: String,
    pub name: String,
    pub kind: String,
    pub applies: String,
    pub requirement: String,
    pub contract: String,
    pub tests: Vec<String>,
    pub projects: Vec<String>,
    pub reviewed: String,
}

/// The columns that every table of scenarios needs.
const REQUIRED: [&str; 4] = ["scenario", "applies", "requirement", "tests"];

// [impl:scenarios/fr-002#1]
/// The rows of every table with the columns of the template, in any order. An
/// error says what is wrong with the document.
pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let hidden = hidden_lines(&lines);
    let mut rows = Vec::new();
    // The header of the table that the current line belongs to.
    let mut header: Option<Vec<String>> = None;
    let mut found = false;
    let mut in_table = false;
    for (index, line) in lines.iter().enumerate() {
        let cells = cells(line).filter(|_| !hidden[index]);
        let Some(cells) = cells else {
            in_table = false;
            header = None;
            continue;
        };
        if !in_table {
            in_table = true;
            let names: Vec<String> = cells.iter().map(|cell| cell.to_ascii_lowercase()).collect();
            if names.first().is_some_and(|name| name == "scenario") {
                let missing = REQUIRED
                    .iter()
                    .find(|name| !names.iter().any(|n| n == *name));
                if let Some(missing) = missing {
                    return Err(format!(
                        "line {}: the column {missing} is missing",
                        index + 1
                    ));
                }
                header = Some(names);
                found = true;
            }
            continue;
        }
        let Some(header) = &header else {
            continue;
        };
        if cells
            .iter()
            .all(|cell| !cell.is_empty() && cell.trim_matches([':', '-']).is_empty())
        {
            continue; // the line below the header
        }
        if cells.len() != header.len() {
            return Err(format!(
                "line {}: {} cells for {} columns; write \\| for a | in a cell",
                index + 1,
                cells.len(),
                header.len()
            ));
        }
        let mut row = Row {
            line: index + 1,
            ..Row::default()
        };
        for (name, cell) in header.iter().zip(cells) {
            match name.as_str() {
                "scenario" => {
                    row.name = cell.split_whitespace().collect::<Vec<_>>().join(" ");
                }
                "id" => row.id = plain(&cell),
                "kind" => row.kind = cell,
                "applies" => row.applies = plain(&cell),
                "requirement" => row.requirement = plain(&cell),
                "contract" => row.contract = target(&cell),
                "tests" => row.tests = list(&cell),
                "projects" => row.projects = list(&cell),
                "reviewed" => row.reviewed = cell,
                _ => {}
            }
        }
        rows.push(row);
    }
    if found {
        Ok(rows)
    } else {
        Err("there is no table that starts with the column Scenario".to_string())
    }
}

/// The cells of a table row, or `None` for any other line.
fn cells(line: &str) -> Option<Vec<String>> {
    let row = line.trim().strip_prefix('|')?;
    let mut cells = vec![String::new()];
    let mut escaped = false;
    for c in row.chars() {
        let cell = cells.last_mut().expect("there is always a cell");
        match c {
            '|' if escaped => {
                cell.pop();
                cell.push('|');
            }
            '|' => cells.push(String::new()),
            c => cell.push(c),
        }
        escaped = c == '\\' && !escaped;
    }
    // what follows the last bar is no cell
    if cells.last().is_some_and(|cell| cell.trim().is_empty()) {
        cells.pop();
    }
    Some(cells.iter().map(|cell| cell.trim().to_string()).collect())
}

fn plain(cell: &str) -> String {
    cell.trim_matches(['`', '*', ' ']).to_string()
}

fn list(cell: &str) -> Vec<String> {
    let entries = cell.split(',').map(plain);
    entries.filter(|entry| !entry.is_empty()).collect()
}

/// The path in a cell, which can be a Markdown link.
fn target(cell: &str) -> String {
    let link = cell
        .split_once("](")
        .and_then(|(_, rest)| rest.split_once(')'));
    plain(link.map_or(cell, |(target, _)| target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_found_by_name() {
        let text = "| Other | Table |\n|---|---|\n| a | b |\n\n\
                    | Scenario | Tests | Requirement | Applies | Contract | Note |\n\
                    |:--|--:|---|---|---|---|\n\
                    | Pay \\| wait | `test:a/b`, test:a/c | **FR-001** | Yes | [api](contracts/api.md#pay) | |\n";
        let rows = parse(text).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!((row.line, row.name.as_str()), (7, "Pay | wait"));
        assert_eq!(row.tests, ["test:a/b", "test:a/c"]);
        assert_eq!(
            (row.requirement.as_str(), row.applies.as_str()),
            ("FR-001", "Yes")
        );
        assert_eq!(row.contract, "contracts/api.md#pay");
    }

    #[test]
    fn a_broken_table_is_an_error() {
        for (text, reason) in [
            ("No table.\n", "no table"),
            ("| Scenario | Applies |\n|---|---|\n", "column requirement"),
            (
                "| Scenario | Applies | Requirement | Tests |\n|---|---|---|---|\n| a | b |\n",
                "line 3: 2 cells",
            ),
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }
}
