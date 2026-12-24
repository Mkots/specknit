//! A traversal as a Mermaid flowchart, which GitHub shows in Markdown.

use std::collections::BTreeMap;

use super::QueryReport;
use crate::trace::{Edge, Relation, Resolution, Traversal};

// [impl:query/fr-005#1]
/// The diagram of the directions that were asked for. Arrows point from the
/// item with the reference to the one that it asks for.
pub fn diagram(report: &QueryReport) -> String {
    let walks: Vec<&Traversal> = report.upstream.iter().chain(&report.downstream).collect();
    // IDs can be defined twice, but not in one place. Their text never becomes
    // the name of a node, because Mermaid has reserved words and characters.
    let mut names = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut lines = vec!["flowchart LR".to_string()];
    let mut edges: Vec<&Edge> = Vec::new();
    for walk in &walks {
        for reached in &walk.nodes {
            let node = &reached.node;
            let place = (node.id.as_str(), node.file.as_str(), node.line);
            if names.contains_key(&place) {
                continue;
            }
            let name = format!("n{}", names.len());
            let title = node.title.as_deref().unwrap_or_default();
            let title = if title.is_empty() {
                String::new()
            } else {
                format!("<br>{}", escape(title))
            };
            lines.push(format!("    {name}[\"{}{title}\"]", escape(&node.id)));
            sources.insert(reached.index, name.clone());
            names.insert(place, name);
        }
        for edge in &walk.edges {
            if !edges.contains(&edge) {
                edges.push(edge);
            }
        }
    }
    for (index, edge) in edges.into_iter().enumerate() {
        let from = &sources[&edge.source];
        let to = edge
            .to
            .as_ref()
            .map(|to| (to.id.as_str(), to.file.as_str(), to.line));
        let to = match to.and_then(|place| names.get(&place)) {
            Some(name) => name.clone(),
            None => {
                let label = escape(&edge.reference);
                lines.push(format!("    m{index}([\"{label}<br>does not exist\"])"));
                format!("m{index}")
            }
        };
        let label = escape(&edge.reference);
        let (arrow, label) = match (edge.relation, edge.resolution) {
            (_, Resolution::RevisionMismatch) => {
                ("-.->", format!("needs {label}<br>revision mismatch"))
            }
            (_, Resolution::Missing) => ("-.->", format!("needs {label}")),
            (Relation::Forward, _) => ("==>", format!("forwards to {label}")),
            _ => ("-->", format!("needs {label}")),
        };
        lines.push(format!("    {from} {arrow}|\"{label}\"| {to}"));
    }
    if walks.iter().any(|walk| walk.truncated) {
        let depth = walks.iter().find_map(|walk| walk.depth).unwrap_or_default();
        lines.push(format!("    more([\"more beyond depth {depth}\"])"));
    }
    lines.join("\n")
}

/// Text for a label in quotes: whatever Mermaid, its Markdown or HTML could
/// interpret becomes an entity code.
pub(crate) fn escape(text: &str) -> String {
    let mut escaped = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || " /:.,-()'?!+=".contains(c) {
            escaped.push(c);
        } else if c.is_whitespace() {
            escaped.push(' ');
        } else {
            escaped.push_str(&format!("#{};", u32::from(c)));
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_cannot_leave_its_quotes() {
        assert_eq!(
            escape("a\"] --> b\n<i>`x`;#1*_"),
            "a#34;#93; --#62; b #60;i#62;#96;x#96;#59;#35;1#42;#95;"
        );
        assert_eq!(escape("req:auth/fr-001#2"), "req:auth/fr-001#35;2");
    }
}
