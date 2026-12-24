//! A file as declarations, statements and imports.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use tree_sitter::{Language, Node, TreeCursor};

use super::super::files::fingerprint;
use crate::runners::js_tests::declarations::{add_tokens, descendants, first_line, named, parse};
use crate::runners::js_tests::literal::unescape;
use crate::runners::js_tests::surroundings;

/// Longer strings are texts, not paths.
const LONGEST_PATH: usize = 200;

/// Specifier, name in the other module or `None` for all of it, and line.
type Import = (String, Option<String>, usize);

#[derive(Debug, Default)]
pub struct Module {
    declarations: Vec<(Vec<String>, Part)>,
    /// What runs when the file is loaded, besides declarations and tests.
    pub statements: Part,
    pub whole: Part,
    /// By the name in this file.
    pub imports: BTreeMap<String, Import>,
    /// Imports without a name.
    pub effects: Vec<(String, usize)>,
    pub exports: BTreeMap<String, Export>,
    /// `export * from`
    pub stars: Vec<(String, usize)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Export {
    /// Something at the top level, which can be an import.
    Local(String),
    /// Of another module, or that module as a whole.
    From(String, Option<String>),
}

/// A piece of source and what is in it.
#[derive(Debug, Default)]
pub struct Part {
    /// Its fingerprint.
    pub source: String,
    pub first_line: usize,
    /// Every name of a value in it.
    pub names: BTreeSet<String>,
    pub loads: Vec<(Load, usize)>,
    pub has_snapshots: bool,
    is_empty: bool,
}

/// Something that is loaded without an import statement.
#[derive(Debug, PartialEq, Eq)]
pub enum Load {
    Module(String),
    /// The call, whose argument is no constant.
    Computed(String),
    /// `import.meta.glob`. Empty if a pattern is no constant.
    Glob(Vec<String>),
    /// `vi.mock('...')`
    Mock(String),
    /// A string that can be a path.
    Path(String),
}

impl Module {
    pub fn parse(text: &str, language: &Language) -> Result<Self, String> {
        let tree = parse(text, language)?;
        let root = tree.root_node();
        let tests = surroundings(text, language, None)?.tests;
        let mut module = Self {
            whole: Part::new(text, &[root]),
            ..Self::default()
        };
        let mut statements = Vec::new();
        for statement in named(root) {
            module.add(text, statement, &tests, &mut statements);
        }
        module.statements = Part::new(text, &statements);
        Ok(module)
    }

    /// Whether the name is one at the top level.
    pub fn has(&self, name: &str) -> bool {
        self.imports.contains_key(name) || self.declared(name).next().is_some()
    }

    pub fn declared<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Part> {
        let declarations = self.declarations.iter();
        let declarations = declarations.filter(move |(names, _)| names.iter().any(|n| n == name));
        declarations.map(|(_, part)| part)
    }

    /// Every import and every export of something from elsewhere.
    pub fn sources(&self) -> impl Iterator<Item = (&str, Option<&str>, usize)> {
        let imports = self.imports.values();
        let imports = imports.map(|(from, name, line)| (from.as_str(), name.as_deref(), *line));
        let exports = self.exports.values().filter_map(|export| match export {
            Export::From(from, name) => Some((from.as_str(), name.as_deref(), 1)),
            Export::Local(_) => None,
        });
        let others = self.effects.iter().chain(&self.stars);
        let others = others.map(|(from, line)| (from.as_str(), None, *line));
        imports.chain(exports).chain(others)
    }

    fn add<'t>(
        &mut self,
        text: &str,
        statement: Node<'t>,
        tests: &[Range<usize>],
        statements: &mut Vec<Node<'t>>,
    ) {
        match statement.kind() {
            "import_statement" => self.add_import(text, statement),
            "export_statement" => self.add_export(text, statement, statements),
            // these are gone at run time
            "interface_declaration"
            | "type_alias_declaration"
            | "ambient_declaration"
            | "empty_statement"
            | "hash_bang_line" => {}
            _ if tests.contains(&statement.byte_range()) => {}
            _ => {
                let names = declared_names(text, statement);
                if names.is_empty() {
                    statements.push(statement);
                } else {
                    let part = Part::new(text, &[statement]);
                    self.declarations.push((names, part));
                }
            }
        }
    }

    fn add_import(&mut self, text: &str, statement: Node) {
        let line = first_line(statement);
        if has_token(statement, &["type", "typeof"]) {
            return;
        }
        let source = statement.child_by_field_name("source");
        let source = source.and_then(|source| constant(text, source));
        for clause in named(statement) {
            match clause.kind() {
                // `import x = require('y')`
                "import_require_clause" => {
                    let from = clause.child_by_field_name("source");
                    let from = from.and_then(|from| constant(text, from));
                    let name = named(clause).find(|node| node.kind() == "identifier");
                    if let (Some(from), Some(name)) = (from, name) {
                        let name = text[name.byte_range()].to_string();
                        self.imports.insert(name, (from, None, line));
                    }
                    return;
                }
                "import_clause" => {
                    let Some(from) = &source else { return };
                    self.add_clause(text, clause, from, line);
                    return;
                }
                _ => {}
            }
        }
        if let Some(from) = source {
            self.effects.push((from, line));
        }
    }

