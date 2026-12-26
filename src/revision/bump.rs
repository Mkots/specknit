//! `specknit revision bump`: a new revision in the document, and what still has
//! the old one.

use std::path::Path;

use serde::Serialize;

use crate::error::{Error, Result};
use crate::files;
use crate::output::Report;
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::trace::{Edge, Link, Requirement, Requirements, Resolution};

#[derive(Debug, Serialize)]
pub struct Bumped {
    pub before: String,
    pub after: String,
    pub file: String,
    pub line: usize,
    /// Tags for another revision. They follow when somebody looked at the code.
    pub outdated: Vec<Link>,
    /// References that do not accept the new revision.
    pub references: Vec<Edge>,
    /// Lines of documents with the old ID.
    pub mentions: Vec<Mention>,
}

#[derive(Debug, Serialize)]
pub struct Mention {
    pub file: String,
    pub line: usize,
}

/// An ID may be given without its kind, as in `auth/fr-001`.
pub fn full_id(id: &str) -> String {
    match id.contains(':') {
        true => id.to_string(),
        false => format!("req:{id}"),
    }
}

// [impl:revision/fr-004#1]
/// Raise the revision of the requirement with this ID. Changes nothing but the
/// line that defines it.
pub fn bump(project: &Project, id: &str) -> Result<Bumped> {
    let id = full_id(id);
    let snapshot = Snapshot::of(project);
    let requirements = snapshot.requirements()?;
    let key = id.split_once('#').map_or(id.as_str(), |(key, _)| key);
    let found: Vec<&Requirement> = requirements
        .items
        .iter()
        .filter(|item| item.key == key)
        .collect();
    let item = match found[..] {
        [item] if id == key || item.id == id => item,
        [item] => {
            let now = &item.id;
            return Err(Error::usage(format!("{id} does not exist, it is {now}")));
        }
        [] => return Err(Error::usage(format!("{id} does not exist"))),
        [first, second, ..] => {
            return Err(Error::usage(format!(
                "{id} is defined twice, at {}:{} and {}:{}",
                first.file, first.line, second.file, second.line
            )));
        }
    };
    let after = raised(&item.id)?;
    let path = project.root().join(&item.file);
    let text = files::read_text_optional(&path)?.unwrap_or_default();
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    let line = lines.get_mut(item.line - 1);
    let Some(line) = line.filter(|line| line.contains(&item.id)) else {
        return Err(Error::usage(format!(
            "{}:{} does not have {} as it is written",
            item.file, item.line, item.id
        )));
    };
    let changed = line.replacen(&item.id, &after, 1);
    *line = &changed;
    files::replace(project.root(), &path, lines.concat())?;

    let now = Snapshot::of(project);
    let now = now.requirements()?;
    let raised = now.items.iter().find(|item| item.id == after);
    let links = raised.map_or(&[][..], |item| &item.links);
    let dependents = now.items.iter().flat_map(|item| {
        let own = item.dependencies.iter().chain(&item.design);
        own.filter(|edge| edge.resolution == Resolution::RevisionMismatch)
            .filter(|edge| edge.reference.split('#').next() == Some(key))
    });
    let mut references: Vec<Edge> = Vec::new();
    for edge in dependents {
        if !references.contains(edge) {
            references.push(edge.clone());
        }
    }
    Ok(Bumped {
        outdated: links.iter().filter(|link| link.outdated).cloned().collect(),
        references,
        mentions: mentions(project, now, &item.id),
        file: item.file.clone(),
        line: item.line,
        before: item.id.clone(),
        after,
    })
}

/// The ID with the last number of its revision raised.
fn raised(id: &str) -> Result<String> {
    let refused = || Error::usage(format!("{id} has no revision that can be raised"));
    let digits = id.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (start, number) = id.split_at(id.len() - digits);
    let number: u64 = number.parse().map_err(|_| refused())?;
    let number = number.checked_add(1).ok_or_else(refused)?;
    Ok(format!("{start}{number}"))
}

fn mentions(project: &Project, requirements: &Requirements, id: &str) -> Vec<Mention> {
    let is_document = |file: &&String| {
        let extension = Path::new(file).extension().and_then(|e| e.to_str());
        extension.is_some_and(|e| ["md", "markdown"].iter().any(|d| e.eq_ignore_ascii_case(d)))
    };
    let mut found = Vec::new();
    for file in requirements.files.iter().filter(is_document) {
        let text = std::fs::read(project.root().join(file)).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let has_id = |line: &str| {
            // no part of a longer revision
            let mut places = line.match_indices(id);
            places.any(|(at, _)| {
                let mut rest = line[at + id.len()..].chars();
                match (rest.next(), rest.next()) {
                    (Some('.'), Some(next)) => !next.is_ascii_digit(),
                    (Some(next), _) => !next.is_ascii_digit(),
                    (None, _) => true,
                }
            })
        };
        let lines = text.lines().enumerate().filter(|(_, line)| has_id(line));
        found.extend(lines.map(|(at, _)| Mention {
            file: file.clone(),
            line: at + 1,
        }));
    }
    found
}

impl Report for Bumped {
    fn text(&self) -> String {
        let mut lines = vec![format!(
            "{} -> {}  {}:{}",
            self.before, self.after, self.file, self.line
        )];
        let mut list = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.extend([String::new(), title.to_string()]);
                lines.extend(entries.into_iter().map(|entry| format!("  {entry}")));
            }
        };
        let links = self.outdated.iter();
        let links = links.map(|link| format!("{}  {}:{}", link.id, link.file, link.line));
        list(
            "Revisit this code and these tests, and then raise the revision in their tags",
            links.collect(),
        );
        let references = self.references.iter();
        let references = references.map(|e| format!("{}  {}:{}", e.from, e.file, e.line));
        list(
            "These rely on the old revision. Check whether they still hold",
            references.collect(),
        );
        let mentions = self.mentions.iter();
        let mentions = mentions.map(|mention| format!("{}:{}", mention.file, mention.line));
        list("Lines with the old ID", mentions.collect());
        lines.join("\n")
    }
}
