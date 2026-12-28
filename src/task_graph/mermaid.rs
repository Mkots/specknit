//! The graph as a Mermaid flowchart, which GitHub shows in Markdown.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use super::order::Because;
use super::problems::Place;
use super::report::GraphReport;
use super::schedule::State;
use crate::query::escape;

/// Longer titles are cut.
const TITLE: usize = 60;

fn key(place: &Place) -> (Option<&str>, usize) {
    (place.tasks_file.as_deref(), place.line)
}

// [impl:task-graph/fr-011#1]
/// Arrows point from a task to the one that waits for it, in the direction of
/// the work. Lines with a cross are conflicts.
pub fn diagram(report: &GraphReport) -> String {
    let mut lines = vec!["flowchart LR".to_string()];
    // two tasks can have one ID, but not one line
    let places = report.tasks.iter().map(|task| &task.place);
    let mut names: BTreeMap<_, String> = BTreeMap::new();
    for place in places {
        names.insert(key(place), format!("n{}", names.len()));
    }
    let mut phase = None;
    let mut phases = 0;
    for task in &report.tasks {
        if phase != Some(&task.phase) {
            if phase.is_some_and(Option::is_some) {
                lines.push("    end".to_string());
            }
            if let Some(title) = &task.phase {
                lines.push(format!("    subgraph p{phases}[\"{}\"]", escape(title)));
                phases += 1;
            }
            phase = Some(&task.phase);
        }
        let mut title: String = task.title.chars().take(TITLE).collect();
        if title.len() < task.title.len() {
            title.push_str("...");
        }
        let class = match task.state {
            Some(State::Ready) => ":::ready",
            Some(State::Waiting) => ":::waiting",
            Some(State::Blocked) => ":::blocked",
            Some(State::Completed) => ":::completed",
            None => "",
        };
        let (name, id) = (&names[&key(&task.place)], &task.place.id);
        lines.push(format!("    {name}[\"{id}<br>{}\"]{class}", escape(&title)));
    }
    if phase.is_some_and(Option::is_some) {
        lines.push("    end".to_string());
    }
    // tasks of other features
    for need in report.tasks.iter().flat_map(|task| &task.needs) {
        let count = names.len();
        if let Entry::Vacant(entry) = names.entry(key(&need.place)) {
            let name = entry.insert(format!("n{count}"));
            lines.push(format!("    {name}[\"{}\"]:::other", need.place.id));
        }
    }
    for task in &report.tasks {
        let to = &names[&key(&task.place)];
        for need in &task.needs {
            let from = &names[&key(&need.place)];
            let arrow = match need.because {
                Because::Prerequisite => "-->",
                Because::Phase | Because::Sequence => "-.->",
            };
            lines.push(format!("    {from} {arrow} {to}"));
        }
    }
    for pair in &report.conflicts {
        let [a, b] = pair.tasks.each_ref().map(|place| &names[&key(place)]);
        lines.push(format!("    {a} x--x|\"{}\"| {b}", escape(&pair.path)));
    }
    for (class, style) in [
        ("ready", "stroke:#2a7,stroke-width:3px"),
        ("waiting", "stroke:#c80,stroke-width:2px"),
        ("blocked", "stroke:#888"),
        ("completed", "stroke:#2a7,stroke-dasharray:3"),
        ("other", "stroke:#888,stroke-dasharray:3"),
    ] {
        // most plans need no other feature
        if class == "other" && names.keys().all(|(file, _)| file.is_none()) {
            continue;
        }
        lines.push(format!("    classDef {class} {style}"));
    }
    lines.join("\n")
}
