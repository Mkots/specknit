//! Tests in JavaScript and TypeScript: from a tag to the titles of tests.
//!
//! Vitest and Playwright declare tests with nested calls such as
//! `describe('login', () => { test('works', ...) })`. The code is only read,
//! never run, so a title has to be a constant, and the call has to be reached
//! exactly once. Everything else is reported and not guessed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tree_sitter::{Language, Node, Parser};

use super::{ExpectedTest, Names, Selection, Suite, TestSources, Unresolved, real};

pub const SEPARATOR: &str = " > ";

const TYPESCRIPT: [&str; 3] = ["ts", "mts", "cts"];
/// A grammar that has JSX and is a superset of JavaScript.
const TSX: [&str; 5] = ["tsx", "js", "jsx", "mjs", "cjs"];
/// Files that change what is tested and that the trace does not read.
const MANIFESTS: [&str; 6] = [
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];

/// How one runner declares tests.
pub struct Dialect {
    /// Functions that declare a test.
    pub tests: &'static [&'static str],
    /// Functions that declare a suite, also as in `test.describe`.
    pub suites: &'static [&'static str],
    /// `test.skip('title', ...)`
    pub modifiers: &'static [&'static str],
    /// `test.skipIf(condition)('title', ...)`
    pub conditions: &'static [&'static str],
    /// `test.each(table)('title', ...)`
    pub generators: &'static [&'static str],
    /// Whether a suite can consist of a callback only.
    pub untitled_suites: bool,
}

/// The path of a test. A suite without a title does not show up in it.
pub fn path(suites: Vec<String>, title: String) -> Vec<String> {
    let titles = suites.into_iter().chain([title]);
    titles.filter(|title| !title.is_empty()).collect()
}

// [impl:runners/fr-009#1]
/// A report that was written elsewhere has absolute paths that fit nothing.
pub fn expect_files_in<'a>(
    root: &Path,
    files: impl IntoIterator<Item = &'a PathBuf>,
) -> Result<(), String> {
    let root = real(root);
    let mut first = None;
    for file in files {
        if file.starts_with(&root) {
            return Ok(());
        }
        first = first.or(Some(file));
    }
    match first {
        Some(file) => Err(format!(
            "it is about files such as {}, none of which is in the workspace {}",
            file.display(),
            root.display()
        )),
        None => Ok(()),
    }
}

pub struct JsTests {
    dialect: &'static Dialect,
    root: PathBuf,
    inputs: Vec<PathBuf>,
}

impl JsTests {
    pub fn new(dialect: &'static Dialect, project: &Path, root: &Path) -> Self {
        // the lock file of a monorepo is above its packages
        let directories = root.ancestors().take_while(|dir| dir.starts_with(project));
        let manifests = directories.flat_map(|dir| MANIFESTS.map(|name| dir.join(name)));
        Self {
            dialect,
            root: real(root),
            inputs: manifests.filter(|file| file.is_file()).collect(),
        }
    }
}

impl TestSources for JsTests {
    fn select(&self, file: &Path, line: usize) -> Result<Vec<Selection>, Unresolved> {
        let file = real(file);
        let extension = file.extension().unwrap_or_default().to_string_lossy();
        let is = |extensions: &[&str]| extensions.contains(&extension.as_ref());
        let language = if is(&TYPESCRIPT) {
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT
        } else if is(&TSX) {
            tree_sitter_typescript::LANGUAGE_TSX
        } else {
            let reason = "the file is not JavaScript or TypeScript";
            return Err(Unresolved::Elsewhere(reason.to_string()));
        };
        if !file.starts_with(&self.root) {
            return Err(Unresolved::Elsewhere(format!(
                "the file is not in the workspace {}",
                self.root.display()
            )));
        }
        let text =
            std::fs::read_to_string(&file).map_err(|error| Unresolved::Here(error.to_string()))?;
        let (names, tests) =
            select(&text, &language.into(), self.dialect, line).map_err(Unresolved::Here)?;
        let tests = tests.into_iter().map(|path| ExpectedTest {
            names: Names::Only(path.clone()),
            path,
            cases: 1,
        });
        Ok(vec![Selection {
            suite: Suite::File(file),
            names,
            tests: tests.collect(),
        }])
    }

