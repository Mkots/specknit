//! The requirements of a project with their text and what is linked to them,
//! whatever the revisions say. Other commands look requirements up here.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

use flashtrace::analyze::status_of;
use flashtrace::ids::{Item, Origin, canonical_id, id_matches, key_of, parse_need_entry};
use flashtrace::languages::CODE_EXT;
use flashtrace::parse_spec::SPEC_EXT;
use flashtrace::paths::{display_relative, extension_of};
use regex::Regex;
use serde::Serialize;

use super::analysis::{self, Analysis};
use super::graph::{Edge, Graph};
use crate::error::Result;
use crate::project::Project;

/// Whether flashtrace reads files with this name, unless they are ignored.
pub fn can_be_traced(file: &Path) -> bool {
    let extension = extension_of(&file.to_string_lossy());
    SPEC_EXT.contains(&extension.as_str()) || CODE_EXT.contains(&extension.as_str())
}

/// An item that a document defines: a requirement or a design item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Requirement {
    pub id: String,
    /// The ID without its revision.
    #[serde(skip)]
    pub key: String,
    pub title: Option<String>,
    /// The text below the ID, without the lines that flashtrace interprets.
    pub statement: String,
    /// From the root of the project, like every path here.
    pub file: String,
    pub line: usize,
    /// flashtrace's word for it: `defective`, `shallow-covered` or
    /// `deep-covered`.
    pub status: &'static str,
    pub needs: Vec<String>,
    /// The way to its design items.
    pub design: Vec<Edge>,
    /// Its own code and tests, also those of design items that it is
    /// forwarded to, but not those of its dependencies.
    pub links: Vec<Link>,
    /// Needs for which there is nothing, not even in another revision.
    /// Dependencies are not among them.
    pub missing: Vec<String>,
    /// What it relies on directly.
    pub dependencies: Vec<Edge>,
    /// What relies on it directly.
    pub dependents: Vec<Edge>,
}

/// A tag in code.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Link {
    pub id: String,
    pub file: String,
    pub line: usize,
    /// It was made for another revision than the one that is needed now.
    pub outdated: bool,
}

impl Link {
    pub fn key(&self) -> &str {
        key_of(&self.id)
    }

    pub fn is_test(&self) -> bool {
        is_test(&self.id)
    }

    /// ID, file and line, whether or not it is up to date.
    pub fn place(&self) -> (&str, &str, usize) {
        (&self.id, &self.file, self.line)
    }
}

/// Whether an ID or the reference in a need is about a test.
pub fn is_test(id: &str) -> bool {
    id.starts_with("test:")
}

/// Whether a need asks for this ID, with its revision.
pub fn fits(need: &str, id: &str) -> bool {
    key_of(need) == key_of(id) && id_matches(need, id)
}

/// Whether two IDs differ in more than the spelling of the revision.
pub fn same_id(a: &str, b: &str) -> bool {
    canonical_id(a) == canonical_id(b)
}

pub struct Requirements {
    /// In the order of files and lines.
    pub items: Vec<Requirement>,
    /// Every tag in code, linked or not.
    pub tags: Vec<Link>,
    /// Its first nodes are `items`, with the same indexes.
    pub graph: Graph,
    /// Every file that was traced.
    pub files: BTreeSet<String>,
    /// The first item with each key.
    by_key: HashMap<String, usize>,
}

impl Requirements {
    // [impl:review/fr-003#2]
    pub fn load(project: &Project) -> Result<Self> {
        Ok(Self::of(&analysis::run(project)?, project))
    }

