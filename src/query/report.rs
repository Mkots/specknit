//! What `specknit query` found, and how it is shown.

use serde::Serialize;

use crate::lifecycle::Record;
use crate::memory::Decision;
use crate::output::Report;
use crate::trace::{Direction, Edge, Link, Requirement, Resolution, Traversal};

/// What was asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "name", rename_all = "lowercase")]
pub enum Subject {
    /// Without a revision.
    Item(String),
    /// The ID group.
    Feature(String),
    File(String),
    /// Such as `ADR-0001`.
    Decision(String),
}

#[derive(Debug, Serialize)]
pub struct QueryReport {
    pub subject: Subject,
    /// Set for a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<FileReport>,
    /// Records that name these requirements, or the one that was asked for.
    pub decisions: Vec<Decision>,
    pub requirements: Vec<Requirement>,
    /// What the requirements came from and what became of them, the earliest
    /// first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<Record>,
    /// Set if it was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Traversal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downstream: Option<Traversal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileReport {
    pub file: String,
    pub traced: bool,
    /// Whether flashtrace knows files with such a name.
    pub supported: bool,
    /// How many tags it has.
    pub tags: usize,
    /// Tags that no item needs.
    pub unlinked_tags: Vec<Link>,
}

/// A link to code or a test.
fn link(link: &Link) -> String {
    let state = if link.outdated {
        "  made for another revision"
    } else {
        ""
    };
    format!("{}  {}:{}{state}", link.id, link.file, link.line)
}

impl Requirement {
    // [impl:query/fr-002#1]
    /// Everything about it, for a person.
    pub fn text(&self) -> Vec<String> {
        let title = self.title.as_deref();
        let title = title.map_or(String::new(), |title| format!(" \"{title}\""));
        let (file, line, status) = (&self.file, self.line, self.status);
        let mut lines = vec![format!("{}{title}  {file}:{line}  [{status}]", self.id)];
        let statement = self.statement.lines();
        lines.extend(statement.map(|line| format!("    {line}").trim_end().to_string()));
        let mut part = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.push(format!("  {title}"));
                lines.extend(entries.iter().map(|entry| format!("    • {entry}")));
            }
        };
        let design = self.design.iter().map(|edge| match &edge.to {
            Some(to) if edge.resolution == Resolution::Matched => {
                let title = to.title.as_deref().unwrap_or_default();
                format!("{} \"{title}\"  {}:{}", to.id, to.file, to.line)
            }
            _ => edge.text(),
        });
        part("Design", design.collect());
        let (tests, code): (Vec<_>, Vec<_>) = self.links.iter().partition(|link| link.is_test());
        part("Implementation", code.into_iter().map(link).collect());
        part("Tests", tests.into_iter().map(link).collect());
        part("Missing", self.missing.clone());
        let edges = |edges: &[Edge]| edges.iter().map(Edge::text).collect();
        part("Relies on", edges(&self.dependencies));
        part("Is needed by", edges(&self.dependents));
        lines
    }
}

impl Traversal {
    /// The items by distance, and the links between them.
    pub fn text(&self) -> Vec<String> {
        let title = match self.direction {
            Direction::Upstream => "Upstream, what it relies on",
            Direction::Downstream => "Downstream, what relies on it",
        };
        let limit = self
            .depth
            .map_or(String::new(), |depth| format!(", up to depth {depth}"));
        let mut lines = vec![format!("{title}{limit}")];
        let reached = self.nodes.iter().filter(|reached| reached.depth > 0);
        for reached in reached {
            let node = &reached.node;
            let title = node.title.as_deref().unwrap_or_default();
            let (depth, id) = (reached.depth, &node.id);
            lines.push(format!(
                "  {depth}  {id} \"{title}\"  {}:{}",
                node.file, node.line
            ));
        }
        if lines.len() == 1 {
            lines.push("  nothing".to_string());
        }
        let edges = self.edges.iter();
        let edges: Vec<_> = edges.map(|edge| format!("  • {}", edge.text())).collect();
        if !edges.is_empty() {
            lines.push("Links, as they are written".to_string());
            lines.extend(edges);
        }
        if self.truncated {
            lines.push("There is more beyond this depth; raise --depth to see it.".to_string());
        }
        lines
    }
}

impl Report for QueryReport {
    fn text(&self) -> String {
        let mut blocks = Vec::new();
        if let Some(file) = &self.file {
            blocks.push(file.text());
        }
        if let Subject::Decision(_) = self.subject {
            blocks.push(self.decisions.iter().map(Decision::text).collect());
            if self.requirements.is_empty() {
                blocks.push(vec!["It names no requirement that exists.".to_string()]);
            }
        } else if let (Subject::Item(id), []) = (&self.subject, &self.requirements[..]) {
            blocks.push(vec![format!("{id} does not exist any more.")]);
        } else if self.requirements.is_empty() && self.file.is_none() {
            blocks.push(vec!["The feature has no requirements.".to_string()]);
        }
        blocks.extend(self.requirements.iter().map(Requirement::text));
        if !self.history.is_empty() {
            let records = self.history.iter().flat_map(|record| {
                let why = record.change.why();
                let why = why.map(|why| format!("      because: {why}"));
                let text = format!("  • {}  {}", record.change.text(), record.place());
                std::iter::once(text).chain(why)
            });
            let title = "History, as it was recorded".to_string();
            blocks.push(std::iter::once(title).chain(records).collect());
        }
        if !self.decisions.is_empty() && !matches!(self.subject, Subject::Decision(_)) {
            let decisions = self.decisions.iter();
            let decisions = decisions.map(|decision| format!("  • {}", decision.text()));
            blocks.push(
                std::iter::once("Decisions".to_string())
                    .chain(decisions)
                    .collect(),
            );
        }
        let walks = self.upstream.iter().chain(&self.downstream);
        blocks.extend(walks.map(Traversal::text));
        let blocks: Vec<_> = blocks.iter().map(|lines| lines.join("\n")).collect();
        blocks.join("\n\n")
    }
}

impl FileReport {
    fn text(&self) -> Vec<String> {
        let state = if !self.traced && !self.supported {
            "flashtrace does not read files of this type"
        } else if !self.traced {
            "it is ignored, so flashtrace does not read it"
        } else if self.tags == 0 {
            "it has no tags"
        } else if self.tags == 1 {
            "1 tag"
        } else {
            &format!("{} tags", self.tags)
        };
        let mut lines = vec![format!("{}: {state}", self.file)];
        let unlinked = self.unlinked_tags.iter();
        lines.extend(unlinked.map(|tag| format!("  • {}:{} is not needed", tag.id, tag.line)));
        lines
    }
}