    fn add_clause(&mut self, text: &str, clause: Node, from: &str, line: usize) {
        let mut add = |local: Node, name: Option<String>| {
            let local = text[local.byte_range()].to_string();
            self.imports.insert(local, (from.to_string(), name, line));
        };
        for node in named(clause) {
            match node.kind() {
                "identifier" => add(node, Some("default".to_string())),
                "namespace_import" => {
                    if let Some(name) = named(node).next() {
                        add(name, None);
                    }
                }
                _ => {
                    for specifier in named(node).filter(|node| !has_token(*node, &["type"])) {
                        let Some(name) = specifier.child_by_field_name("name") else {
                            continue;
                        };
                        let local = specifier.child_by_field_name("alias").unwrap_or(name);
                        add(local, Some(plain(text, name)));
                    }
                }
            }
        }
    }

    fn add_export<'t>(&mut self, text: &str, statement: Node<'t>, statements: &mut Vec<Node<'t>>) {
        let line = first_line(statement);
        let is_default = has_token(statement, &["default"]);
        if let Some(declaration) = statement.child_by_field_name("declaration") {
            let names = declared_names(text, declaration);
            if names.is_empty() {
                return;
            }
            for name in &names {
                let exported = if is_default { "default" } else { name };
                let local = Export::Local(name.clone());
                self.exports.insert(exported.to_string(), local);
            }
            self.declarations
                .push((names, Part::new(text, &[statement])));
            return;
        }
        if let Some(value) = statement.child_by_field_name("value") {
            let name = "default".to_string();
            self.exports
                .insert(name.clone(), Export::Local(name.clone()));
            self.declarations
                .push((vec![name], Part::new(text, &[value])));
            return;
        }
        if has_token(statement, &["type"]) {
            return;
        }
        let from = statement.child_by_field_name("source");
        let from = from.and_then(|from| constant(text, from));
        let mut has_names = false;
        for clause in named(statement) {
            match clause.kind() {
                "namespace_export" => {
                    has_names = true;
                    if let (Some(name), Some(from)) = (named(clause).next(), &from) {
                        let export = Export::From(from.clone(), None);
                        self.exports.insert(plain(text, name), export);
                    }
                }
                "export_clause" => {
                    has_names = true;
                    for specifier in named(clause).filter(|node| !has_token(*node, &["type"])) {
                        let Some(name) = specifier.child_by_field_name("name") else {
                            continue;
                        };
                        let alias = specifier.child_by_field_name("alias").unwrap_or(name);
                        let name = plain(text, name);
                        let export = match &from {
                            Some(from) => Export::From(from.clone(), Some(name)),
                            None => Export::Local(name),
                        };
                        self.exports.insert(plain(text, alias), export);
                    }
                }
                _ => {}
            }
        }
        match from {
            Some(from) if !has_names => self.stars.push((from, line)),
            None if !has_names => statements.push(statement),
            _ => {}
        }
    }
}

impl Part {
    /// The statements at these places.
    pub fn of(text: &str, language: &Language, places: &[Range<usize>]) -> Result<Self, String> {
        let tree = parse(text, language)?;
        let mut nodes = Vec::new();
        for place in places {
            add_inside(tree.root_node(), place, &mut nodes);
        }
        Ok(Self::new(text, &nodes))
    }

    pub fn is_empty(&self) -> bool {
        self.is_empty
    }

    fn new(text: &str, nodes: &[Node]) -> Self {
        let mut tokens = Vec::new();
        let mut part = Self {
            is_empty: nodes.is_empty(),
            first_line: nodes.first().map_or(1, |node| first_line(*node)),
            ..Self::default()
        };
        for node in nodes {
            add_tokens(*node, text, &mut tokens);
            part.scan(text, &mut node.walk());
        }
        part.source = fingerprint(tokens.iter().map(String::as_str));
        part
    }

