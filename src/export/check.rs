//! Whether documents are ready to be handed over, judged by themselves.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::{Document, Finding, form};
use crate::baseline::snapshot::{Restored, restore};
use crate::documents::scenarios;
use crate::edges::{fingerprint, table as edges};
use crate::error::{Error, Result};
use crate::extract::of_features;
use crate::lint::{Severity, lint};
use crate::memory::links::links;
use crate::memory::{Adr, Status, adr};
use crate::project::Project;
use crate::scenarios::requirement;
use crate::snapshot::Snapshot;
use crate::trace::{Requirements, Resolution};

use super::clean::CHECKED;
use super::rewrite::feature_dir;

/// What the check found out.
#[derive(Debug, Default)]
pub struct Checked {
    pub findings: Vec<Finding>,
    pub hints: Vec<Finding>,
    /// By feature, in the order of the numbers.
    pub requirements: BTreeMap<String, usize>,
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

/// Whether a handoff can have a file with this path.
fn is_known(path: &str) -> bool {
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?x)^(?: specs/\d{3,}-[^/]+/(?:(?:spec|scenarios|edges)\.md|contracts/.+\.md)
              | \.specify/memory/(?:constitution\.md|adr/\d{4,}[^/]*\.md))$",
        )
    });
    KNOWN.is_match(path)
}

/// The documents in a directory, and findings about everything else in it.
pub fn read(dir: &Path) -> Result<(Vec<Document>, Vec<Finding>)> {
    if !dir.is_dir() {
        let dir = dir.display();
        return Err(Error::usage(format!("{dir} is not a directory")));
    }
    let project = Project::at(dir);
    let (mut documents, mut findings) = (Vec::new(), Vec::new());
    let mut open = vec![dir.to_path_buf()];
    while let Some(current) = open.pop() {
        for entry in std::fs::read_dir(&current).map_err(Error::io("read", &current))? {
            let entry = entry.map_err(Error::io("read", &current))?;
            let (file, kind) = (entry.path(), entry.file_type());
            let kind = kind.map_err(Error::io("read", &file))?;
            let path = project.relative(&file);
            if kind.is_symlink() {
                findings.push(Finding::file(&path, "it is a symbolic link"));
            } else if kind.is_dir() && path != ".git" {
                open.push(file);
            } else if !is_known(&path) {
                findings.push(Finding::file(&path, "it is no document of a handoff"));
            } else {
                let bytes = std::fs::read(&file).map_err(Error::io("read", &file))?;
                match String::from_utf8(bytes) {
                    Ok(text) => documents.push(Document {
                        source: path.clone(),
                        path,
                        text,
                    }),
                    Err(_) => findings.push(Finding::file(&path, "it is not UTF-8")),
                }
            }
        }
    }
    documents.sort_by(|a, b| a.path.cmp(&b.path));
    findings.sort_by(|a, b| a.file.cmp(&b.file));
    Ok((documents, findings))
}

fn restored(documents: &[Document]) -> Result<Restored> {
    let documents = documents.iter();
    restore(
        &documents
            .map(|d| (d.path.clone(), d.text.clone()))
            .collect(),
    )
}

/// Write the fingerprints of the finished requirements into the edge cases,
/// so that they are up to date for the receiver.
pub fn fill_in(documents: &mut [Document]) -> Result<()> {
    if !documents
        .iter()
        .any(|document| document.text.contains(CHECKED))
    {
        return Ok(());
    }
    let restored = restored(documents)?;
    let snapshot = Snapshot::of(&restored.project);
    let requirements = snapshot.requirements()?;
    for document in documents
        .iter_mut()
        .filter(|d| d.path.ends_with("/edges.md"))
    {
        let Some(group) = group(&document.path) else {
            continue;
        };
        // a broken table or a missing requirement is a finding of the check
        let entries = edges::parse(&document.text).unwrap_or_default();
        let lines = document.text.lines().enumerate().map(|(index, line)| {
            let entry = entries.iter().find(|entry| entry.line == index + 1);
            let item = entry.and_then(|e| requirement(requirements, &group, &e.requirement));
            line.replace(CHECKED, &item.map(fingerprint).unwrap_or_default())
        });
        document.text = lines.collect::<Vec<_>>().join("\n") + "\n";
    }
    Ok(())
}

