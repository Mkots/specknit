//! All decision records, and `specknit adr`.

use std::collections::BTreeSet;

use serde::Serialize;

use super::adr::{ADR_DIR, Adr, Status, id, number_of};
use crate::error::{Error, Result};
use crate::feature;
use crate::files;
use crate::output::Report;
use crate::project::Project;
use crate::scaffold::templates;

/// The records of a project, by number.
#[derive(Debug, Default)]
pub struct Register {
    pub records: Vec<Adr>,
    /// Markdown files without a number, which are no records.
    pub others: Vec<String>,
}

impl Register {
    /// A missing directory has no records.
    pub fn load(project: &Project) -> Result<Self> {
        let dir = project.root().join(ADR_DIR);
        let entries = match std::fs::read_dir(&dir) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            entries => entries.map_err(Error::io("read", &dir))?,
        };
        let mut register = Self::default();
        for entry in entries {
            let path = entry.map_err(Error::io("read", &dir))?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !name.ends_with(".md") || !path.is_file() {
                continue;
            }
            let file = format!("{ADR_DIR}/{name}");
            let Some(number) = number_of(&name) else {
                register.others.push(file);
                continue;
            };
            let bytes = std::fs::read(&path).map_err(Error::io("read", &path))?;
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let record = Adr::parse(project, number, file, text);
            register.records.push(record);
        }
        register
            .records
            .sort_by(|a, b| (a.number, &a.file).cmp(&(b.number, &b.file)));
        register.others.sort();
        Ok(register)
    }

    pub fn with_file(&self, file: &str) -> Option<usize> {
        self.records.iter().position(|record| record.file == file)
    }

    /// The record that a user names as `0001`, `1` or `ADR-0001`.
    pub fn named(&self, name: &str) -> Result<usize> {
        let number = parse_number(name)
            .ok_or_else(|| Error::usage(format!("\"{name}\" is no number of a decision")))?;
        let mut found = (0..self.records.len()).filter(|&at| self.records[at].number == number);
        match (found.next(), found.next()) {
            (Some(at), None) => Ok(at),
            (Some(a), Some(b)) => Err(Error::usage(format!(
                "{} is used twice, in {} and {}; give one of them a new number",
                id(number),
                self.records[a].file,
                self.records[b].file
            ))),
            (None, _) => Err(Error::usage(format!(
                "there is no {} in {ADR_DIR}; `specknit adr list` shows all",
                id(number)
            ))),
        }
    }

    /// The accepted record that replaced a superseded one in the end. `None` if
    /// the links go in a circle or lead to one that is not in force.
    pub fn successor(&self, at: usize) -> Option<usize> {
        let mut seen = BTreeSet::from([at]);
        let mut current = at;
        while self.records[current].status == Some(Status::Superseded) {
            let next = self.records[current].superseded_by.first()?;
            current = self.with_file(next)?;
            if !seen.insert(current) {
                return None;
            }
        }
        let is_accepted = self.records[current].status == Some(Status::Accepted);
        (current != at && is_accepted).then_some(current)
    }

    /// The proposals to replace a record.
    pub fn proposals(&self, at: usize) -> Vec<&Adr> {
        let file = &self.records[at].file;
        let records = self.records.iter();
        records
            .filter(|r| r.status == Some(Status::Proposed) && r.supersedes.contains(file))
            .collect()
    }
}

/// Whether a text can only be the number of a decision, such as `ADR-0001`.
pub fn is_number(name: &str) -> bool {
    name.get(..3)
        .is_some_and(|start| start.eq_ignore_ascii_case("adr"))
        && parse_number(name).is_some()
}

fn parse_number(name: &str) -> Option<u32> {
    let digits = match name.get(..3) {
        Some(start) if start.eq_ignore_ascii_case("adr") => {
            name[3..].strip_prefix('-').unwrap_or(&name[3..])
        }
        _ => name,
    };
    let is_number = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    is_number.then(|| digits.parse().ok()).flatten()
}

#[derive(Debug, Serialize)]
pub struct NewReport {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub file: String,
}