    fn inputs(&self) -> &[PathBuf] {
        &self.inputs
    }
}

/// Titles from the outermost suite to the test.
type Titles = Vec<String>;

// [impl:runners/fr-005#1]
/// What belongs to the tag at `line`, and the tests that the source has there.
fn select(
    text: &str,
    language: &Language,
    dialect: &Dialect,
    line: usize,
) -> Result<(Names, Vec<Titles>), String> {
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
    let mut reader = Reader {
        text,
        dialect,
        aliases: HashMap::new(),
    };
    reader.find_aliases(root);
    let entries = reader.entries(root);
    let (path, declaration) = locate(&entries, line, &[])?;

    let mut all = Outline::default();
    all.add(&entries, &[]);
    let unique = |paths: &[Titles], path: &Titles| {
        if paths.iter().filter(|other| *other == path).count() > 1 {
            let name = path.join(SEPARATOR);
            return Err(format!("the title \"{name}\" is not unique in the file"));
        }
        Ok(())
    };
    match declaration {
        What::Suite { body, title, .. } => {
            if title.as_deref() == Some("") {
                return Err("the suite at the tag has no title".to_string());
            }
            unique(&all.suites, &path)?;
            let mut inside = Outline::default();
            inside.add(body, &path);
            if let Some(line) = inside.unknown {
                return Err(format!(
                    "the suite has tests that only a run can name (line {line})"
                ));
            }
            for test in &inside.tests {
                unique(&all.tests, test)?;
            }
            Ok((Names::Below(path), inside.tests))
        }
        _ => {
            unique(&all.tests, &path)?;
            Ok((Names::Only(path.clone()), vec![path]))
        }
    }
}

/// A statement, reduced to the tests it declares.
struct Entry {
    first_line: usize,
    last_line: usize,
    what: What,
}

/// A title is `None` if it is not a constant.
enum What {
    Test(Option<String>),
    Suite {
        title: Option<String>,
        /// Line on which the callback starts.
        opened: usize,
        body: Vec<Entry>,
    },
    /// Such as `if`: its statements run at most once.
    Block(Vec<Entry>),
    /// Declarations in a loop or a function, or a suite whose callback is
    /// somewhere else. The line is that of the first one.
    Unknown(usize),
    Other,
}

// [impl:runners/fr-006#1]
fn only_a_run_can_name(line: usize) -> String {
    format!("only a run can name the test at the tag (line {line})")
}

/// The declaration that contains `line` or is the next statement after it.
fn locate<'a>(
    entries: &'a [Entry],
    line: usize,
    above: &[String],
) -> Result<(Titles, &'a What), String> {
    let nothing = || "the tag is not at a test or a suite of tests".to_string();
    let entry = entries.iter().find(|entry| entry.last_line >= line);
    let entry = entry.ok_or_else(nothing)?;
    let titled = |title: &Option<String>| match title {
        Some(title) => Ok(path(above.to_vec(), title.clone())),
        None => Err(only_a_run_can_name(entry.first_line)),
    };
    match &entry.what {
        What::Test(title) => Ok((titled(title)?, &entry.what)),
        What::Suite {
            title,
            opened,
            body,
        } => {
            let path = titled(title)?;
            if line > *opened {
                locate(body, line, &path)
            } else {
                Ok((path, &entry.what))
            }
        }
        What::Block(entries) if line > entry.first_line => locate(entries, line, above),
        What::Unknown(line) => Err(only_a_run_can_name(*line)),
        What::Block(_) | What::Other => Err(nothing()),
    }
}

/// All declarations below some entries.
#[derive(Default)]
struct Outline {
    tests: Vec<Titles>,
    suites: Vec<Titles>,
    /// Line of the first test whose path is not known.
    unknown: Option<usize>,
}

