//! Which entries of the stack and which decisions belong to a piece of work.
//!
//! Only links that somebody wrote count. The documents of the features, the
//! IDs in the decisions and the evidence in the stack select the first
//! records. From there it goes once over the table of the stack and to the
//! successors, and not further, because a longer way would lead everywhere.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::adr::{ADR_DIR, Adr, Status};
use super::links::{self, covers};
use super::register::Register;
use super::stack::{Entry, STACK, Stack};
use crate::error::Result;
use crate::files;
use crate::project::Project;

/// The documents of a feature that can link to the records.
const DOCUMENTS: [&str; 3] = ["spec.md", "plan.md", "research.md"];

/// What the work is about.
#[derive(Debug, Clone, Default)]
pub struct Subject {
    /// Directories of features, from the root of the project.
    pub features: BTreeSet<String>,
    /// IDs of requirements and design items without a revision.
    pub keys: BTreeSet<String>,
    /// Code, tests and changed files, from the root of the project.
    pub files: BTreeSet<String>,
}

impl Subject {
    /// Add the feature that a document belongs to.
    pub fn add_feature_of(&mut self, document: &str) {
        let mut parts = document.split('/');
        if let (Some("specs"), Some(name), Some(_)) = (parts.next(), parts.next(), parts.next()) {
            self.features.insert(format!("specs/{name}"));
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Relevant {
    pub stack: Vec<StackEntry>,
    /// Those in force first.
    pub decisions: Vec<Decision>,
    pub memory: Overview,
}

/// What there is in total.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Overview {
    pub stack_entries: usize,
    pub decisions: usize,
    /// Records that have no link to the work.
    pub unrelated_stack_entries: usize,
    pub unrelated_decisions: usize,
    /// Why something could not be read.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StackEntry {
    #[serde(flatten)]
    pub entry: Entry,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    pub id: String,
    pub title: String,
    pub status: Option<Status>,
    pub file: String,
    pub reasons: Vec<String>,
    /// What replaced a superseded one in the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    /// Records that nobody has accepted yet and that would replace it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub proposals: Vec<String>,
    /// Of an accepted one, if it was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// The reasons for each selected index.
type Selected = BTreeMap<usize, Vec<String>>;

fn select(selected: &mut Selected, at: usize, reason: String) {
    let reasons = selected.entry(at).or_default();
    if !reasons.contains(&reason) {
        reasons.push(reason);
    }
}

// [impl:project-memory/fr-009#1]
pub fn relevant(project: &Project, subject: &Subject, with_text: bool) -> Result<Relevant> {
    let register = Register::load(project)?;
    let mut memory = Overview::default();
    let entries = match Stack::load(project)?.map(|stack| stack.entries) {
        Some(Ok(entries)) => entries,
        Some(Err(problem)) => {
            memory.problems.push(format!("{STACK}: {problem}"));
            Vec::new()
        }
        None => Vec::new(),
    };
    let records = &register.records;
    let unreadable = records.iter().filter(|record| record.status.is_none());
    memory
        .problems
        .extend(unreadable.map(|record| format!("{} has no known status", record.file)));

    let mut decisions = Selected::new();
    let mut stack = Selected::new();
    for feature in &subject.features {
        for name in DOCUMENTS {
            let file = format!("{feature}/{name}");
            let Some(bytes) = files::read_optional(&project.root().join(&file))? else {
                continue;
            };
            for link in links::links(&String::from_utf8_lossy(&bytes)) {
                let reason = || format!("linked in {file}:{}", link.line);
                let Some(target) = link.resolve(project, &file) else {
                    continue;
                };
                let path = project.relative(&target.path);
                if let Some(at) = register.with_file(&path) {
                    select(&mut decisions, at, reason());
                }
                if path == STACK {
                    for at in below(&entries, target.fragment.as_deref()) {
                        select(&mut stack, at, reason());
                    }
                }
            }
        }
    }
    for (at, record) in records.iter().enumerate() {
        for key in record
            .requirements
            .iter()
            .filter(|key| subject.keys.contains(*key))
        {
            select(&mut decisions, at, format!("names {key}"));
        }
    }
    for (at, entry) in entries.iter().enumerate() {
        for evidence in &entry.evidence {
            let mut files = subject.files.iter();
            if let Some(file) = files.find(|file| covers(&evidence.target, file)) {
                select(&mut stack, at, format!("its evidence has {file}"));
            }
        }
    }

    let deciding = |entry: &Entry| -> Vec<usize> {
        let files = entry.decisions.iter();
        files.filter_map(|file| register.with_file(file)).collect()
    };
    let related = |decisions: &Selected, stack: &mut Selected| {
        for (at, entry) in entries.iter().enumerate() {
            for decision in deciding(entry) {
                if decisions.contains_key(&decision) {
                    select(stack, at, format!("decided in {}", records[decision].id));
                }
            }
        }
    };
    related(&decisions, &mut stack);
    for &at in stack.keys() {
        for decision in deciding(&entries[at]) {
            let entry = &entries[at];
            let reason = format!("reason for {} in {STACK}:{}", entry.technology, entry.line);
            select(&mut decisions, decision, reason);
        }
    }
    let replaced = decisions.keys();
    let replaced = replaced.filter_map(|&at| Some((at, register.successor(at)?)));
    let replaced: Vec<_> = replaced.collect();
    for (at, successor) in replaced {
        let reason = format!("replaced {}", records[at].id);
        select(&mut decisions, successor, reason);
    }
    related(&decisions, &mut stack);
    // A decision names the parts of the stack that it rests on.
    let in_force = |at: &&usize| records[**at].status == Some(Status::Accepted);
    for &at in decisions.keys().filter(in_force) {
        let record: &Adr = &records[at];
        for link in &record.links {
            let target = link.resolve(project, &record.file);
            let target = target.filter(|target| project.relative(&target.path) == STACK);
            for entry in below(&entries, target.and_then(|t| t.fragment).as_deref()) {
                select(&mut stack, entry, format!("linked in {}", record.id));
            }
        }
    }

    memory.stack_entries = entries.len();
    memory.unrelated_stack_entries = entries.len() - stack.len();
    memory.decisions = records.len();
    memory.unrelated_decisions = records.len() - decisions.len();
    let mut decisions: Vec<Decision> = decisions
        .into_iter()
        .map(|(at, reasons)| Decision::new(&register, at, reasons, with_text))
        .collect();
    decisions.sort_by_key(|decision| decision.status != Some(Status::Accepted));
    let stack = stack.into_iter().map(|(at, reasons)| StackEntry {
        entry: entries[at].clone(),
        reasons,
    });
    Ok(Relevant {
        stack: stack.collect(),
        decisions,
        memory,
    })
}

/// The entries below the heading with this anchor. A link to the whole document
/// says nothing about which entries matter.
fn below(entries: &[Entry], anchor: Option<&str>) -> Vec<usize> {
    let anchor = anchor.map(str::to_lowercase);
    let matching = entries.iter().enumerate().filter(|(_, entry)| {
        let mut anchors = entry.anchors.iter();
        anchor
            .as_ref()
            .is_some_and(|anchor| anchors.any(|a| a == anchor))
    });
    matching.map(|(at, _)| at).collect()
}

impl Decision {
    pub fn new(register: &Register, at: usize, reasons: Vec<String>, with_text: bool) -> Self {
        let record = &register.records[at];
        let current = register.successor(at);
        let proposals = register.proposals(at).into_iter();
        let has_text = with_text && record.status == Some(Status::Accepted);
        Self {
            id: record.id.clone(),
            title: record.title.clone(),
            status: record.status,
            file: record.file.clone(),
            reasons,
            current: current.map(|at| register.records[at].id.clone()),
            proposals: proposals.map(|record| record.id.clone()).collect(),
            text: has_text.then(|| record.text.trim_end().to_string()),
        }
    }

    pub fn status_text(&self) -> &'static str {
        self.status.map_or("unknown status", Status::as_str)
    }

    /// What became of it, or may become of it.
    pub fn outlook(&self) -> String {
        let mut text = String::new();
        if let Some(current) = &self.current {
            text += &format!(", the current decision is {current}");
        }
        if !self.proposals.is_empty() {
            let proposals = self.proposals.join(", ");
            text += &format!(", {proposals} would replace it and is not accepted");
        }
        text
    }

    /// For the plain text of a command.
    pub fn text(&self) -> String {
        let reasons = self.reasons.join("; ");
        let reasons = if reasons.is_empty() {
            reasons
        } else {
            format!("  ({reasons})")
        };
        let (id, title, file) = (&self.id, &self.title, &self.file);
        let (status, outlook) = (self.status_text(), self.outlook());
        format!("{id} \"{title}\"  {status}{outlook}  {file}{reasons}")
    }
}

impl Overview {
    /// The records that are not shown, as a sentence.
    pub fn unrelated(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.unrelated_stack_entries > 0 {
            let (count, total) = (self.unrelated_stack_entries, self.stack_entries);
            parts.push(format!("{count} of {total} entries of the stack"));
        }
        if self.unrelated_decisions > 0 {
            let (count, total) = (self.unrelated_decisions, self.decisions);
            parts.push(format!("{count} of {total} decisions in {ADR_DIR}"));
        }
        (!parts.is_empty()).then(|| format!("{} have no link to this", parts.join(" and ")))
    }
}
