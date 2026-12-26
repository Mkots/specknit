//! From the IDs and paths of the analysis to those of the handoff.
//!
//! Gaps in the numbers and raised revisions would tell what was removed or
//! changed, so everything is numbered anew. A reference that leads out of the
//! handoff is found here, because afterwards its number can belong to another
//! requirement.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{Document, Finding};
use crate::documents::hidden_lines;
use crate::ident;
use crate::memory::adr;
use crate::memory::links::{Link, decoded};
use crate::project::Project;
use crate::trace::Requirements;

/// The number of a requirement: its group, `fr` or `sc`, and the digits.
type Number = (String, String, u32);

pub struct Names<'a> {
    project: &'a Project,
    /// Future paths by present ones.
    files: BTreeMap<String, String>,
    /// Directories of features, present and future.
    dirs: BTreeMap<String, String>,
    groups: BTreeSet<String>,
    numbers: HashMap<Number, u32>,
    defined: BTreeSet<String>,
    decisions: HashMap<u32, u32>,
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

static NUMBERED: LazyLock<Regex> = LazyLock::new(|| regex(r"^(?i)(fr|sc)-(\d+)(-.*)?$"));
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?x)
        \]\(\s*<?(?P<link>[^\s<>()]+)
        | ^\ {0,3}\[[^\]^][^\]]*\]:\s*<?(?P<definition>[^\s<>]+)
        | \b(?P<kind>req|dsn|impl|test):(?P<path>[A-Za-z][\w.-]*(?:/[A-Za-z][\w.-]*)+)(?P<revision>\#[0-9.x*]+)?
        | \b(?P<label>FR|SC)-(?P<digits>\d+)\b
        | \bADR-(?P<decision>\d+)\b
        | \bspecs/(?P<dir>[A-Za-z0-9][\w.-]*)",
    )
});

/// The group and the number behind a name such as `fr-003-declined`.
fn numbered(group: &str, name: &str) -> Option<(Number, String)> {
    let m = NUMBERED.captures(name)?;
    let rest = m.get(3).map_or("", |rest| rest.as_str());
    let number = (group.to_string(), m[1].to_lowercase(), m[2].parse().ok()?);
    Some((number, rest.to_string()))
}

impl<'a> Names<'a> {
    // [impl:export/fr-002#1]
    pub fn new(project: &'a Project, documents: &[Document], requirements: &Requirements) -> Self {
        let mut names = Self {
            project,
            files: BTreeMap::new(),
            dirs: BTreeMap::new(),
            groups: BTreeSet::new(),
            numbers: HashMap::new(),
            defined: BTreeSet::new(),
            decisions: HashMap::new(),
        };
        for document in documents {
            let (source, path) = (&document.source, &document.path);
            names.files.insert(source.clone(), path.clone());
            if let (Some(old), Some(new)) = (feature_dir(source), feature_dir(path)) {
                names.dirs.insert(old.to_string(), new.to_string());
                names.groups.extend(ident::group_for_dir(old));
            } else if let (Some(old), Some(new)) = (decision(source), decision(path)) {
                names.decisions.insert(old, new);
            }
        }
        let mut last: HashMap<(String, String), u32> = HashMap::new();
        for item in &requirements.items {
            if !names.files.contains_key(&item.file) {
                continue;
            }
            names.defined.insert(item.key.clone());
            let path = item
                .key
                .strip_prefix("req:")
                .and_then(|path| path.rsplit_once('/'));
            let Some((number, _)) = path.and_then(|(group, name)| numbered(group, name)) else {
                continue;
            };
            let count = last
                .entry((number.0.clone(), number.1.clone()))
                .or_default();
            names.numbers.entry(number).or_insert_with(|| {
                *count += 1;
                *count
            });
        }
        names
    }

    /// The text of a document with the new names. `line` is that of the first
    /// line, for messages.
    pub fn rewrite(&self, document: &Document, findings: &mut Vec<Finding>) -> String {
        let lines: Vec<String> = document.text.lines().map(str::to_string).collect();
        let hidden = hidden_lines(&lines);
        let mut text = String::new();
        for (index, line) in lines.iter().enumerate() {
            let mut problems = Vec::new();
            text.push_str(&self.line(line, hidden[index], document, &mut problems));
            text.push('\n');
            let findings_here = problems.into_iter().map(|message| Finding {
                file: document.source.clone(),
                line: Some(index + 1),
                message,
            });
            findings.extend(findings_here);
        }
        text
    }

    /// One line, or the cell of a table.
    pub fn line(
        &self,
        line: &str,
        is_hidden: bool,
        document: &Document,
        problems: &mut Vec<String>,
    ) -> String {
        let group = feature_dir(&document.source).and_then(|dir| ident::group_for_dir(dir).ok());
        let replaced = REFERENCE.replace_all(line, |m: &Captures| {
            let whole = &m[0];
            let start = m.get(0).map_or(0, |all| all.start());
            let in_code = !line[..start].matches('`').count().is_multiple_of(2);
            if let Some(link) = m.name("link").or(m.name("definition")) {
                if is_hidden || in_code {
                    return whole.to_string();
                }
                let target = self.link(link.as_str(), document, problems);
                return whole.replacen(link.as_str(), &target, 1);
            }
            if let Some(path) = m.name("path") {
                let revision = m.name("revision").map(|revision| revision.as_str());
                return self.id(&m["kind"], path.as_str(), revision, problems);
            }
            if let Some(digits) = m.name("digits") {
                let label = &m["label"];
                return self.label(group.as_deref(), label, digits.as_str(), problems);
            }
            if let Some(number) = m.name("decision") {
                let new = number.as_str().parse().ok();
                let new = new.and_then(|number| self.decisions.get(&number));
                return new.map(|new| adr::id(*new)).unwrap_or_else(|| {
                    problems.push(format!("{whole} is not part of the export"));
                    whole.to_string()
                });
            }
            let dir = &m["dir"];
            match self.dirs.get(dir) {
                Some(new) => format!("specs/{new}"),
                None => {
                    problems.push(format!("{whole} is not part of the export"));
                    whole.to_string()
                }
            }
        });
        replaced.into_owned()
    }

