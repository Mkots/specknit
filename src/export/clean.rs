//! What a document says about its own history does not go along.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use super::rewrite::Names;
use super::{Document, Finding, LeftOut};
use crate::edges::table as edges;
use crate::lint::hidden_lines;
use crate::scenarios::table as scenarios;

// [impl:export/fr-003#1]
/// Remove the fields above the first section of a specification, which say
/// when and from which request it was made, and the answers of `clarify`.
/// Returns the numbers of the lines that stay.
pub fn spec(document: &mut Document, left_out: &mut Vec<LeftOut>) -> BTreeSet<usize> {
    static FIELD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*\*\*(?:Feature Branch|Created|Status|Input|Feature|Date|Branch)\*\*\s*:|^\s*\*\*(?:Feature Branch|Created|Status|Input|Feature|Date|Branch):\*\*")
            .expect("the pattern is a valid constant")
    });
    let lines: Vec<String> = document.text.lines().map(str::to_string).collect();
    let hidden = hidden_lines(&lines);
    let mut kept: Vec<&str> = Vec::new();
    let mut numbers = BTreeSet::new();
    let (mut in_head, mut in_field, mut in_answers) = (true, false, false);
    let mut fields = false;
    for (index, (line, hidden)) in lines.iter().zip(hidden).enumerate() {
        let is_section = !hidden && (line.starts_with("## ") || line.starts_with("# "));
        if is_section {
            in_head &= line.starts_with("# ");
            in_answers = line
                .trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case("clarifications");
            if in_answers {
                left_out.push(LeftOut {
                    path: format!("{}#clarifications", document.source),
                    reason: "the requirements have the answers".to_string(),
                });
            }
        }
        in_field = in_head && (FIELD.is_match(line) || (in_field && !line.trim().is_empty()));
        fields |= in_field;
        let is_blank = |line: &str| line.trim().is_empty();
        let is_double = is_blank(line) && kept.last().is_some_and(|last| is_blank(last));
        if !in_field && !in_answers && !(is_double && in_head) {
            kept.push(line);
            numbers.insert(index + 1);
        }
    }
    if fields {
        left_out.push(LeftOut {
            path: document.source.clone(),
            reason: "the fields above the first section".to_string(),
        });
    }
    document.text = kept.join("\n") + "\n";
    numbers
}

/// A cell as it is written in a table.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn title(document: &Document, fallback: &str) -> String {
    let title = document.text.lines().find(|line| line.starts_with("# "));
    title.unwrap_or(fallback).to_string()
}

/// The scenarios that apply, without who reviewed them and where they ran.
/// `None` if there are none.
pub fn scenarios(
    document: &Document,
    names: &Names,
    findings: &mut Vec<Finding>,
) -> Option<String> {
    let rows = match scenarios::parse(&document.text) {
        Ok(rows) => rows,
        Err(reason) => {
            findings.push(Finding::file(&document.source, reason));
            return None;
        }
    };
    let mut lines = Vec::new();
    for row in rows {
        let mut problems = Vec::new();
        match row.applies.to_ascii_lowercase().as_str() {
            "no" => continue,
            "yes" => {}
            _ => problems.push(format!("the scenario \"{}\" is undecided", row.name)),
        }
        let tests = row.tests.join(", ");
        let cells = [
            &row.name,
            &row.kind,
            &row.requirement,
            &row.contract,
            &tests,
        ];
        let [name, kind, requirement, contract, tests] =
            cells.map(|text| cell(&names.line(text, false, document, &mut problems)));
        lines.push(format!(
            "| {name} | {kind} | yes | {requirement} | {contract} | {tests} |"
        ));
        add(problems, document, row.line, findings);
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "{}\n\n| Scenario | Kind | Applies | Requirement | Contract | Tests |\n\
         |----------|------|---------|-------------|----------|-------|\n{}\n",
        names.line(
            &title(document, "# Scenarios"),
            false,
            document,
            &mut Vec::new()
        ),
        lines.join("\n")
    ))
}

/// The accepted edge cases, without who decided them and why. The last column
/// is filled in by the caller.
pub fn edges(document: &Document, names: &Names, findings: &mut Vec<Finding>) -> Option<String> {
    let entries = match edges::parse(&document.text) {
        Ok(entries) => entries,
        Err(reason) => {
            findings.push(Finding::file(&document.source, reason));
            return None;
        }
    };
    let mut lines = Vec::new();
    for entry in entries {
        let mut problems = Vec::new();
        match entry.decision.as_str() {
            "dismissed" | "not applicable" => continue,
            "accepted" => {}
            _ => problems.push(format!("the edge case \"{}\" is undecided", entry.name)),
        }
        let cells = [&entry.name, &entry.requirement, &entry.expected];
        let [name, requirement, expected] =
            cells.map(|text| cell(&names.line(text, false, document, &mut problems)));
        lines.push(format!(
            "| {name} | {requirement} | accepted | {expected} | spec.md | | | {CHECKED} |"
        ));
        add(problems, document, entry.line, findings);
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "{}\n\n| Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
         |------|-------------|----------|----------|--------|--------|------------|-----------------|\n{}\n",
        names.line(
            &title(document, "# Edge cases"),
            false,
            document,
            &mut Vec::new()
        ),
        lines.join("\n")
    ))
}

/// Stands for the fingerprint of the requirement until all texts are finished.
pub const CHECKED: &str = "[FINGERPRINT]";

fn add(problems: Vec<String>, document: &Document, line: usize, findings: &mut Vec<Finding>) {
    findings.extend(problems.into_iter().map(|message| Finding {
        file: document.source.clone(),
        line: Some(line),
        message,
    }));
}
