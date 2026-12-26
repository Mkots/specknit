//! How the documents of a project are written: lines that are no text, tables,
//! and the table in `scenarios.md`. What is in a document, and whether it is
//! right, is up to the modules that ask.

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
    /// Why the scenario needs no other projects.
    pub reason: String,
    pub reviewed: String,
}

/// The columns that every table of scenarios needs.
const REQUIRED: [&str; 4] = ["scenario", "applies", "requirement", "tests"];

// [impl:scenarios/fr-002#1]
/// The rows of every table with the columns of the template, in any order. An
/// error says what is wrong with the document.
pub fn scenarios(text: &str) -> Result<Vec<Row>, String> {
    let rows = records(text, &REQUIRED)?.into_iter().map(|record| {
        let mut row = Row {
            line: record.line,
            ..Row::default()
        };
        for (name, cell) in record.cells {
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
                "reason" => row.reason = cell,
                "reviewed" => row.reviewed = cell,
                _ => {}
            }
        }
        row
    });
    Ok(rows.collect())
}

fn list(cell: &str) -> Vec<String> {
    let entries = cell.split(',').map(plain);
    entries.filter(|entry| !entry.is_empty()).collect()
}

/// One line of any table, with the names of the columns in lower case.
#[derive(Debug)]
pub struct Record {
    pub line: usize,
    pub cells: Vec<(String, String)>,
}

/// The lines of every table whose first column is the first of `required`. The
/// others can be in any order.
pub fn records(text: &str, required: &[&str]) -> Result<Vec<Record>, String> {
    let first = required.first().copied().unwrap_or_default();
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
            if names.first().is_some_and(|name| name == first) {
                let missing = required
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
        rows.push(Record {
            line: index + 1,
            cells: header.iter().cloned().zip(cells).collect(),
        });
    }
    if found {
        Ok(rows)
    } else {
        let first = first[..1].to_uppercase() + &first[1..];
        Err(format!(
            "there is no table that starts with the column {first}"
        ))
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

pub fn plain(cell: &str) -> String {
    cell.trim_matches(['`', '*', ' ']).to_string()
}

/// The path in a cell, which can be a Markdown link.
pub fn target(cell: &str) -> String {
    let link = cell
        .split_once("](")
        .and_then(|(_, rest)| rest.split_once(')'));
    plain(link.map_or(cell, |(target, _)| target))
}

/// Marks the lines inside code fences (delimiters included) and HTML comments.
pub fn hidden_lines(lines: &[String]) -> Vec<bool> {
    let mut fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    lines
        .iter()
        .map(|line| {
            if let Some((marker, length)) = fence {
                if let Some((other, count, info)) = fence_run(line)
                    && other == marker
                    && count >= length
                    && info.trim().is_empty()
                {
                    fence = None;
                }
                return true;
            }
            if !in_comment && let Some((marker, count, info)) = fence_run(line) {
                // ```code``` on one line is an inline span, not a fence
                if marker == '~' || !info.contains('`') {
                    fence = Some((marker, count));
                    return true;
                }
            }
            let was_in_comment = in_comment;
            in_comment = ends_in_comment(line, in_comment);
            was_in_comment
        })
        .collect()
}

/// The marker, its length and the rest of a line that starts with a fence.
/// Any indentation counts, since a fence may sit inside a list item.
fn fence_run(line: &str) -> Option<(char, usize, &str)> {
    let text = line.trim_start();
    let marker = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let count = text.chars().take_while(|&c| c == marker).count();
    (count >= 3).then(|| (marker, count, &text[count..]))
}

/// Whether an HTML comment is still open after `line`. A comment opener in
/// inline code is text.
fn ends_in_comment(line: &str, mut in_comment: bool) -> bool {
    let mut at = 0;
    loop {
        let delimiter = if in_comment { "-->" } else { "<!--" };
        let Some(found) = line[at..].find(delimiter) else {
            return in_comment;
        };
        let start = at + found;
        let in_code = !in_comment && !line[..start].matches('`').count().is_multiple_of(2);
        if !in_code {
            in_comment = !in_comment;
        }
        at = start + delimiter.len();
    }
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
        let rows = scenarios(text).unwrap();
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
            let error = scenarios(text).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn hides_fences_and_comments() {
        let hidden = |text: &str| {
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            hidden_lines(&lines)
        };
        assert_eq!(
            hidden("a\n```md\nb\n```\nc"),
            [false, true, true, true, false]
        );
        assert_eq!(hidden("````\n```\n````\nc"), [true, true, true, false]);
        assert_eq!(hidden("a <!-- b\nc\n--> d\ne"), [false, true, true, false]);
        assert_eq!(hidden("use `<!--` here\nb"), [false, false]);
        assert_eq!(hidden("<!-- a --> b\nc"), [false, false]);
        assert_eq!(hidden("use `<!--` <!-- b\nc"), [false, true]);
    }
}
