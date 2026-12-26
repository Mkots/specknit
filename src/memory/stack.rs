//! `specknit stack`: the technologies in `stack.md`, with the current state of
//! their evidence.

use serde::Serialize;

use super::links::{self, Heading, Link};
use crate::documents::records;
use crate::error::{Error, Result};
use crate::files;
use crate::output::Report;
use crate::project::Project;
use crate::scaffold::templates;

pub const STACK: &str = ".specify/memory/stack.md";

const REQUIRED: [&str; 4] = ["area", "technology", "evidence", "decision"];

/// One line of a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// The heading above the table.
    pub section: Option<String>,
    pub area: String,
    pub technology: String,
    pub file: &'static str,
    pub line: usize,
    pub evidence: Vec<Evidence>,
    /// Files of the decisions, from the root of the project.
    pub decisions: Vec<String>,
    /// The anchors of all headings that the entry is below.
    #[serde(skip)]
    pub anchors: Vec<String>,
}

/// A link that shows that the technology is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Evidence {
    /// From the root of the project, or a web address.
    pub target: String,
    /// The word to look for, if the link has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
    /// The line that has the word now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Set if it leads to nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// The document. It exists, but its table may be broken.
#[derive(Debug)]
pub struct Stack {
    pub text: String,
    pub entries: std::result::Result<Vec<Entry>, String>,
}

impl Stack {
    pub fn load(project: &Project) -> Result<Option<Self>> {
        let Some(bytes) = files::read_optional(&project.root().join(STACK))? else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let entries = parse(project, &text);
        Ok(Some(Self { text, entries }))
    }
}

/// A cell without the marks of a link or of code.
fn shown(cell: &str) -> String {
    let mut text = cell.to_string();
    for link in links::in_line(cell, 0) {
        // the first closing bracket after the target ends the link
        let start = text.find(&format!("[{}](", link.label));
        let end = start.and_then(|start| Some(start + text[start..].find(')')? + 1));
        if let (Some(start), Some(end)) = (start, end) {
            text.replace_range(start..end, &link.label);
        }
    }
    text.replace(['`', '*'], "").trim().to_string()
}

fn parse(project: &Project, text: &str) -> std::result::Result<Vec<Entry>, String> {
    let headings = links::headings(text);
    let entries = records(text, &REQUIRED)?.into_iter().map(|record| {
        let above = above(&headings, record.line);
        let mut entry = Entry {
            section: above.last().map(|heading| heading.title.clone()),
            area: String::new(),
            technology: String::new(),
            file: STACK,
            line: record.line,
            evidence: Vec::new(),
            decisions: Vec::new(),
            anchors: above.iter().map(|h| h.anchor.clone()).collect(),
        };
        for (name, cell) in &record.cells {
            let links = links::in_line(cell, record.line);
            match name.as_str() {
                "area" => entry.area = shown(cell),
                "technology" => entry.technology = shown(cell),
                "evidence" => {
                    entry.evidence = links.iter().map(|link| evidence(project, link)).collect();
                }
                "decision" => {
                    let targets = links.iter().filter_map(|link| link.resolve(project, STACK));
                    let files = targets.map(|target| project.relative(&target.path));
                    entry.decisions = files.collect();
                }
                _ => {}
            }
        }
        entry
    });
    Ok(entries.collect())
}

/// The headings that a line is below, the innermost last.
fn above(headings: &[Heading], line: usize) -> Vec<&Heading> {
    let mut open: Vec<&Heading> = Vec::new();
    for heading in headings.iter().take_while(|heading| heading.line < line) {
        open.retain(|outer| outer.level < heading.level);
        open.push(heading);
    }
    open
}

/// What a link in the document leads to now.
fn evidence(project: &Project, link: &Link) -> Evidence {
    let mut evidence = Evidence {
        target: link.target.clone(),
        word: None,
        line: None,
        text: None,
        problem: None,
    };
    let Some(target) = link.resolve(project, STACK) else {
        return evidence;
    };
    evidence.target = project.relative(&target.path);
    evidence.problem = target.problem(project);
    if let Some(word) = target.word(link) {
        evidence.word = Some(word.to_string());
        match target.line_with(project, word) {
            Some((line, text)) => {
                evidence.line = Some(line);
                evidence.text = Some(text);
            }
            None => evidence.problem = Some(format!("{} has no `{word}`", evidence.target)),
        }
    }
    evidence
}

impl Evidence {
    pub fn text(&self) -> String {
        let line = self.line.map_or(String::new(), |line| format!(":{line}"));
        let mut text = format!("{}{line}", self.target);
        if let Some(current) = &self.text {
            text += &format!("  {current}");
        }
        if let Some(problem) = &self.problem {
            text += &format!("  ⚠ {problem}");
        }
        text
    }
}

#[derive(Debug, Serialize)]
pub struct StackReport {
    pub file: &'static str,
    /// For `setup` only: false if the file was there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<bool>,
    /// It still has placeholders of the template.
    pub unfinished: bool,
    pub entries: Vec<Entry>,
}

// [impl:project-memory/fr-002#1]
/// Create the document from its template, unless it exists.
pub fn setup(project: &Project) -> Result<StackReport> {
    let template = templates::resolve(project, templates::STACK)?;
    let path = project.root().join(STACK);
    let created = files::create(project.root(), &path, &template)?;
    let stack = Stack::load(project)?;
    let unfinished = stack.is_some_and(|stack| templates::has_placeholders(&template, &stack.text));
    Ok(StackReport {
        file: STACK,
        created: Some(created),
        unfinished,
        entries: Vec::new(),
    })
}

/// Read the document.
pub fn show(project: &Project) -> Result<StackReport> {
    let stack = Stack::load(project)?.ok_or_else(|| {
        Error::usage(format!(
            "{STACK} does not exist; `specknit stack setup` creates it"
        ))
    })?;
    let template = templates::resolve(project, templates::STACK)?;
    let unfinished = templates::has_placeholders(&template, &stack.text);
    let entries = stack
        .entries
        .map_err(|problem| Error::usage(format!("{STACK}: {problem}")))?;
    Ok(StackReport {
        file: STACK,
        created: None,
        unfinished,
        entries,
    })
}

impl Report for StackReport {
    fn text(&self) -> String {
        match self.created {
            Some(true) => {
                return format!("{STACK} was created. Next: run /specknit-stack, or fill it in");
            }
            Some(false) => return format!("{STACK} already exists and was left alone"),
            None => {}
        }
        let mut lines = vec![self.file.to_string()];
        if self.unfinished {
            lines.push("It still has placeholders; run /specknit-stack, or fill it in".to_string());
        }
        let mut section = None;
        for entry in &self.entries {
            if section != Some(&entry.section) {
                section = Some(&entry.section);
                lines.push(String::new());
                lines.extend(entry.section.clone());
            }
            lines.push(format!(
                "  {}: {}  {}:{}",
                entry.area, entry.technology, entry.file, entry.line
            ));
            let evidence = entry.evidence.iter();
            lines.extend(evidence.map(|evidence| format!("      {}", evidence.text())));
            if entry.evidence.is_empty() {
                lines.push("      no evidence".to_string());
            }
            let decisions = entry.decisions.iter();
            lines.extend(decisions.map(|file| format!("      decided in {file}")));
        }
        if self.entries.is_empty() {
            lines.extend([String::new(), "  no entries".to_string()]);
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_shown_without_marks() {
        assert_eq!(shown("**[React](https://react.dev)** 19"), "React 19");
        assert_eq!(shown("`tree-sitter`"), "tree-sitter");
    }
}