// [impl:project-memory/fr-004#1]
/// Create the next record as a proposal.
pub fn new(project: &Project, title: &str) -> Result<NewReport> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(Error::usage("the title of the decision is empty"));
    }
    if title.contains("<!--") {
        return Err(Error::usage("the title would start a comment in Markdown"));
    }
    let template = templates::resolve(project, templates::ADR)?;
    let slug = Some(feature::slug(&title)).filter(|slug| !slug.is_empty());
    let slug = slug.unwrap_or_else(|| "decision".to_string());
    // The number and the file are one step for all sessions.
    let _lock = feature::lock(project)?;
    let last = Register::load(project)?.records.last().map(|r| r.number);
    let number = last.unwrap_or(0).checked_add(1);
    let number = number.ok_or_else(|| Error::usage("there is no higher number"))?;
    let today = jiff::ZonedDateTime::now().date().to_string();
    let digits = format!("{number:04}");
    let values = [
        ("[NUMBER]", digits.as_str()),
        ("[TITLE]", &title),
        ("[DATE]", &today),
    ];
    let text = templates::render(&template, &values);
    let file = format!("{ADR_DIR}/{digits}-{slug}.md");
    if !files::create(project.root(), &project.root().join(&file), &text)? {
        return Err(Error::usage(format!("{file} appeared just now; try again")));
    }
    let record = Adr::parse(project, number, file, text);
    Ok(NewReport {
        id: record.id,
        title,
        status: Status::Proposed,
        file: record.file,
    })
}

impl Report for NewReport {
    fn text(&self) -> String {
        format!(
            "{} was created as a proposal: {}\nFill it in. A person accepts or rejects it by changing its status",
            self.id, self.file
        )
    }
}

#[derive(Debug, Serialize)]
pub struct ListReport {
    pub decisions: Vec<Listed>,
    /// Files whose status is missing or unknown. They are here with any filter.
    pub unreadable: Vec<String>,
    /// How many records there are.
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct Listed {
    #[serde(flatten)]
    pub record: Adr,
    /// What replaced a superseded record in the end.
    pub current: Option<String>,
}

// [impl:project-memory/fr-005#1]
/// The records, or only those with one status.
pub fn list(project: &Project, status: Option<Status>) -> Result<ListReport> {
    let register = Register::load(project)?;
    let records = register.records.iter().enumerate();
    let chosen = records
        .clone()
        .filter(|(_, r)| status.is_none() || r.status == status);
    let decisions = chosen.map(|(at, record)| Listed {
        record: record.clone(),
        current: current(&register, at),
    });
    Ok(ListReport {
        decisions: decisions.collect(),
        unreadable: records
            .filter(|(_, record)| record.status.is_none())
            .map(|(_, record)| record.file.clone())
            .collect(),
        total: register.records.len(),
    })
}

fn current(register: &Register, at: usize) -> Option<String> {
    let successor = register.successor(at)?;
    Some(register.records[successor].id.clone())
}

impl Report for ListReport {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for Listed { record, current } in &self.decisions {
            let successor = current.as_ref();
            let successor = successor.map_or(String::new(), |id| format!("  → {id}"));
            lines.push(format!(
                "{}  {:<10}  {}{successor}  {}",
                record.id,
                record.status_text(),
                record.title,
                record.file
            ));
        }
        if self.total == 0 {
            lines.push(format!("There are no decisions in {ADR_DIR}"));
        } else if lines.is_empty() {
            lines.push(format!("None of the {} decisions fits", self.total));
        }
        let unreadable = self.unreadable.iter();
        lines.extend(
            unreadable
                .map(|file| format!("⚠ {file} has no known status, so it may be missing here")),
        );
        lines.join("\n")
    }
}

#[derive(Debug, Serialize)]
pub struct ShowReport {
    #[serde(flatten)]
    pub record: Adr,
    /// What replaced it in the end, if it was superseded.
    pub current: Option<String>,
    /// Records that nobody has accepted yet and that would replace it.
    pub proposals: Vec<String>,
    pub text: String,
}

pub fn show(project: &Project, name: &str) -> Result<ShowReport> {
    let register = Register::load(project)?;
    let at = register.named(name)?;
    let record = register.records[at].clone();
    let proposals = register.proposals(at).into_iter();
    Ok(ShowReport {
        current: current(&register, at),
        proposals: proposals.map(|record| record.id.clone()).collect(),
        text: record.text.clone(),
        record,
    })
}

impl Report for ShowReport {
    fn text(&self) -> String {
        let record = &self.record;
        let mut lines = vec![format!(
            "{}  {}  {}",
            record.id,
            record.status_text(),
            record.file
        )];
        if let Some(current) = &self.current {
            lines.push(format!("Superseded. The current decision is {current}"));
        }
        if !self.proposals.is_empty() {
            let proposals = self.proposals.join(", ");
            lines.push(format!("{proposals} would replace it, and is not accepted"));
        }
        if !record.requirements.is_empty() {
            lines.push(format!("Names {}", record.requirements.join(", ")));
        }
        lines.extend([String::new(), self.text.trim_end().to_string()]);
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_can_be_named_in_several_ways() {
        for name in ["1", "0001", "ADR-0001", "adr-1", "ADR1"] {
            assert_eq!(parse_number(name), Some(1), "{name}");
        }
        for name in ["", "ADR-", "ADR-1a", "-1", "auth"] {
            assert_eq!(parse_number(name), None, "{name}");
        }
        assert!(is_number("adr-0001") && !is_number("0001"));
    }
}