    pub(super) fn of(traced: &Analysis, project: &Project) -> Self {
        let root = project.root();
        let index = Index::new(traced, root);
        let documents = traced.items.iter().filter(|i| i.origin == Origin::Spec);
        let mut texts: HashMap<&str, Vec<String>> = HashMap::new();
        for item in documents.clone() {
            let file = item.location.file.as_str();
            texts.entry(file).or_insert_with(|| {
                let bytes = std::fs::read(file).unwrap_or_default();
                let text = String::from_utf8_lossy(&bytes);
                text.lines().map(str::to_string).collect()
            });
        }
        let graph = Graph::new(&index, &texts);
        let items = documents.enumerate().map(|(at, item)| {
            let file = item.location.file.as_str();
            let (links, missing) = index.links(item);
            Requirement {
                id: item.id.clone(),
                key: item.key.clone(),
                title: item.title.clone(),
                statement: statement(&texts[file], item.location.line),
                file: relative(root, file),
                line: item.location.line,
                status: status_of(item),
                needs: item.needs.clone(),
                design: graph.design_links(at),
                links,
                missing,
                dependencies: graph.dependencies(at),
                dependents: graph.dependents(at),
            }
        });
        let items: Vec<Requirement> = items.collect();
        let mut by_key = HashMap::new();
        for (at, item) in items.iter().enumerate() {
            by_key.entry(item.key.clone()).or_insert(at);
        }
        let code = traced.items.iter().filter(|i| i.origin == Origin::Code);
        let tags = code.map(|item| index.link(item, false)).collect();
        let files = traced.files.iter().map(|file| relative(root, file));
        Self {
            items,
            tags,
            files: files.collect(),
            graph,
            by_key,
        }
    }

    /// The places of the tags that fit a requirement or a design item, in any
    /// revision.
    pub fn linked_tags(&self) -> HashSet<(&str, &str, usize)> {
        let links = self.items.iter().flat_map(|item| &item.links);
        links.map(Link::place).collect()
    }

    /// Look up by an ID or by an ID without a revision.
    pub fn find(&self, id: &str) -> Option<&Requirement> {
        self.position(id).map(|at| &self.items[at])
    }

    /// Where the item that [`find`](Self::find) returns is in `items`.
    pub fn position(&self, id: &str) -> Option<usize> {
        let key = id.split_once('#').map_or(id, |(key, _)| key);
        self.by_key.get(key).copied()
    }
}

fn relative(root: &Path, file: &str) -> String {
    display_relative(root, file).replace('\\', "/")
}

/// The items and forwardings of a trace, by ID without revision.
pub(super) struct Index<'a> {
    pub traced: &'a Analysis,
    root: &'a Path,
    items: HashMap<&'a str, Vec<&'a Item>>,
    /// Source and target of each forwarding, by the key of its source.
    forwards: HashMap<&'a str, Vec<(&'a str, &'a str)>>,
}

#[derive(Default)]
struct Walk<'a> {
    links: BTreeSet<Link>,
    missing: Vec<String>,
    /// Places of items, and whether they were reached as outdated: a current
    /// path has to be followed even after an outdated one.
    seen: BTreeSet<(&'a str, usize, bool)>,
}

impl<'a> Index<'a> {
    fn new(traced: &'a Analysis, root: &'a Path) -> Self {
        let mut items: HashMap<_, Vec<_>> = HashMap::new();
        for item in &traced.items {
            items.entry(item.key.as_str()).or_default().push(item);
        }
        let mut forwards: HashMap<_, Vec<_>> = HashMap::new();
        for forward in &traced.forwards {
            let edge = (forward.from.as_str(), forward.to.as_str());
            forwards.entry(key_of(edge.0)).or_default().push(edge);
        }
        Self {
            traced,
            root,
            items,
            forwards,
        }
    }

    /// What has the ID in `reference`, at any revision.
    pub fn items(&self, reference: &str) -> &[&'a Item] {
        self.items.get(key_of(reference)).map_or(&[], Vec::as_slice)
    }

    pub fn relative(&self, file: &str) -> String {
        relative(self.root, file)
    }

    fn links(&self, item: &'a Item) -> (Vec<Link>, Vec<String>) {
        let mut walk = Walk::default();
        self.visit(item, false, &mut walk);
        let mut links: Vec<_> = walk.links.into_iter().collect();
        // Reached in two ways, a tag is up to date if one of them says so,
        // which sorts first.
        links.dedup_by(|b, a| (&a.id, &a.file, a.line) == (&b.id, &b.file, b.line));
        (links, walk.missing)
    }

