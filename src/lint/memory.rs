//! Rules about the records of the project: `stack.md` and the decisions.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::document::Document;
use super::{Finding, Rule, Severity};
use crate::error::Result;
use crate::memory::adr::{ADR_DIR, Field};
use crate::memory::links::{Link, links};
use crate::memory::stack::STACK;
use crate::memory::{Adr, DIR, Register, Stack, Status};
use crate::project::Project;

/// Names of files in the directory that introduce the records.
const INDEXES: [&str; 2] = ["readme.md", "index.md"];

fn finding(rule: Rule, severity: Severity, file: &str, line: usize, message: String) -> Finding {
    Finding {
        rule,
        severity,
        file: file.to_string(),
        line: Some(line),
        message,
        ownership: None,
    }
}

fn error(rule: Rule, file: &str, line: usize, message: String) -> Finding {
    finding(rule, Severity::Error, file, line, message)
}

fn warning(rule: Rule, file: &str, line: usize, message: String) -> Finding {
    finding(rule, Severity::Warning, file, line, message)
}

// [impl:project-memory/fr-007#1]
/// `defined` has the items of the project without their revisions.
pub fn lint(
    project: &Project,
    documents: &[Document],
    defined: &HashSet<String>,
) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    if let Some(stack) = Stack::load(project)? {
        lint_links(project, STACK, &links(&stack.text), &mut findings);
        match &stack.entries {
            Err(problem) => {
                let message = format!("the stack cannot be read: {problem}");
                findings.push(error(Rule::StackTable, STACK, 1, message));
            }
            Ok(entries) => {
                for entry in entries {
                    // other problems are those of the links
                    let gone = entry
                        .evidence
                        .iter()
                        .filter(|evidence| evidence.word.is_some() && evidence.line.is_none());
                    for evidence in gone {
                        let word = evidence.word.as_deref().unwrap_or_default();
                        let message = format!(
                            "{} has no `{word}`, so the entry may be outdated",
                            evidence.target
                        );
                        findings.push(error(Rule::BrokenLink, STACK, entry.line, message));
                    }
                }
            }
        }
    }
    let register = Register::load(project)?;
    lint_numbers(&register, &mut findings);
    for record in &register.records {
        lint_record(project, record, defined, &mut findings);
    }
    lint_replacements(&register, &mut findings);
    lint_cycles(&register, &mut findings);

    // A broken link in a plan would hide the decision from its brief.
    for document in documents.iter().filter(|document| !document.is_tool_file()) {
        let links = links(&document.lines.join("\n"));
        let to_memory = links.into_iter().filter(|link| {
            let target = link.resolve(project, &document.path);
            target.is_some_and(|target| target.path.starts_with(project.root().join(DIR)))
        });
        let to_memory: Vec<Link> = to_memory.collect();
        lint_links(project, &document.path, &to_memory, &mut findings);
    }
    Ok(findings)
}

fn lint_links(project: &Project, file: &str, links: &[Link], findings: &mut Vec<Finding>) {
    for link in links {
        let target = link.resolve(project, file);
        if let Some(problem) = target.and_then(|target| target.problem(project)) {
            let message = format!("the link to {} is broken: {problem}", link.target);
            findings.push(error(Rule::BrokenLink, file, link.line, message));
        }
    }
}

fn lint_numbers(register: &Register, findings: &mut Vec<Finding>) {
    let mut first: BTreeMap<u32, &Adr> = BTreeMap::new();
    for record in &register.records {
        let line = record.lines.heading.map_or(1, |(line, _)| line);
        if let Some(other) = first.get(&record.number) {
            let message = format!(
                "{} is also the number of {}; give the newer record the next free number",
                record.id, other.file
            );
            findings.push(error(Rule::DecisionNumber, &record.file, line, message));
        } else {
            first.insert(record.number, record);
        }
        if let Some((line, number)) = record.lines.heading
            && number != record.number
        {
            let message = format!(
                "the heading has the number {number}, and the name of the file {}",
                record.number
            );
            findings.push(error(Rule::DecisionNumber, &record.file, line, message));
        }
    }
    for file in &register.others {
        let name = file.rsplit('/').next().unwrap_or_default();
        if !INDEXES.contains(&name.to_lowercase().as_str()) {
            let message =
                format!("no command reads this file; name a decision {ADR_DIR}/0001-its-title.md");
            findings.push(warning(Rule::DecisionNumber, file, 1, message));
        }
    }
}

