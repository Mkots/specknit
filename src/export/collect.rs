//! Which files of the analysis workspace can be handed over.

use std::path::{Path, PathBuf};

use super::{Document, Finding, LeftOut};
use crate::error::{Error, Result};
use crate::ident;
use crate::memory::adr::ADR_DIR;
use crate::memory::stack::STACK;
use crate::memory::{Register, Status};
use crate::project::Project;
use crate::scaffold::templates;

pub const CONSTITUTION: &str = ".specify/memory/constitution.md";

/// Files and directories of a feature that belong to the work on it.
const INTERNAL: [&str; 10] = [
    "plan.md",
    "tasks.md",
    "research.md",
    "data-model.md",
    "quickstart.md",
    "reviews.json",
    "changes.toml",
    "checklists",
    "auto",
    ".DS_Store",
];

/// The documents as they are, with their future paths.
#[derive(Debug, Default)]
pub struct Collected {
    pub documents: Vec<Document>,
    pub left_out: Vec<LeftOut>,
    pub findings: Vec<Finding>,
}

impl Collected {
    fn leave_out(&mut self, path: &str, reason: &str) {
        self.left_out.push(LeftOut {
            path: path.to_string(),
            reason: reason.to_string(),
        });
    }

    fn refuse(&mut self, path: &str, message: impl Into<String>) {
        self.findings.push(Finding::file(path, message));
    }

    fn take(&mut self, project: &Project, source: &str, path: String) -> Result<()> {
        let file = project.root().join(source);
        let bytes = std::fs::read(&file).map_err(Error::io("read", &file))?;
        match String::from_utf8(bytes) {
            Ok(text) => self.documents.push(Document {
                path,
                source: source.to_string(),
                text: text.replace("\r\n", "\n"),
            }),
            Err(_) => self.refuse(source, "it is not UTF-8"),
        }
        Ok(())
    }
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(dir) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::io("read", dir))?,
    };
    let paths = entries.map(|entry| Ok(entry.map_err(Error::io("read", dir))?.path()));
    let mut paths = paths.collect::<Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}

fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|found| found.is_symlink())
}

const LINK: &str = "it is a symbolic link";

// [impl:export/fr-001#1]
pub fn collect(project: &Project) -> Result<Collected> {
    let mut found = Collected::default();
    let memory = project.specify_dir().join("memory");
    let dirs = [project.specs_dir(), project.specify_dir(), memory.clone()];
    for dir in dirs.iter().filter(|dir| is_link(dir)) {
        found.refuse(&project.relative(dir), LINK);
    }
    let mut number = 0;
    for path in entries(&project.specs_dir())? {
        let source = project.relative(&path);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if is_link(&path) {
            found.refuse(&source, LINK);
        } else if name == ".DS_Store" {
            found.leave_out(&source, "it belongs to the system");
        } else if !path.is_dir() || name.starts_with('.') {
            found.refuse(&source, "only directories of features belong here");
        } else if ident::group_for_dir(&name).is_err() {
            found.refuse(&source, "no ID group can be derived from the name");
        } else {
            number += 1;
            let target = format!("specs/{number:03}-{}", ident::strip_number(&name));
            feature(project, &path, &target, &mut found)?;
        }
    }
    constraints(project, &memory, &mut found)?;
    Ok(found)
}

fn feature(project: &Project, dir: &Path, target: &str, found: &mut Collected) -> Result<()> {
    if !dir.join("spec.md").is_file() {
        found.refuse(&project.relative(dir), "it has no spec.md");
    }
    let mut open = vec![dir.to_path_buf()];
    while let Some(current) = open.pop() {
        for path in entries(&current)? {
            let source = project.relative(&path);
            let inside = path.strip_prefix(dir).unwrap_or(&path);
            let inside = inside.to_string_lossy().replace('\\', "/");
            let is_contract = inside.starts_with("contracts/");
            if is_link(&path) {
                found.refuse(&source, LINK);
            } else if INTERNAL.contains(&inside.as_str()) || inside.ends_with(".minisig") {
                found.leave_out(&source, "it belongs to the work on the specification");
            } else if path.is_dir() && (is_contract || inside == "contracts") {
                open.push(path);
            } else if ["spec.md", "scenarios.md", "edges.md"].contains(&inside.as_str())
                || (is_contract && inside.ends_with(".md") && path.is_file())
            {
                found.take(project, &source, format!("{target}/{inside}"))?;
            } else {
                found.refuse(
                    &source,
                    "it is no document that can be handed over; move it out of specs/",
                );
            }
        }
    }
    Ok(())
}

/// The constitution and the decisions that are in force.
fn constraints(project: &Project, memory: &Path, found: &mut Collected) -> Result<()> {
    let register = Register::load(project)?;
    let accepted = register.records.iter();
    let accepted = accepted.filter(|record| record.status == Some(Status::Accepted));
    for (index, record) in accepted.enumerate() {
        if is_link(&project.root().join(&record.file)) {
            found.refuse(&record.file, LINK);
            continue;
        }
        let name = record.file.rsplit('/').next().unwrap_or_default();
        let title = name.trim_start_matches(|c: char| c.is_ascii_digit());
        let target = format!("{ADR_DIR}/{:04}{title}", index + 1);
        found.take(project, &record.file, target)?;
    }
    for record in &register.records {
        if record.status != Some(Status::Accepted) {
            let reason = format!("this decision is not accepted ({})", record.status_text());
            found.leave_out(&record.file, &reason);
        }
    }
    let adr = project.root().join(ADR_DIR);
    if is_link(&adr) {
        found.refuse(ADR_DIR, LINK);
    }
    for path in entries(memory)?.into_iter().chain(entries(&adr)?) {
        let source = project.relative(&path);
        if source == ADR_DIR || register.with_file(&source).is_some() {
            continue;
        }
        if source != CONSTITUTION {
            let reason = match source == STACK {
                true => "it says what the project uses today, and not what the target needs",
                false => "it is neither the constitution nor a decision",
            };
            found.leave_out(&source, reason);
        } else if is_link(&path) {
            found.refuse(&source, LINK);
        } else {
            found.take(project, &source, source.clone())?;
            let template = templates::CONSTITUTION.content;
            let text = found
                .documents
                .last()
                .map(|document| document.text.as_str());
            if text.is_some_and(|text| templates::has_placeholders(template, text)) {
                found.refuse(
                    &source,
                    "it is not filled in; write down the constraints of the target, or delete it",
                );
            }
        }
    }
    Ok(())
}