impl Outline {
    fn add(&mut self, entries: &[Entry], above: &[String]) {
        for entry in entries {
            match &entry.what {
                What::Test(Some(title)) => self.tests.push(path(above.to_vec(), title.clone())),
                What::Suite {
                    title: Some(title),
                    body,
                    ..
                } => {
                    let path = path(above.to_vec(), title.clone());
                    if !title.is_empty() {
                        self.suites.push(path.clone());
                    }
                    self.add(body, &path);
                }
                What::Test(None) | What::Suite { title: None, .. } => {
                    self.unknown = self.unknown.or(Some(entry.first_line));
                }
                What::Block(entries) => self.add(entries, above),
                What::Unknown(line) => self.unknown = self.unknown.or(Some(*line)),
                What::Other => {}
            }
        }
    }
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
            _ => {}
        }
        self.undeclared(statement)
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
        let callee = self.callee(call.child_by_field_name("function")?)?;
        let arguments = call.child_by_field_name("arguments")?;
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
            return Some(What::Test(title));
        }
        let Some(function) = arguments.iter().find(|argument| is_function(**argument)) else {
            return Some(if rest.is_empty() {
                // `describe.todo('title')`
                What::Suite {
                    title,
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
            opened: first_line(body),
            body: match body.kind() {
                "statement_block" => self.entries(body),
                // `() => test(...)`
                _ => vec![Entry {
                    first_line: first_line(body),
                    last_line: last_line(body),
                    what: self
                        .declaration(body)
                        .unwrap_or_else(|| self.undeclared(body)),
                }],
            },
        })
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

/// The children that are not punctuation or comments.
fn named(node: Node) -> impl Iterator<Item = Node> {
    let children = (0..node.named_child_count()).filter_map(move |i| node.named_child(i as u32));
    children.filter(|child| child.kind() != "comment")
}

/// `node` and what is below it, in the order of the source, entering only
/// what `enter` accepts.
fn descendants<'t>(node: Node<'t>, enter: impl Fn(Node) -> bool) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut open = vec![node];
    while let Some(node) = open.pop() {
        found.push(node);
        if enter(node) {
            let children: Vec<_> = named(node).collect();
            open.extend(children.into_iter().rev());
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
        let mut children = (0..node.child_count()).filter_map(|i| node.child(i as u32));
        node = children.find(|child| child.has_error())?;
    }
}

fn first_line(node: Node) -> usize {
    node.start_position().row + 1
}

fn last_line(node: Node) -> usize {
    node.end_position().row + 1
}

/// The value of a JavaScript string by what is between its quotes.
fn unescape(raw: &str) -> String {
    // escapes can give the halves of a character
    let mut units = Vec::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            chars.next_if_eq(&'\n');
            push(&mut units, '\n');
            continue;
        }
        if c != '\\' {
            push(&mut units, c);
            continue;
        }
        let Some(escaped) = chars.next() else { break };
        let digits = match escaped {
            'x' => 2,
            'u' => 4,
            _ => 0,
        };
        if digits > 0 {
            let code: String = if chars.next_if_eq(&'{').is_some() {
                chars.by_ref().take_while(|c| *c != '}').collect()
            } else {
                chars.by_ref().take(digits).collect()
            };
            let code = u32::from_str_radix(&code, 16).unwrap_or(0xfffd);
            match (u16::try_from(code), char::from_u32(code)) {
                (Ok(unit), _) => units.push(unit),
                (_, Some(c)) => push(&mut units, c),
                _ => units.push(0xfffd),
            }
            continue;
        }
        match escaped {
            'n' => push(&mut units, '\n'),
            'r' => push(&mut units, '\r'),
            't' => push(&mut units, '\t'),
            'b' => push(&mut units, '\u{8}'),
            'f' => push(&mut units, '\u{c}'),
            'v' => push(&mut units, '\u{b}'),
            '0' => push(&mut units, '\0'),
            // a line that goes on
            '\n' | '\u{2028}' | '\u{2029}' => {}
            '\r' => {
                chars.next_if_eq(&'\n');
            }
            other => push(&mut units, other),
        }
    }
    String::from_utf16_lossy(&units)
}