fn lint_record(
    project: &Project,
    record: &Adr,
    defined: &HashSet<String>,
    findings: &mut Vec<Finding>,
) {
    let file = &record.file;
    lint_links(project, file, &record.links, findings);
    if record.status.is_none() {
        let known = Status::ALL.map(Status::as_str).join(", ");
        let (line, what) = match &record.lines.status {
            Some(field) => (
                field.line,
                format!("the status \"{}\" is unknown", field.value),
            ),
            None => (1, "there is no status above the first section".to_string()),
        };
        let message = format!("{what}; write **Status** and one of {known}");
        findings.push(error(Rule::DecisionStatus, file, line, message));
    }
    for (name, field) in [
        ("Supersedes", &record.lines.supersedes),
        ("Superseded by", &record.lines.superseded_by),
    ] {
        let Some(field) = field else { continue };
        let value = field
            .value
            .trim_matches(['-', '—', '–', '.', '*', '_', ' ']);
        if field.records.is_empty() && !value.is_empty() && !value.eq_ignore_ascii_case("none") {
            let message = format!("\"{name}\" names a decision without a link to its file");
            findings.push(warning(Rule::Replacement, file, field.line, message));
        }
    }
    // What a decision of the past was about may be gone.
    if matches!(record.status, Some(Status::Proposed | Status::Accepted)) {
        for (key, line) in record.requirements.iter().zip(&record.lines.requirements) {
            if !defined.contains(key) {
                let message = format!("{key} is not defined anywhere");
                findings.push(error(Rule::BrokenLink, file, *line, message));
            }
        }
    }
}

/// Both sides have to name each other once the new record was accepted.
fn lint_replacements(register: &Register, findings: &mut Vec<Finding>) {
    let line = |field: &Option<Field>| field.as_ref().map_or(1, |field| field.line);
    for record in &register.records {
        let file = &record.file;
        let was_accepted = matches!(
            record.status,
            Some(Status::Accepted | Status::Deprecated | Status::Superseded)
        );
        for old in record.supersedes.iter().filter(|_| was_accepted) {
            let Some(at) = register.with_file(old) else {
                continue; // a broken link, or no decision
            };
            let old = &register.records[at];
            if old.status != Some(Status::Superseded) || !old.superseded_by.contains(file) {
                let message = format!(
                    "{} supersedes {}, which does not say so; set its status to Superseded and link this \
                     record after \"Superseded by\"",
                    record.id, old.id
                );
                let line = line(&record.lines.supersedes);
                findings.push(warning(Rule::Replacement, file, line, message));
            }
        }
        if record.status == Some(Status::Superseded) && record.superseded_by.is_empty() {
            let message = "it is superseded, but there is no link to the new record".to_string();
            let line = line(&record.lines.status);
            findings.push(warning(Rule::Replacement, file, line, message));
        }
        for new in &record.superseded_by {
            let Some(at) = register.with_file(new) else {
                continue;
            };
            let new = &register.records[at];
            let problem = if record.status != Some(Status::Superseded) {
                format!("names {} as its successor, but is not superseded", new.id)
            } else if matches!(new.status, Some(Status::Proposed | Status::Rejected)) {
                format!(
                    "is superseded by {}, which is {}",
                    new.id,
                    new.status_text()
                )
            } else if !new.supersedes.contains(file) {
                format!(
                    "is superseded by {}, which does not name it after \"Supersedes\"",
                    new.id
                )
            } else {
                continue;
            };
            let message = format!("{} {problem}", record.id);
            let line = line(&record.lines.superseded_by);
            findings.push(warning(Rule::Replacement, file, line, message));
        }
    }
}

/// One finding for each group of records that replace each other in a circle.
fn lint_cycles(register: &Register, findings: &mut Vec<Finding>) {
    let records = &register.records;
    let next = |at: usize| -> BTreeSet<usize> {
        let named = records[at].superseded_by.iter();
        let named = named.filter_map(|file| register.with_file(file));
        let naming =
            (0..records.len()).filter(|&new| records[new].supersedes.contains(&records[at].file));
        named.chain(naming).collect()
    };
    let reached = |from: usize| {
        let mut found = BTreeSet::new();
        let mut open = vec![from];
        while let Some(at) = open.pop() {
            open.extend(next(at).into_iter().filter(|&new| found.insert(new)));
        }
        found
    };
    let reached: Vec<BTreeSet<usize>> = (0..records.len()).map(reached).collect();
    for at in 0..records.len() {
        let members = reached[at]
            .iter()
            .filter(|&&other| reached[other].contains(&at));
        let members: Vec<usize> = members.copied().collect();
        if members.first() != Some(&at) {
            continue;
        }
        let record = &records[at];
        let ids: Vec<&str> = members.iter().map(|&at| records[at].id.as_str()).collect();
        let field = record.lines.superseded_by.as_ref();
        let field = field.or(record.lines.supersedes.as_ref());
        let message = if members.len() == 1 {
            format!("{} replaces itself", record.id)
        } else {
            format!(
                "{} replace each other in a circle, so none is the current one",
                ids.join(", ")
            )
        };
        let line = field.map_or(1, |field| field.line);
        findings.push(error(Rule::Replacement, &record.file, line, message));
    }
}