fn group(path: &str) -> Option<String> {
    crate::ident::group_for_dir(feature_dir(path)?).ok()
}

// [impl:export/fr-010#1]
/// Look at the documents and at nothing else.
pub fn check(documents: &[Document]) -> Result<Checked> {
    let mut checked = Checked::default();
    let restored = restored(documents)?;
    let project = &restored.project;
    for document in documents {
        let mut looked = form::look(document);
        checked.findings.append(&mut looked.findings);
        checked.hints.append(&mut looked.hints);
        checked.findings.extend(broken_links(project, document));
        checked.findings.extend(undecided(document));
    }
    let report = lint(project, Severity::Warning)?;
    checked
        .findings
        .extend(report.findings.iter().map(|found| Finding {
            file: found.file.clone(),
            line: found.line,
            message: found.message.clone(),
        }));
    let snapshot = Snapshot::of(project);
    let requirements = snapshot.requirements()?;
    checked.findings.extend(unresolved(documents, requirements));
    for document in documents {
        let Some(group) = group(&document.path) else {
            continue;
        };
        let find = |name: &str| requirement(requirements, &group, name).is_some();
        let findings = match document.path.rsplit('/').next() {
            Some("scenarios.md") => of_scenarios(project, document, &find),
            Some("edges.md") => of_edges(document, &find),
            _ => continue,
        };
        checked.findings.extend(findings);
    }
    let dirs: BTreeSet<&str> = documents
        .iter()
        .filter_map(|d| feature_dir(&d.path))
        .collect();
    if dirs.is_empty() {
        checked
            .findings
            .push(Finding::file("specs", "there is no feature"));
    }
    for dir in dirs {
        let path = format!("specs/{dir}/spec.md");
        let count = of_features(requirements)
            .filter(|item| item.file == path)
            .count();
        if count == 0 {
            checked
                .findings
                .push(Finding::file(&path, "the feature has no requirement"));
        }
        checked.requirements.insert(dir.to_string(), count);
    }
    Ok(checked)
}

fn broken_links(project: &Project, document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    for link in links(&document.text) {
        let Some(target) = link.resolve(project, &document.path) else {
            continue;
        };
        let problem = match target.path.starts_with(project.root()) {
            false => Some("it leaves the documents".to_string()),
            true if target.path.is_dir() => Some("it leads to a directory".to_string()),
            true => target.problem(project),
        };
        if let Some(problem) = problem {
            findings.push(Finding {
                file: document.path.clone(),
                line: Some(link.line),
                message: format!("the link to {} is broken: {problem}", link.target),
            });
        }
    }
    findings
}

// [impl:export/fr-007#1]
/// Open questions, placeholders and decisions that nobody has made.
fn undecided(document: &Document) -> Vec<Finding> {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"\[(?:NEEDS CLARIFICATION|TODO|TBD|FIXME)[^\]]*\]?|\b(?:TODO|TBD|FIXME)\b|\[[A-Z][A-Z0-9_ ,'-]{4,}\]|<group>",
        )
    });
    let mut findings = Vec::new();
    for (index, line) in document.text.lines().enumerate() {
        for found in OPEN.find_iter(line) {
            // the label of a link is no placeholder
            if line[found.end()..].starts_with(['(', '[']) {
                continue;
            }
            findings.push(Finding {
                file: document.path.clone(),
                line: Some(index + 1),
                message: format!("{} is not decided", found.as_str()),
            });
        }
    }
    if document.path.starts_with(adr::ADR_DIR) {
        let number = document.path.rsplit('/').next().and_then(adr::number_of);
        let (path, text) = (document.path.clone(), document.text.clone());
        let record = Adr::parse(&Project::at("/"), number.unwrap_or_default(), path, text);
        if record.status != Some(Status::Accepted) {
            findings.push(Finding::file(
                &document.path,
                "the decision is not accepted",
            ));
        }
    }
    findings
}

