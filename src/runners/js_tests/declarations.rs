//! First stage: the source of a file as a tree of declared tests.
//!
//! What cannot be read without running the code is in the tree as such, so
//! that the next stage can refuse it.

use std::collections::HashMap;
use std::ops::Range;

use tree_sitter::{Language, Node, Parser, Tree};

use super::Dialect;
use super::literal::unescape;
use crate::runners::Place;

/// A statement, reduced to the tests it declares.
pub struct Entry {
    pub first_line: usize,
    pub last_line: usize,
    /// Where the statement is in the text.
    pub bytes: Range<usize>,
    pub what: What,
}

/// A title is `None` if it is not a constant. A place is the point of the
/// call that a stack trace names.
pub enum What {
    Test {
        title: Option<String>,
        place: Place,
        /// Whether a table gives it any number of cases.
        generated: bool,
        /// Whether the function with its body is part of the call.
        has_body: bool,
    },
    Suite {
        title: Option<String>,
        place: Place,
        /// Line on which the callback starts.
        opened: usize,
        body: Vec<Entry>,
    },
    /// Such as `if`: its statements run at most once.
    Block(Vec<Entry>),
    /// Such as `for`, or the callback of `forEach`: its statements run any
    /// number of times.
    Loop(Vec<Entry>),
    /// Declarations in a function that anything can call, or a suite whose
    /// callback is somewhere else. The line is that of the first one.
    Unknown(usize),
    Other,
}

/// The declarations of a file, statement by statement.
pub fn read(text: &str, language: &Language, dialect: &Dialect) -> Result<Vec<Entry>, String> {
    let tree = parse(text, language)?;
    let root = tree.root_node();
    let mut reader = Reader {
        text,
        dialect,
        aliases: HashMap::new(),
    };
    reader.find_aliases(root);
    Ok(reader.entries(root))
}

/// The tokens of the statement at `bytes`, without comments. The end of a
/// statement is a token too, because it need not be visible.
pub fn tokens(text: &str, language: &Language, bytes: Range<usize>) -> Result<Vec<String>, String> {
    let tree = parse(text, language)?;
    let node = tree
        .root_node()
        .descendant_for_byte_range(bytes.start, bytes.end)
        .ok_or("the statement is not in the file")?;
    let mut found = Vec::new();
    add_tokens(node, text, &mut found);
    Ok(found)
}

pub fn add_tokens(node: Node, text: &str, found: &mut Vec<String>) {
    let kind = node.kind();
    // White space counts in a string, and it is no node of its own.
    if node.child_count() == 0 || matches!(kind, "string" | "template_string") {
        if kind != "comment" {
            found.push(text[node.byte_range()].to_string());
        }
        return;
    }
    for child in (0..count(node.child_count())).filter_map(|i| node.child(i)) {
        add_tokens(child, text, found);
    }
    if kind.ends_with("_statement") {
        found.push("<end>".to_string());
    }
}

pub fn parse(text: &str, language: &Language) -> Result<Tree, String> {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .map_err(|error| error.to_string())?;
    let tree = parser
        .parse(text, None)
        .ok_or("the file cannot be parsed")?;
    let root = tree.root_node();
    if root.has_error() {
        let line = first_error(root).map_or(1, first_line);
        return Err(format!("the file cannot be parsed (line {line})"));
    }
    Ok(tree)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Test,
    Suite,
}

struct Reader<'a> {
    text: &'a str,
    dialect: &'a Dialect,
    /// Other names of the functions, in this file.
    aliases: HashMap<String, Kind>,
}

