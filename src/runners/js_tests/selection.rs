//! Second stage: from the line of a tag to the declaration it belongs to.

use tree_sitter::Language;

use super::declarations::{self, Entry, What};
use super::{Dialect, SEPARATOR, path};
use crate::runners::{Declaration, Names};

/// Titles from the outermost suite to the test.
pub type Titles = Vec<String>;

// [impl:runners/fr-005#1]
/// What belongs to the tag at `line`, and the tests that the source has there.
pub fn select(
    text: &str,
    language: &Language,
    dialect: &Dialect,
    line: usize,
) -> Result<(Names, Vec<Titles>), String> {
    let entries = declarations::read(text, language, dialect)?;
    let (path, entry) = locate(&entries, line, &[])?;
    check(&entries, path, entry)
}

/// The source of what [`select`] finds.
pub fn declaration(
    text: &str,
    language: &Language,
    dialect: &Dialect,
    line: usize,
) -> Result<Declaration, String> {
    let entries = declarations::read(text, language, dialect)?;
    let (path, entry) = locate(&entries, line, &[])?;
    check(&entries, path.clone(), entry)?;
    if let Some(line) = without_body(std::slice::from_ref(entry)) {
        return Err(format!("the test does not contain its body (line {line})"));
    }
    Ok(Declaration {
        path,
        first_line: entry.first_line,
        text: text[entry.bytes.clone()].to_string(),
        tokens: declarations::tokens(text, language, entry.bytes.clone())?,
    })
}

/// Line of the first test whose function is not part of its declaration.
fn without_body(entries: &[Entry]) -> Option<usize> {
    entries.iter().find_map(|entry| match &entry.what {
        What::Test { has_body, .. } => (!has_body).then_some(entry.first_line),
        What::Suite { body, .. } | What::Block(body) => without_body(body),
        What::Unknown(_) | What::Other => None,
    })
}

/// The names of the tests in `entry`, if they are certain.
fn check(entries: &[Entry], path: Titles, entry: &Entry) -> Result<(Names, Vec<Titles>), String> {
    let mut all = Outline::default();
    all.add(entries, &[]);
    let unique = |paths: &[Titles], path: &Titles| {
        if paths.iter().filter(|other| *other == path).count() > 1 {
            let name = path.join(SEPARATOR);
            return Err(format!("the title \"{name}\" is not unique in the file"));
        }
        Ok(())
    };
    match &entry.what {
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

// [impl:runners/fr-006#1]
fn only_a_run_can_name(line: usize) -> String {
    format!("only a run can name the test at the tag (line {line})")
}

/// The declaration that contains `line` or is the next statement after it.
fn locate<'a>(
    entries: &'a [Entry],
    line: usize,
    above: &[String],
) -> Result<(Titles, &'a Entry), String> {
    let nothing = || "the tag is not at a test or a suite of tests".to_string();
    let entry = entries.iter().find(|entry| entry.last_line >= line);
    let entry = entry.ok_or_else(nothing)?;
    let titled = |title: &Option<String>| match title {
        Some(title) => Ok(path(above.to_vec(), title.clone())),
        None => Err(only_a_run_can_name(entry.first_line)),
    };
    match &entry.what {
        What::Test { title, .. } => Ok((titled(title)?, entry)),
        What::Suite {
            title,
            opened,
            body,
        } => {
            let path = titled(title)?;
            if line > *opened {
                locate(body, line, &path)
            } else {
                Ok((path, entry))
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
                What::Test {
                    title: Some(title), ..
                } => self.tests.push(path(above.to_vec(), title.clone())),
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
                What::Test { title: None, .. } | What::Suite { title: None, .. } => {
                    self.unknown = self.unknown.or(Some(entry.first_line));
                }
                What::Block(entries) => self.add(entries, above),
                What::Unknown(line) => self.unknown = self.unknown.or(Some(*line)),
                What::Other => {}
            }
        }
    }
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

    fn source_at(source: &str, line: usize) -> Result<Declaration, String> {
        let language = tree_sitter_typescript::LANGUAGE_TSX.into();
        declaration(source, &language, &DIALECT, line)
    }

    #[test]
    fn the_tokens_of_a_declaration_are_its_meaning() {
        let tokens = |source: &str| source_at(source, 1).unwrap().tokens;
        let source = "test('a', () => { pay(1); return 'a b' })";
        for same in [
            "// 1\ntest('a',() => {\n  /* 3 */ pay( 1 );\n  // 4\n  return 'a b'\n})\ntest('b', () => {})",
            "describe('x', () => {\n  test('a', () => { pay(1); return 'a b' })\n})",
        ] {
            let line = if same.starts_with("describe") { 2 } else { 1 };
            let found = source_at(same, line).unwrap().tokens;
            assert_eq!(found, tokens(source), "{same}");
        }
        for other in [
            "test('a', () => { pay(1); return 'a  b' })",
            "test('a', () => { pay(1); return\n'a b' })",
            "test('a', () => { pay(1); return `a b` })",
            "test.skip('a', () => { pay(1); return 'a b' })",
        ] {
            assert_ne!(tokens(other), tokens(source), "{other}");
        }
        assert_ne!(
            tokens("test('a', () => { x = `a ${b}` })"),
            tokens("test('a', () => { x = `a  ${b}` })")
        );
    }

    #[test]
    fn a_declaration_is_cut_out_of_its_file() {
        let source = "const ü = 1\ndescribe('x', () => {\n  // 3\n  it('ö', wrapped(async () => {}));\n  it('b', body)\n})";
        let found = source_at(source, 3).unwrap();
        assert_eq!(found.path, ["x", "ö"]);
        assert_eq!(found.first_line, 4);
        assert_eq!(found.text, "it('ö', wrapped(async () => {}));");
        for line in [2, 5] {
            let reason = source_at(source, line).unwrap_err();
            assert_eq!(reason, "the test does not contain its body (line 5)");
        }
        let generated = "test.each([1])('a', () => {})";
        assert!(source_at(generated, 1).unwrap_err().contains("only a run"));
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
}