fn push(units: &mut Vec<u16>, c: char) {
    units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIALECT: Dialect = Dialect {
        tests: &["test", "it"],
        suites: &["describe"],
        modifiers: &["only", "skip"],
        conditions: &["skipIf"],
        generators: &["each"],
        untitled_suites: true,
    };

    /// The titles at a line, or the start of the reason.
    fn at(source: &str, line: usize) -> Result<String, String> {
        let language = tree_sitter_typescript::LANGUAGE_TSX.into();
        select(source, &language, &DIALECT, line).map(|(names, _)| match names {
            Names::Only(path) => path.join(SEPARATOR),
            Names::Below(path) | Names::AtOrBelow(path) => path.join(SEPARATOR) + " > *",
        })
    }

    #[test]
    fn a_tag_belongs_to_the_declaration_around_or_after_it() {
        let source = "\
// 1
import { x } from 'y'
// 3
describe('outer', { retry: 1 }, async () => {
  // 5
  beforeEach(() => {})
  /* 7 */
  it.only('first', async () => {
    // 9
  })
  if (x) {
    // 12
    test.skipIf(x)(`second`, function () {})
  }
  test.skip(x, 'a reason')
  // 16
}) // 17
// 18
test.describe.skip('other', () => it('third', () => {}))
// 20
";
        let nothing = "the tag is not at a test or a suite of tests";
        for (line, expected) in [
            (1, Err(nothing)),
            (3, Ok("outer > *")),
            (4, Ok("outer > *")),
            (5, Err(nothing)),
            (7, Ok("outer > first")),
            (9, Ok("outer > first")),
            (11, Err(nothing)),
            (12, Ok("outer > second")),
            (15, Err(nothing)),
            (16, Err(nothing)),
            (18, Ok("other > *")),
            (20, Err(nothing)),
        ] {
            let expected = expected.map(str::to_string).map_err(str::to_string);
            assert_eq!(at(source, line), expected, "line {line}");
        }
    }

    #[test]
    fn functions_can_have_other_names() {
        for source in [
            "import { test as base } from 'x'\nbase('works', () => {})",
            "export const mine = test.extend<Fixtures>({})\nmine('works', () => {})",
            "import { it as a } from 'x'\nconst b = a.extend({}).extend({})\nb.only('works', f)",
            "test.extend({})('works', () => {})",
        ] {
            let line = source.lines().count();
            assert_eq!(at(source, line), Ok("works".into()), "{source}");
        }
        assert!(at("/x/.test('works')", 1).is_err());
        assert!(at("other('works', () => {})", 1).is_err());
    }

    #[test]
    fn a_title_that_is_computed_is_not_guessed() {
        for source in [
            "test(name, () => {})",
            "test('a' + 'b', () => {})",
            "test(`a ${b}`, () => {})",
            "test.skip(name, () => {})",
            "test.each([1])('a', () => {})",
            "test.each`a\n${1}`('a', () => {})",
            "describe.each([1])('a', () => {})",
            "describe('a', body)",
            "[1].forEach((n) => { test('a', () => {}) })",
            "function shared() { test('a', () => {}) }",
        ] {
            let reason = at(source, 1).unwrap_err();
            assert!(
                reason.starts_with("only a run can name"),
                "{source}: {reason}"
            );
        }
        let inside = "describe('a', () => [1].forEach(() => test('b', () => {})))";
        assert!(at(inside, 1).unwrap_err().contains("only a run can name"));
        let nested = "describe(name, () => {\n  test('a', () => {})\n})";
        assert!(at(nested, 2).is_err());
        let untitled = "test.describe(() => {\n  test('a', () => {})\n})";
        assert_eq!(at(untitled, 2), Ok("a".into()));
        assert!(at(untitled, 1).unwrap_err().contains("no title"));
        assert!(at("test('a', () => {", 1).unwrap_err().contains("parsed"));
    }

    #[test]
    fn titles_are_what_javascript_makes_of_them() {
        for (raw, value) in [
            ("a", "a"),
            (r"\'a\' \\ \n", "'a' \\ \n"),
            (r"\x41\u0042\u{43}", "ABC"),
            (r"\ud83e\udd80 \u{1F980}", "🦀 🦀"),
            ("a\\\nb", "ab"),
            ("a\r\nb", "a\nb"),
        ] {
            assert_eq!(unescape(raw), value, "{raw}");
        }
    }
}