impl Reader<'_> {
    fn text(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }

    fn kind_of(&self, name: &str) -> Option<Kind> {
        if let Some(kind) = self.aliases.get(name) {
            Some(*kind)
        } else if self.dialect.tests.contains(&name) {
            Some(Kind::Test)
        } else if self.dialect.suites.contains(&name) {
            Some(Kind::Suite)
        } else {
            None
        }
    }

    /// `import { test as setup }` and `const test = base.extend(...)`.
    fn find_aliases(&mut self, root: Node) {
        for statement in named(root) {
            let statement = match statement.kind() {
                "export_statement" => match statement.child_by_field_name("declaration") {
                    Some(declaration) => declaration,
                    None => continue,
                },
                _ => statement,
            };
            for node in descendants(statement, |node| {
                matches!(
                    node.kind(),
                    "import_statement"
                        | "import_clause"
                        | "named_imports"
                        | "lexical_declaration"
                        | "variable_declaration"
                )
            }) {
                let (name, kind) = match node.kind() {
                    "import_specifier" => {
                        let name = node.child_by_field_name("name");
                        (
                            node.child_by_field_name("alias"),
                            name.and_then(|name| self.kind_of(self.text(name))),
                        )
                    }
                    "variable_declarator" => {
                        let value = node.child_by_field_name("value");
                        (
                            node.child_by_field_name("name"),
                            value.and_then(|value| self.extended(value)),
                        )
                    }
                    _ => continue,
                };
                if let (Some(name), Some(kind)) = (name, kind) {
                    let name = self.text(name).to_string();
                    self.aliases.insert(name, kind);
                }
            }
        }
    }

    /// The kind of `test.extend(...)`.
    fn extended(&self, value: Node) -> Option<Kind> {
        let function = value.child_by_field_name("function")?;
        let property = function.child_by_field_name("property")?;
        if value.kind() != "call_expression" || self.text(property) != "extend" {
            return None;
        }
        let object = function.child_by_field_name("object")?;
        match object.kind() {
            "identifier" => self.kind_of(self.text(object)),
            _ => self.extended(object),
        }
    }

    /// The statements of a program or block.
    fn entries(&self, block: Node) -> Vec<Entry> {
        named(block).map(|node| self.entry(node)).collect()
    }

    fn entry(&self, statement: Node) -> Entry {
        Entry {
            first_line: first_line(statement),
            last_line: last_line(statement),
            bytes: statement.byte_range(),
            what: self.what(statement),
        }
    }

    fn what(&self, statement: Node) -> What {
        match statement.kind() {
            "expression_statement" => {
                let expression = named(statement).next();
                if let Some(what) = expression.and_then(|call| self.declaration(call)) {
                    return what;
                }
            }
            "if_statement" | "else_clause" | "statement_block" | "try_statement"
            | "catch_clause" | "finally_clause" => {
                return What::Block(self.entries(statement));
            }
            "for_statement" | "for_in_statement" | "while_statement" | "do_statement" => {
                if let Some(body) = statement.child_by_field_name("body") {
                    return self.repeated(body);
                }
            }
            _ => {}
        }
        if let Some(body) = self.iteration(statement) {
            return self.repeated(body);
        }
        self.undeclared(statement)
    }

    fn repeated(&self, body: Node) -> What {
        let entries = match body.kind() {
            "statement_block" => self.entries(body),
            _ => vec![self.expression_or_statement(body)],
        };
        if entries
            .iter()
            .all(|entry| matches!(entry.what, What::Other))
        {
            return What::Other;
        }
        What::Loop(entries)
    }

    /// The body of `() => test(...)` is an expression.
    fn expression_or_statement(&self, body: Node) -> Entry {
        let what = self.declaration(body).unwrap_or_else(|| self.what(body));
        Entry {
            first_line: first_line(body),
            last_line: last_line(body),
            bytes: body.byte_range(),
            what,
        }
    }

    /// The body of the callback in `table.forEach((row) => { ... })`.
    fn iteration<'t>(&self, statement: Node<'t>) -> Option<Node<'t>> {
        let call = match statement.kind() {
            "expression_statement" => named(statement).next()?,
            _ => statement,
        };
        if call.kind() != "call_expression" {
            return None;
        }
        let method = call
            .child_by_field_name("function")?
            .child_by_field_name("property")?;
        if !["forEach", "map", "flatMap"].contains(&self.text(method)) {
            return None;
        }
        let callback = named(call.child_by_field_name("arguments")?).next()?;
        is_function(callback)
            .then(|| callback.child_by_field_name("body"))
            .flatten()
    }

    /// What is left if `node` is no declaration itself: it can contain some.
    fn undeclared(&self, node: Node) -> What {
        let declared = descendants(node, |_| true)
            .into_iter()
            .find(|node| self.declaration(*node).is_some());
        declared.map_or(What::Other, |node| What::Unknown(first_line(node)))
    }

    /// The test or suite that a call declares.
    fn declaration(&self, call: Node) -> Option<What> {
        if call.kind() != "call_expression" {
            return None;
        }
        let function = call.child_by_field_name("function")?;
        let callee = self.callee(function)?;
        let arguments = call.child_by_field_name("arguments")?;
        // V8 names the last name of a chain, or the parenthesis after a call
        let place = self.place(match function.kind() {
            "member_expression" => function.child_by_field_name("property")?,
            "call_expression" => arguments,
            _ => function,
        });
        if arguments.kind() != "arguments" {
            return None;
        }
        let arguments: Vec<Node> = named(arguments).collect();
        let (first, rest) = arguments.split_first()?;
        let untitled = callee.kind == Kind::Suite && self.dialect.untitled_suites;
        let title = match self.constant(*first) {
            Some(title) => Some(title),
            None if untitled && is_function(*first) => Some(String::new()),
            // `test.skip(condition, 'reason')` is an annotation
            None if callee.modified && !rest.iter().any(|argument| is_function(*argument)) => {
                return None;
            }
            None if rest.is_empty() => return None,
            None => None,
        };
        let title = title.filter(|_| !callee.generated);
        if callee.kind == Kind::Test {
            // also as in `test('title', wrapped(() => {}))`
            let mut inside = rest.iter().flat_map(|node| descendants(*node, |_| true));
            return Some(What::Test {
                title,
                place,
                generated: callee.generated,
                has_body: inside.any(is_function),
            });
        }
        let Some(function) = arguments.iter().find(|argument| is_function(**argument)) else {
            return Some(if rest.is_empty() {
                // `describe.todo('title')`
                What::Suite {
                    title,
                    place,
                    opened: last_line(call),
                    body: Vec::new(),
                }
            } else {
                What::Unknown(first_line(call))
            });
        };
        let body = function.child_by_field_name("body")?;
        Some(What::Suite {
            title,
            place,
            opened: first_line(body),
            body: match body.kind() {
                "statement_block" => self.entries(body),
                _ => vec![self.expression_or_statement(body)],
            },
        })
    }

    fn place(&self, node: Node) -> Place {
        let start = node.start_byte();
        let line = self.text[..start].rfind('\n').map_or(0, |end| end + 1);
        Place {
            line: first_line(node),
            column: self.text[line..start].encode_utf16().count() + 1,
        }
    }

    /// Read a chain such as `test.describe.only` or `it.skipIf(x)`.
    fn callee(&self, node: Node) -> Option<Callee> {
        match node.kind() {
            "identifier" => Some(Callee {
                kind: self.kind_of(self.text(node))?,
                modified: false,
                generated: false,
            }),
            "member_expression" => {
                let callee = self.callee(node.child_by_field_name("object")?)?;
                let property = self.text(node.child_by_field_name("property")?);
                if self.dialect.suites.contains(&property) {
                    Some(Callee {
                        kind: Kind::Suite,
                        ..callee
                    })
                } else if self.dialect.modifiers.contains(&property) {
                    Some(Callee {
                        modified: true,
                        ..callee
                    })
                } else {
                    None
                }
            }
            "call_expression" => {
                let function = node.child_by_field_name("function")?;
                let callee = self.callee(function.child_by_field_name("object")?)?;
                let property = self.text(function.child_by_field_name("property")?);
                if self.dialect.generators.contains(&property) {
                    Some(Callee {
                        generated: true,
                        ..callee
                    })
                } else if self.dialect.conditions.contains(&property) || property == "extend" {
                    Some(callee)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// The value of a string, or of a template without substitutions.
    fn constant(&self, node: Node) -> Option<String> {
        let is_constant = match node.kind() {
            "string" => true,
            "template_string" => named(node).all(|part| part.kind() != "template_substitution"),
            _ => false,
        };
        let text = self.text(node);
        is_constant.then(|| unescape(&text[1..text.len() - 1]))
    }
}

struct Callee {
    kind: Kind,
    /// Has a modifier such as `skip`.
    modified: bool,
    /// Declares one test for each row of a table.
    generated: bool,
}

fn is_function(node: Node) -> bool {
    matches!(node.kind(), "arrow_function" | "function_expression")
}

/// tree-sitter returns the number of children as `usize`, but takes an index as
/// `u32`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the number is a u32 inside tree-sitter"
)]
fn count(children: usize) -> u32 {
    children as u32
}

/// The children that are not punctuation or comments.
pub fn named(node: Node) -> impl DoubleEndedIterator<Item = Node> {
    let children = (0..count(node.named_child_count())).filter_map(move |i| node.named_child(i));
    children.filter(|child| child.kind() != "comment")
}

/// `node` and what is below it, in the order of the source, entering only
/// what `enter` accepts.
pub fn descendants<'t>(node: Node<'t>, enter: impl Fn(Node) -> bool) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut open = vec![node];
    while let Some(node) = open.pop() {
        found.push(node);
        if enter(node) {
            open.extend(named(node).rev());
        }
    }
    found
}

fn first_error(root: Node) -> Option<Node> {
    let mut node = root;
    loop {
        if node.is_error() || node.is_missing() {
            return Some(node);
        }
        let mut children = (0..count(node.child_count())).filter_map(|i| node.child(i));
        node = children.find(|child| child.has_error())?;
    }
}

pub fn first_line(node: Node) -> usize {
    node.start_position().row + 1
}

fn last_line(node: Node) -> usize {
    node.end_position().row + 1
}