    /// Look at everything that has a value at run time.
    fn scan(&mut self, text: &str, cursor: &mut TreeCursor) {
        let node = cursor.node();
        let source = &text[node.byte_range()];
        match node.kind() {
            "comment"
            | "type_annotation"
            | "type_arguments"
            | "type_parameters"
            | "interface_declaration"
            | "type_alias_declaration"
            | "import_statement" => return,
            "identifier" | "shorthand_property_identifier" => {
                self.names.insert(source.to_string());
            }
            "property_identifier" => {
                self.has_snapshots |= [
                    "toMatchSnapshot",
                    "toMatchFileSnapshot",
                    "toMatchAriaSnapshot",
                    "toHaveScreenshot",
                ]
                .contains(&source);
            }
            "string" | "template_string" => {
                if let Some(path) = constant(text, node).filter(|text| is_path(text)) {
                    self.loads.push((Load::Path(path), first_line(node)));
                }
            }
            "call_expression" => self.add_call(text, node),
            _ => {}
        }
        if cursor.goto_first_child() {
            loop {
                self.scan(text, cursor);
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
            cursor.goto_parent();
        }
    }

    // [impl:review-inputs/fr-011#1]
    fn add_call(&mut self, text: &str, call: Node) {
        let (Some(function), Some(arguments)) = (
            call.child_by_field_name("function"),
            call.child_by_field_name("arguments"),
        ) else {
            return;
        };
        let callee: String = text[function.byte_range()].split_whitespace().collect();
        let first = named(arguments).next();
        let value = first.and_then(|first| constant(text, first));
        let load = match callee.as_str() {
            "import" | "require" | "vi.importActual" | "vi.importMock" => match value {
                Some(specifier) => Load::Module(specifier),
                None if first.is_none() => return,
                None => {
                    let source = text[call.byte_range()].split_whitespace();
                    Load::Computed(source.collect::<Vec<_>>().join(" "))
                }
            },
            "import.meta.glob" => {
                let patterns = first.map_or_else(Vec::new, |first| match first.kind() {
                    "array" => named(first).map(|node| constant(text, node)).collect(),
                    _ => vec![value],
                });
                let patterns: Option<Vec<String>> = patterns.into_iter().collect();
                Load::Glob(patterns.unwrap_or_default())
            }
            "vi.mock" | "vi.doMock" | "jest.mock" => {
                // also as in `vi.mock(import('./x'))`
                let inner = first.filter(|first| first.kind() == "call_expression");
                let inner = inner.and_then(|call| call.child_by_field_name("arguments"));
                let inner = inner.and_then(|arguments| named(arguments).next());
                let inner = inner.and_then(|argument| constant(text, argument));
                match value.or(inner) {
                    Some(specifier) => Load::Mock(specifier),
                    None => return,
                }
            }
            _ => return,
        };
        self.loads.push((load, first_line(call)));
    }
}

/// The largest nodes in a part of the text.
fn add_inside<'t>(node: Node<'t>, place: &Range<usize>, found: &mut Vec<Node<'t>>) {
    if node.start_byte() >= place.start && node.end_byte() <= place.end {
        found.push(node);
    } else if node.start_byte() < place.end && node.end_byte() > place.start {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            add_inside(child, place, found);
        }
    }
}

fn is_path(text: &str) -> bool {
    text.contains('/')
        && text.len() <= LONGEST_PATH
        && !text.contains("://")
        && !text.contains(['\n', '\0'])
}

/// The value of a string without substitutions.
pub fn constant(text: &str, node: Node) -> Option<String> {
    let is_constant = match node.kind() {
        "string" => true,
        "template_string" => named(node).all(|part| part.kind() != "template_substitution"),
        _ => false,
    };
    let text = &text[node.byte_range()];
    (is_constant && text.len() > 1).then(|| unescape(&text[1..text.len() - 1]))
}

/// A name, which can be written as a string.
fn plain(text: &str, node: Node) -> String {
    constant(text, node).unwrap_or_else(|| text[node.byte_range()].to_string())
}

fn has_token(node: Node, tokens: &[&str]) -> bool {
    let mut cursor = node.walk();
    let mut children = node.children(&mut cursor);
    children.any(|child| !child.is_named() && tokens.contains(&child.kind()))
}

/// The names that a statement declares.
fn declared_names(text: &str, statement: Node) -> Vec<String> {
    let of = |node: Node| text[node.byte_range()].to_string();
    match statement.kind() {
        "lexical_declaration" | "variable_declaration" => {
            let declarators = named(statement).filter(|node| node.kind() == "variable_declarator");
            let names = declarators.filter_map(|node| node.child_by_field_name("name"));
            // a default value in a pattern adds names, which does no harm
            let names = names.flat_map(|name| descendants(name, |_| true));
            let names = names.filter(|node| {
                matches!(
                    node.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                )
            });
            names.map(of).collect()
        }
        "function_declaration"
        | "generator_function_declaration"
        | "function_signature"
        | "class_declaration"
        | "abstract_class_declaration"
        | "enum_declaration"
        | "internal_module" => statement
            .child_by_field_name("name")
            .map(of)
            .into_iter()
            .collect(),
        // `namespace x {}` is an expression for the grammar
        "expression_statement" => {
            let inner = named(statement).next();
            let inner = inner.filter(|node| node.kind() == "internal_module");
            inner.map_or_else(Vec::new, |inner| declared_names(text, inner))
        }
        _ => Vec::new(),
    }
}
