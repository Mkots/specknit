//! What a test relies on besides its own source: helpers, hooks, fixtures,
//! mocks, setup files and data.
//!
//! A review of a test is only worth something as long as these are the same.
//! They are found by reading the source and following it from the test, never
//! by running it. Where that is not possible, there is a [`Doubt`] instead of a
//! guess.
//!
//! `files` reads each file of a project once. `javascript` and `rust` know what
//! a declaration or a module leads to, and the walk here is the same for both.
//! `places` compares two states of a file, tag by tag.

mod files;
mod javascript;
mod places;
mod rust;

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use files::Content;
pub use files::{Declared, Files, fingerprint};
pub use places::Place;

/// One thing that a test relies on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub kind: Kind,
    /// From the root of the project. `None` for a package from a registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Of a declaration or a package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Fingerprint of the content, if it counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The files from the test to this one, without the latter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<String>,
    /// Where it starts, for a message.
    #[serde(skip)]
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// What the scenario names.
    Contract,
    /// Code under test. Only its place counts.
    Code,
    Declaration,
    /// Statements that run whenever a file or a suite is loaded, such as hooks.
    Statements,
    File,
    /// From a registry. Only its name counts.
    Package,
}

/// Why it is not known what a test relies on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Doubt {
    pub file: String,
    pub line: usize,
    pub message: String,
}

/// Everything that a test relies on, as far as that is known.
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    /// Sorted, each once.
    pub list: Vec<Input>,
    pub doubts: Vec<Doubt>,
    /// Where the names that were followed come from, if somebody asked.
    pub imports: BTreeSet<Import>,
}

/// A name that stands for something of another module. A review does not record
/// it, but the same source means something else with another one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Import {
    pub file: String,
    pub name: String,
    /// The file, or the specifier if there is none in the project.
    pub from: String,
    /// The name in the other module. `None` for all of it.
    pub original: Option<String>,
    /// How the source writes it.
    pub written: String,
    pub line: usize,
}

impl Input {
    /// What it is, whatever its content.
    pub fn key(&self) -> (Option<&str>, Option<&str>) {
        (self.file.as_deref(), self.name.as_deref())
    }

    /// The files from the test to this one.
    pub fn way(&self) -> Vec<String> {
        self.via.iter().chain(&self.file).cloned().collect()
    }

    /// For a message.
    pub fn describe(&self) -> String {
        match (&self.file, &self.name) {
            (Some(file), Some(name)) => format!("`{name}` in {file}"),
            (Some(file), None) => file.clone(),
            (None, name) => format!("the package {}", name.as_deref().unwrap_or_default()),
        }
    }
}

impl Doubt {
    pub fn text(&self) -> String {
        format!("{} ({}:{})", self.message, self.file, self.line)
    }
}

impl Inputs {
    /// Those of several tests, each once.
    pub fn join(all: impl IntoIterator<Item = Self>) -> Self {
        let mut found = Found::default();
        for inputs in all {
            for input in inputs.list {
                found.add(input);
            }
            found.doubts.extend(inputs.doubts);
            found.imports.extend(inputs.imports);
        }
        found.finish()
    }
}

/// Collects inputs. The first way to one is the shortest.
#[derive(Default)]
struct Found {
    inputs: BTreeMap<(Option<String>, Option<String>), Input>,
    doubts: Vec<Doubt>,
    imports: BTreeSet<Import>,
}

impl Found {
    fn add(&mut self, input: Input) {
        let key = (input.file.clone(), input.name.clone());
        self.inputs.entry(key).or_insert(input);
    }

    fn finish(self) -> Inputs {
        let whole = |input: &Input| {
            let is_whole = |file: &String| {
                let whole = self.inputs.get(&(Some(file.clone()), None));
                whole.is_some_and(|whole| whole.kind == Kind::File)
            };
            input.name.is_some() && input.file.as_ref().is_some_and(is_whole)
        };
        // A declaration says nothing beside the whole file.
        let list = self.inputs.values().filter(|input| !whole(input));
        let mut list: Vec<Input> = list.cloned().collect();
        list.sort();
        let mut doubts = self.doubts;
        doubts.sort();
        doubts.dedup();
        Inputs {
            list,
            doubts,
            imports: self.imports,
        }
    }
}

/// A place in the source that leads to others.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Node {
    /// A top-level declaration, by its name.
    Name(String, String),
    /// What a module offers under a name, wherever it is defined.
    Export(String, String),
    /// What runs when the file is loaded.
    Load(String),
    /// Everything in the file.
    Whole(String),
    /// A file whose content counts, even with the code under test in it.
    Named(String),
}

/// What a piece of source leads to.
#[derive(Debug, Default)]
struct Step {
    inputs: Vec<Input>,
    next: Vec<Node>,
    doubts: Vec<Doubt>,
    imports: Vec<Import>,
    /// Patterns in the settings that fit nothing.
    unmatched: Vec<Doubt>,
}

impl Node {
    fn file(&self) -> &str {
        match self {
            Self::Name(file, _)
            | Self::Export(file, _)
            | Self::Load(file)
            | Self::Whole(file)
            | Self::Named(file) => file,
        }
    }
}

// [impl:review-inputs/fr-001#1]
impl Files {
    /// What the test at a line of a file relies on.
    pub fn of_test(&self, file: &str, line: usize) -> Inputs {
        let start = match &*self.content(file) {
            Content::JavaScript(_) => self.javascript_test(file, line),
            Content::Rust(_) => self.rust_test(file, line),
            Content::Unknown { line, message } => Step {
                doubts: vec![Doubt {
                    file: file.to_string(),
                    line: *line,
                    message: message.clone(),
                }],
                ..Step::default()
            },
            Content::Data(_) => Step {
                doubts: vec![Doubt {
                    file: file.to_string(),
                    line,
                    message: "nobody knows what a test in this language relies on".to_string(),
                }],
                ..Step::default()
            },
        };
        self.walk(file, start)
    }