    fn visit(&self, item: &'a Item, outdated: bool, walk: &mut Walk<'a>) {
        let place = (item.location.file.as_str(), item.location.line, outdated);
        // Several tags can share a comment, but not with the same ID.
        if item.origin == Origin::Spec && !walk.seen.insert(place) {
            return;
        }
        // A forwarding for an older revision has no effect for flashtrace, but
        // without a current one it still says where the evidence was.
        if let Some(edges) = self.forwards.get(item.key.as_str()) {
            let has_current = edges.iter().any(|(from, _)| same_id(from, &item.id));
            for (from, to) in edges {
                if has_current && !same_id(from, &item.id) {
                    continue;
                }
                let outdated = outdated || !same_id(from, &item.id);
                self.follow(to, outdated, walk);
            }
            return;
        }
        for need in &item.needs {
            if !self.is_dependency(item, need) {
                self.follow(need, outdated, walk);
            }
        }
    }

    fn follow(&self, reference: &str, outdated: bool, walk: &mut Walk<'a>) {
        let Some(targets) = self.items.get(key_of(reference)) else {
            if !walk.missing.iter().any(|missing| missing == reference) {
                walk.missing.push(reference.to_string());
            }
            return;
        };
        for target in targets {
            let outdated = outdated || !id_matches(reference, &target.id);
            if target.origin == Origin::Code && !walk.links.insert(self.link(target, outdated)) {
                continue;
            }
            self.visit(target, outdated, walk);
        }
    }

    fn link(&self, item: &Item, outdated: bool) -> Link {
        Link {
            id: item.id.clone(),
            file: relative(self.root, &item.location.file),
            line: item.location.line,
            outdated,
        }
    }
}

static ID: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*`[A-Za-z]+:[^`\s]+#[0-9.]+`\s*$"));
static KEYWORD: LazyLock<Regex> = LazyLock::new(|| regex(r"^(?:Needs|Covers|Tags):\s*(.*)$"));
static BULLET: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*[-*+]\s+\S"));

/// The line of a need, which flashtrace does not keep. In a document that is
/// not written like Markdown, it is the line of the item.
pub(super) fn need_line(lines: &[String], item: &Item, need: &str) -> usize {
    let first = item.location.line;
    let mut in_needs = false;
    for (index, line) in lines.iter().enumerate().skip(first) {
        if ID.is_match(line) {
            break;
        }
        let entries = if let Some(keyword) = KEYWORD.captures(line) {
            in_needs = line.starts_with("Needs:");
            keyword.get(1).map_or("", |entries| entries.as_str())
        } else if in_needs && BULLET.is_match(line) {
            line.trim_start()[1..].trim_start()
        } else {
            in_needs = false;
            continue;
        };
        let states = |entry: &str| parse_need_entry(entry, &item.id).as_deref() == Some(need);
        if in_needs && entries.split(',').any(states) {
            return index + 1;
        }
    }
    first
}

/// The text of the item whose ID is on `line`, up to the next heading or ID.
/// flashtrace stops at the first empty line, but what follows also says what
/// has to be done.
fn statement(lines: &[String], line: usize) -> String {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| regex(r"^#{1,6}\s"));
    static FORWARD: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*`?\[\s*\S+\s*-->\s*\S+\s*\]"));

    let mut text: Vec<&str> = Vec::new();
    let mut in_fence = false;
    let mut in_keyword = false;
    for line in lines.iter().skip(line) {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            in_fence = !in_fence;
        }
        if ID.is_match(line) || (!in_fence && HEADING.is_match(line)) {
            break;
        }
        if let Some(keyword) = KEYWORD.captures(line) {
            in_keyword = keyword[1].is_empty();
            continue;
        }
        in_keyword &= BULLET.is_match(line);
        // The line below a story separates it from the next one.
        if in_keyword || FORWARD.is_match(line) || line.trim() == "---" {
            continue;
        }
        let line = line.trim_end();
        if !(line.is_empty() && text.last().is_none_or(|last| last.is_empty())) {
            text.push(line);
        }
    }
    text.join("\n").trim_end().to_string()
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_statement_is_what_a_person_reads() {
        let text = "`req:<group>#1`\n\nOne\ntwo.\n\nNeeds:\n- impl\n- test\n\n- a point\n\
                    ```sh\n# no heading\n```\n\n---\n\n## Next\nother";
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        assert_eq!(
            statement(&lines, 1),
            "One\ntwo.\n\n- a point\n```sh\n# no heading\n```"
        );
    }
}