    fn id(
        &self,
        kind: &str,
        path: &str,
        revision: Option<&str>,
        problems: &mut Vec<String>,
    ) -> String {
        // Without a revision, the end of the sentence can follow.
        let id = match revision {
            Some(_) => path,
            None => path.trim_end_matches(['.', '-', '_']),
        };
        let rest = &path[id.len()..];
        let (group, name) = id.rsplit_once('/').unwrap_or_default();
        let feature = group.split('/').next().unwrap_or_default();
        let is_defined = match kind {
            "req" | "dsn" => self.defined.contains(&format!("{kind}:{id}")),
            _ => numbered(group, name).is_none_or(|(number, _)| self.numbers.contains_key(&number)),
        };
        if !self.groups.contains(feature) || !is_defined {
            problems.push(format!("{kind}:{id} is not part of the export"));
        }
        let new = numbered(group, name).and_then(|(number, rest)| {
            let new = self.numbers.get(&number)?;
            Some(format!("{}-{new:03}{rest}", number.1))
        });
        let name = new.unwrap_or_else(|| name.to_string());
        // The first revision of everything, and still any where any was asked for.
        let revision = match revision {
            None => "",
            Some(revision) if revision.contains(['x', '*']) => "#*",
            Some(_) => "#1",
        };
        format!("{kind}:{group}/{name}{revision}{rest}")
    }

    fn label(
        &self,
        group: Option<&str>,
        label: &str,
        digits: &str,
        problems: &mut Vec<String>,
    ) -> String {
        let old = format!("{label}-{digits}");
        let Some(group) = group else {
            problems.push(format!(
                "{old} does not say of which feature; write the whole ID"
            ));
            return old;
        };
        let new = numbered(group, &old).and_then(|(number, _)| self.numbers.get(&number));
        new.map(|new| format!("{label}-{new:03}"))
            .unwrap_or_else(|| {
                problems.push(format!("{old} is not part of the export"));
                old
            })
    }

    fn link(&self, target: &str, document: &Document, problems: &mut Vec<String>) -> String {
        let link = Link {
            line: 1,
            label: String::new(),
            target: target.to_string(),
        };
        // the check of the finished documents looks at web addresses
        let Some(place) = link.resolve(self.project, &document.source) else {
            return target.to_string();
        };
        let source = self.project.relative(&place.path);
        let Some(new) = self.files.get(&source) else {
            problems.push(format!("the link to {target} leaves the export"));
            return target.to_string();
        };
        let path = match target.split('#').next() {
            Some("") => String::new(),
            _ => relative(&document.path, new),
        };
        let Some((_, fragment)) = target.split_once('#') else {
            return path;
        };
        format!("{path}#{}", self.fragment(&decoded(fragment), &source))
    }

    /// The anchor of a heading such as `FR-003: Roles`.
    fn fragment(&self, fragment: &str, source: &str) -> String {
        static HEADING: LazyLock<Regex> = LazyLock::new(|| regex(r"^(?i)(fr|sc)-(\d+)"));
        let group = feature_dir(source).and_then(|dir| ident::group_for_dir(dir).ok());
        let new = group
            .zip(HEADING.captures(fragment))
            .and_then(|(group, m)| {
                let (number, _) = numbered(&group, &m[0])?;
                let new = self.numbers.get(&number)?;
                Some(format!("{}-{new:03}{}", number.1, &fragment[m[0].len()..]))
            });
        new.unwrap_or_else(|| fragment.to_string())
    }
}

/// The directory of the feature that a path below `specs/` belongs to.
pub fn feature_dir(path: &str) -> Option<&str> {
    path.strip_prefix("specs/")?.split('/').next()
}

fn decision(path: &str) -> Option<u32> {
    adr::number_of(path.strip_prefix(adr::ADR_DIR)?.strip_prefix('/')?)
}

/// The way from one document to another.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let dirs = from.len() - 1;
    let same = (0..dirs.min(to.len() - 1)).take_while(|&at| from[at] == to[at]);
    let same = same.count();
    let up = std::iter::repeat_n("..", dirs - same);
    let path: Vec<&str> = up.chain(to[same..].iter().copied()).collect();
    path.join("/").replace(' ', "%20")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_goes_up_and_down() {
        let from = "specs/001-a/contracts/api.md";
        for (to, way) in [
            ("specs/001-a/contracts/b.md", "b.md"),
            ("specs/001-a/spec.md", "../spec.md"),
            ("specs/002-b/spec.md", "../../002-b/spec.md"),
            (
                ".specify/memory/constitution.md",
                "../../../.specify/memory/constitution.md",
            ),
        ] {
            assert_eq!(relative(from, to), way);
        }
    }
}