    /// The same with [`Inputs::imports`], which cost more than most callers need.
    pub fn of_test_with_imports(&self, file: &str, line: usize) -> Inputs {
        self.notes_imports.set(true);
        let found = self.of_test(file, line);
        self.notes_imports.set(false);
        found
    }

    fn note(&self, step: &mut Step, import: impl FnOnce() -> Import) {
        if self.notes_imports.get() {
            step.imports.push(import());
        }
    }

    /// Breadth first, so that each input gets the shortest way.
    fn walk(&self, start: &str, first: Step) -> Inputs {
        let mut found = Found::default();
        let mut seen: HashSet<Node> = HashSet::new();
        let mut declared: HashSet<String> = HashSet::new();
        let mut open = VecDeque::from([(start.to_string(), Vec::new(), first)]);
        while let Some((file, via, mut step)) = open.pop_front() {
            if declared.insert(file.clone()) {
                self.add_declared(&file, &mut step);
            }
            found.doubts.append(&mut step.unmatched);
            found.imports.extend(step.imports.drain(..));
            let mut doubts = step.doubts;
            doubts.retain(|doubt| !self.is_declared_for(&doubt.file));
            found.doubts.append(&mut doubts);
            for input in step.inputs {
                let via = match &input.file {
                    Some(of) if *of == file => via.clone(),
                    _ => on(&via, &file),
                };
                found.add(Input { via, ..input });
            }
            for node in step.next {
                if !seen.insert(node.clone()) {
                    continue;
                }
                let next = node.file().to_string();
                let via = match next == file {
                    true => via.clone(),
                    false => on(&via, &file),
                };
                let step = self.step(&node, start);
                open.push_back((next, via, step));
            }
        }
        found.finish()
    }

    fn step(&self, node: &Node, start: &str) -> Step {
        let file = node.file();
        // [impl:review-inputs/fr-002#1]
        if !matches!(node, Node::Named(_)) && file != start && self.is_code(file) {
            return Step {
                inputs: vec![Input {
                    kind: Kind::Code,
                    file: Some(file.to_string()),
                    name: None,
                    source: None,
                    via: Vec::new(),
                    line: 1,
                }],
                ..Step::default()
            };
        }
        match &*self.content(file) {
            Content::JavaScript(module) => self.javascript_step(node, module),
            Content::Rust(module) => self.rust_step(node, module, start),
            Content::Data(source) => Step {
                inputs: vec![Input::file(file, source)],
                ..Step::default()
            },
            Content::Unknown { line, message } => Step {
                doubts: vec![Doubt {
                    file: file.to_string(),
                    line: *line,
                    message: message.clone(),
                }],
                ..Step::default()
            },
        }
    }
}

impl Files {
    /// The files that a file relies on directly, code under test included, and
    /// whether there can be others. For a test, also what its runner loads.
    pub(crate) fn neighbours(&self, file: &str, is_linked: bool) -> (BTreeSet<String>, bool) {
        let content = self.content(file);
        let node = Node::Whole(file.to_string());
        let mut step = match &*content {
            Content::JavaScript(module) => {
                let mut step = self.javascript_step(&node, module);
                if is_linked {
                    self.add_for_runner(file, module, &mut step);
                }
                step
            }
            Content::Rust(source) => self.rust_step(&node, source, ""),
            Content::Data(_) => Step::default(),
            Content::Unknown { .. } => return (BTreeSet::new(), !self.is_declared_for(file)),
        };
        self.add_declared(file, &mut step);
        let is_doubtful = !step.doubts.is_empty() && !self.is_declared_for(file);
        let next = step.next.iter().map(|node| node.file().to_string());
        (next.filter(|next| next != file).collect(), is_doubtful)
    }
}

fn on(via: &[String], file: &str) -> Vec<String> {
    let mut via = via.to_vec();
    if via.last().is_none_or(|last| last != file) {
        via.push(file.to_string());
    }
    via
}

impl Input {
    fn file(file: &str, source: &str) -> Self {
        Self {
            kind: Kind::File,
            file: Some(file.to_string()),
            name: None,
            source: Some(source.to_string()),
            via: Vec::new(),
            line: 1,
        }
    }

    fn part(kind: Kind, file: &str, name: &str, source: String, line: usize) -> Self {
        Self {
            kind,
            file: Some(file.to_string()),
            name: Some(name.to_string()),
            source: Some(source),
            via: Vec::new(),
            line,
        }
    }

    /// A declaration can have several parts, such as a type and its methods.
    fn declaration<'a>(
        file: &str,
        name: &str,
        parts: impl Iterator<Item = (&'a str, usize)>,
    ) -> Self {
        let (parts, lines): (Vec<&str>, Vec<usize>) = parts.unzip();
        let line = lines.first().copied().unwrap_or(1);
        let source = match parts[..] {
            [only] => only.to_string(),
            _ => fingerprint(parts.into_iter()),
        };
        Self::part(Kind::Declaration, file, name, source, line)
    }

    fn package(name: &str) -> Self {
        Self {
            kind: Kind::Package,
            file: None,
            name: Some(name.to_string()),
            source: None,
            via: Vec::new(),
            line: 1,
        }
    }

    /// The content of the contract that a scenario names.
    pub fn contract(files: &Files, file: &str) -> Option<Self> {
        let source = files.raw(file)?;
        Some(Self {
            kind: Kind::Contract,
            ..Self::file(file, &source)
        })
    }
}