/// References to requirements that the documents do not have.
fn unresolved(documents: &[Document], requirements: &Requirements) -> Vec<Finding> {
    static MENTION: LazyLock<Regex> =
        LazyLock::new(|| regex(r"\b(?:req|dsn):[A-Za-z][\w.-]*(?:/[A-Za-z][\w.-]*)+"));
    let mut findings = Vec::new();
    for item in &requirements.items {
        let edges = item.dependencies.iter().chain(&item.design);
        for edge in edges.filter(|edge| edge.resolution != Resolution::Matched) {
            findings.push(Finding {
                file: edge.file.clone(),
                line: Some(edge.line),
                message: format!("{} needs {}, which does not exist", item.id, edge.reference),
            });
        }
    }
    for document in documents {
        for (index, line) in document.text.lines().enumerate() {
            for mention in MENTION.find_iter(line) {
                let id = mention.as_str().trim_end_matches(['.', '-', '_']);
                let place = (document.path.as_str(), Some(index + 1));
                let is_known = |found: &Finding| (found.file.as_str(), found.line) == place;
                if requirements.find(id).is_none() && !findings.iter().any(is_known) {
                    findings.push(Finding {
                        file: document.path.clone(),
                        line: Some(index + 1),
                        message: format!("{id} does not exist"),
                    });
                }
            }
        }
    }
    findings
}

fn of_scenarios(
    project: &Project,
    document: &Document,
    find: &impl Fn(&str) -> bool,
) -> Vec<Finding> {
    let rows = match scenarios(&document.text) {
        Ok(rows) => rows,
        Err(reason) => return vec![Finding::file(&document.path, reason)],
    };
    let mut findings = Vec::new();
    for row in rows {
        let name = &row.name;
        let mut refuse = |message: String| {
            findings.push(Finding {
                file: document.path.clone(),
                line: Some(row.line),
                message: format!("the scenario \"{name}\" {message}"),
            });
        };
        match row.applies.to_ascii_lowercase().as_str() {
            "no" => continue,
            "yes" => {}
            _ => refuse("is undecided".to_string()),
        }
        if !find(&row.requirement) {
            refuse(match row.requirement.as_str() {
                "" => "names no requirement".to_string(),
                id => format!("names {id}, which does not exist"),
            });
        }
        let contract = row.contract.split('#').next().unwrap_or_default();
        let dir = document.path.rsplit_once('/').map_or("", |(dir, _)| dir);
        if !contract.is_empty() && !project.root().join(dir).join(contract).is_file() {
            refuse(format!(
                "names the contract {contract}, which does not exist"
            ));
        }
    }
    findings
}

fn of_edges(document: &Document, find: &impl Fn(&str) -> bool) -> Vec<Finding> {
    let entries = match edges::parse(&document.text) {
        Ok(entries) => entries,
        Err(reason) => return vec![Finding::file(&document.path, reason)],
    };
    let mut findings = Vec::new();
    for entry in entries {
        let message = match entry.decision.as_str() {
            "dismissed" | "not applicable" => continue,
            "accepted" if entry.expected.is_empty() => "has no expected result".to_string(),
            "accepted" if !find(&entry.requirement) => {
                format!("names {}, which does not exist", entry.requirement)
            }
            "accepted" => continue,
            _ => "is undecided".to_string(),
        };
        findings.push(Finding {
            file: document.path.clone(),
            line: Some(entry.line),
            message: format!("the edge case \"{}\" {message}", entry.name),
        });
    }
    findings
}
