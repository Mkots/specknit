//! Second stage: from the line of a tag to the declaration it belongs to.

use std::ops::Range;

use oxc_span::SourceType;

use super::declarations::{self, Entry, What};
use super::{Dialect, SEPARATOR};
use crate::runners::{Declaration, ExpectedTest, Names};

/// What belongs to a tag, for the results of a run.
#[derive(Debug, PartialEq, Eq)]
pub struct Selected {
    pub names: Names,
    /// The tests that the source has there.
    pub tests: Vec<ExpectedTest>,
    /// Whether only a run knows how many cases there are.
    pub open: bool,
}

/// Titles from the outermost suite, as far as they are constant.
type Titles = Vec<Option<String>>;

/// A declaration with the suites around it.
struct Located<'a> {
    titles: Titles,
    entry: &'a Entry,
    /// Whether a loop is around it.
    repeated: bool,
}

/// What belongs to the tag at `line`.
pub fn select(
    text: &str,
    language: SourceType,
    dialect: &Dialect,
    line: usize,
) -> Result<Selected, String> {
    let entries = declarations::read(text, language, dialect)?;
    let found = locate(&entries, line, &[])?;
    match &found.entry.what {
        What::Suite {
            title, body, place, ..
        } => {
            let mut tests = Vec::new();
            add_tests(body, &found.titles, &mut tests)?;
            Ok(Selected {
                names: Names::Within(*place, title.clone()),
                tests,
                // the code can call helpers that declare more
                open: true,
            })
        }
        What::Test {
            title,
            place,
            generated,
            ..
        } => {
            let names = Names::At(*place, title.clone());
            Ok(Selected {
                tests: vec![ExpectedTest {
                    path: shown(&found.titles, place.line),
                    names: names.clone(),
                    cases: 1,
                }],
                names,
                open: *generated || found.repeated,
            })
        }
        _ => Err(no_test()),
    }
}

/// The source of what [`select`] finds, if it does not depend on a run.
pub fn declaration(
    text: &str,
    language: SourceType,
    dialect: &Dialect,
    line: usize,
) -> Result<Declaration, String> {
    let entries = declarations::read(text, language, dialect)?;
    let found = locate(&entries, line, &[])?;
    let entry = found.entry;
    let constant: Option<Vec<String>> = found.titles.into_iter().collect();
    let path = constant
        .filter(|_| !found.repeated)
        .map(without_empty)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| only_a_run_can_name(entry.first_line))?;
    check_titles(&entries, &path, entry)?;
    if let Some(line) = without_body(std::slice::from_ref(entry)) {
        return Err(format!("the test does not contain its body (line {line})"));
    }
    Ok(Declaration {
        path,
        first_line: entry.first_line,
        text: text[entry.bytes.clone()].to_string(),
        tokens: declarations::tokens(text, language, &entry.bytes)?,
    })
}

/// What is around a test in its file, besides other tests.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// The statement at the tag.
    pub test: Range<usize>,
    /// The suites and blocks that enclose it, from the outermost.
    pub enclosing: Vec<Enclosing>,
    /// Top-level statements with tests.
    pub tests: Vec<Range<usize>>,
}

/// A suite, or a block such as `for`, around a test.
#[derive(Debug, PartialEq, Eq)]
pub struct Enclosing {
    pub title: String,
    /// What comes before its first statement, such as a table of cases.
    pub head: Range<usize>,
    /// Its statements besides tests, such as hooks.
    pub others: Vec<Range<usize>>,
}

/// The surroundings of what [`select`] finds at `line`, or only the tests of
/// the file if there is no line.
pub fn surroundings(
    text: &str,
    language: SourceType,
    dialect: &Dialect,
    line: Option<usize>,
) -> Result<Surroundings, String> {
    let entries = declarations::read(text, language, dialect)?;
    let is_test = |entry: &&Entry| !matches!(entry.what, What::Other | What::Unknown(_));
    let tests = entries.iter().filter(is_test);
    let mut found = Surroundings {
        tests: tests.map(|entry| entry.bytes.clone()).collect(),
        ..Surroundings::default()
    };
    let Some(line) = line else {
        return Ok(found);
    };
    found.test = locate(&entries, line, &[])?.entry.bytes.clone();
    let mut inside: &[Entry] = &entries;
    while let Some(entry) = inside.iter().find(|entry| {
        entry.bytes.start <= found.test.start
            && entry.bytes.end >= found.test.end
            && entry.bytes != found.test
    }) {
        let (title, body) = match &entry.what {
            What::Suite { title, body, .. } => (title.clone().unwrap_or_default(), body),
            What::Block(body) | What::Loop(body) => (String::new(), body),
            _ => break,
        };
        let others = body
            .iter()
            .filter(|entry| matches!(entry.what, What::Other | What::Unknown(_)));
        let start = body
            .first()
            .map_or(entry.bytes.end, |first| first.bytes.start);
        found.enclosing.push(Enclosing {
            title,
            head: entry.bytes.start..start,
            others: others.map(|entry| entry.bytes.clone()).collect(),
        });
        inside = body;
    }
    Ok(found)
}

/// Line of the first test whose function is not part of its declaration.
fn without_body(entries: &[Entry]) -> Option<usize> {
    entries.iter().find_map(|entry| match &entry.what {
        What::Test { has_body, .. } => (!has_body).then_some(entry.first_line),
        What::Suite { body, .. } | What::Block(body) | What::Loop(body) => without_body(body),
        What::Unknown(_) | What::Other => None,
    })
}

/// Whether a review can name `entry` by its titles, and all tests in it.
fn check_titles(entries: &[Entry], path: &[String], entry: &Entry) -> Result<(), String> {
    let mut all = Outline::default();
    all.add(entries, &[]);
    let unique = |paths: &[Vec<String>], path: &[String]| {
        if paths.iter().filter(|other| *other == path).count() > 1 {
            let name = path.join(SEPARATOR);
            return Err(format!("the title \"{name}\" is not unique in the file"));
        }
        Ok(())
    };
    let What::Suite { body, title, .. } = &entry.what else {
        return unique(&all.tests, path);
    };
    if title.as_deref() == Some("") {
        return Err("the suite at the tag has no title".to_string());
    }
    unique(&all.suites, path)?;
    let mut inside = Outline::default();
    inside.add(body, path);
    if let Some(line) = inside.unknown {
        return Err(format!(
            "the suite has tests that only a run can name (line {line})"
        ));
    }
    inside
        .tests
        .iter()
        .try_for_each(|test| unique(&all.tests, test))
}

fn only_a_run_can_name(line: usize) -> String {
    format!("only a run can name the test at the tag (line {line})")
}

fn no_test() -> String {
    "the tag is not at a test or a suite of tests".to_string()
}

// [impl:runners/fr-006#2]
fn in_a_function(line: usize) -> String {
    format!(
        "a function declares tests, and only a run knows who calls it (line {line}); \
         put the tag at a test that is declared directly or in a loop"
    )
}

/// The declaration that contains `line` or is the next statement after it.
fn locate<'a>(
    entries: &'a [Entry],
    line: usize,
    above: &[Option<String>],
) -> Result<Located<'a>, String> {
    let entry = entries.iter().find(|entry| entry.last_line >= line);
    let entry = entry.ok_or_else(no_test)?;
    let here = |title: &Option<String>| Located {
        titles: [above, std::slice::from_ref(title)].concat(),
        entry,
        repeated: false,
    };
    match &entry.what {
        What::Suite {
            title,
            opened,
            body,
            ..
        } if line > *opened => locate(body, line, &here(title).titles),
        What::Test { title, .. } | What::Suite { title, .. } => Ok(here(title)),
        What::Block(entries) if line > entry.first_line => locate(entries, line, above),
        What::Loop(entries) => {
            let found = if line > entry.first_line {
                locate(entries, line, above)?
            } else {
                only_one(entries, entry.first_line, above)?
            };
            Ok(Located {
                repeated: true,
                ..found
            })
        }
        What::Unknown(line) => Err(in_a_function(*line)),
        What::Block(_) | What::Other => Err(no_test()),
    }
}

/// The only declaration in a loop.
fn only_one<'a>(
    entries: &'a [Entry],
    line: usize,
    above: &[Option<String>],
) -> Result<Located<'a>, String> {
    let mut found = entries
        .iter()
        .filter(|entry| !matches!(entry.what, What::Other));
    match (found.next(), found.next()) {
        (Some(entry), None) => match &entry.what {
            What::Block(entries) | What::Loop(entries) => only_one(entries, line, above),
            _ => locate(std::slice::from_ref(entry), entry.first_line, above),
        },
        _ => Err(format!(
            "the loop at the tag declares several tests (line {line}); put the tag at one of them"
        )),
    }
}

// [impl:reporters/fr-005#1]
/// The tests that are declared in `entries`, each of which needs a case.
fn add_tests(
    entries: &[Entry],
    above: &[Option<String>],
    found: &mut Vec<ExpectedTest>,
) -> Result<(), String> {
    for entry in entries {
        let titles = |title: &Option<String>| [above, std::slice::from_ref(title)].concat();
        match &entry.what {
            What::Test { title, place, .. } => found.push(ExpectedTest {
                path: shown(&titles(title), place.line),
                names: Names::At(*place, title.clone()),
                cases: 1,
            }),
            What::Suite { title, body, .. } => add_tests(body, &titles(title), found)?,
            What::Block(entries) | What::Loop(entries) => add_tests(entries, above, found)?,
            What::Unknown(line) => return Err(in_a_function(*line)),
            What::Other => {}
        }
    }
    Ok(())
}

/// Titles for a message. A computed one is replaced by its place.
fn shown(titles: &[Option<String>], line: usize) -> Vec<String> {
    let titles = titles.iter().map(|title| match title {
        Some(title) => title.clone(),
        None => format!("(title of line {line})"),
    });
    without_empty(titles.collect())
}

fn without_empty(titles: Vec<String>) -> Vec<String> {
    titles
        .into_iter()
        .filter(|title| !title.is_empty())
        .collect()
}

/// All declarations below some entries that have constant titles.
#[derive(Default)]
struct Outline {
    tests: Vec<Vec<String>>,
    suites: Vec<Vec<String>>,
    /// Line of the first test whose path is not known.
    unknown: Option<usize>,
}

impl Outline {
    fn add(&mut self, entries: &[Entry], above: &[String]) {
        let path = |title: &String| without_empty([above, std::slice::from_ref(title)].concat());
        for entry in entries {
            match &entry.what {
                What::Test {
                    title: Some(title), ..
                } => self.tests.push(path(title)),
                What::Suite {
                    title: Some(title),
                    body,
                    ..
                } => {
                    let path = path(title);
                    if !title.is_empty() {
                        self.suites.push(path.clone());
                    }
                    self.add(body, &path);
                }
                What::Test { title: None, .. } | What::Suite { title: None, .. } => {
                    self.unknown = self.unknown.or(Some(entry.first_line));
                }
                What::Block(entries) => self.add(entries, above),
                What::Loop(_) => self.unknown = self.unknown.or(Some(entry.first_line)),
                What::Unknown(line) => self.unknown = self.unknown.or(Some(*line)),
                What::Other => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::Place;
    use crate::runners::js_tests::DIALECT;

    /// The titles at a line, or the reason.
    fn at(source: &str, line: usize) -> Result<String, String> {
        let language = SourceType::tsx();
        let entries = declarations::read(source, language, &DIALECT)?;
        let found = locate(&entries, line, &[])?;
        let path = shown(&found.titles, found.entry.first_line).join(SEPARATOR);
        Ok(match found.entry.what {
            What::Suite { .. } => path + " > *",
            _ => path,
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
        let language = SourceType::tsx();
        declaration(source, language, &DIALECT, line)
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
    fn current_syntax_is_understood() {
        for before in [
            "vi.mock('./m', async (original) => ({ ...(await original<typeof import('./m')>()) }))",
            "for (using x of xs) { f(x) }",
            "import defer * as ns from './x'",
            "export type * as T from './t'",
            "export { default } from './x.json' with { type: 'json' }",
            "interface A<in out T> { x: T }",
        ] {
            let source = format!("{before}\ntest('works', () => {{}})");
            assert_eq!(at(&source, 2), Ok("works".into()), "{before}");
        }
    }

    #[test]
    fn a_title_has_the_value_that_javascript_gives_it() {
        for (title, value) in [
            (r"'\'a\' \\ \n'", "'a' \\ \n"),
            (r"'\x41\u0042\u{43}'", "ABC"),
            (r"'\ud83e\udd80 \u{1F980}'", "🦀 🦀"),
            ("'a\\\nb'", "ab"),
            ("`a\r\nb`", "a\nb"),
        ] {
            let source = format!("test({title}, () => {{}})");
            assert_eq!(at(&source, 1), Ok(value.into()), "{title}");
        }
    }

    #[test]
    fn a_title_that_is_computed_is_replaced_by_its_place() {
        for source in [
            "test(name, () => {})",
            "test('a' + 'b', () => {})",
            "test(`a ${b}`, () => {})",
            "test.skip(name, () => {})",
        ] {
            assert_eq!(at(source, 1), Ok("(title of line 1)".into()), "{source}");
        }
        let nested = "describe(name, () => {\n  test('a', () => {})\n})";
        assert_eq!(at(nested, 2), Ok("(title of line 2) > a".into()));
        let untitled = "test.describe(() => {\n  test('a', () => {})\n})";
        assert_eq!(at(untitled, 2), Ok("a".into()));
        assert_eq!(at(untitled, 1), Ok(" > *".into()));
        assert!(at("test('a', () => {", 1).unwrap_err().contains("parsed"));
    }

    fn selected(source: &str, line: usize) -> Result<Selected, String> {
        let language = SourceType::tsx();
        select(source, language, &DIALECT, line)
    }

    #[test]
    fn a_place_is_where_a_runner_sees_the_call() {
        for (source, column) in [
            ("test('a', f)", 1),
            ("  test.only('a', f)", 8),
            ("/* 🦀 */ it('a', f)", 10),
            ("test.each([1])('a', f)", 15),
            ("test.skipIf(x)('a', f)", 15),
            ("test.for([1])('a', f)", 14),
            ("test.each`a`('a', f)", 13),
            ("test.each([1]) /* ( */ <A>('a', f)", 27),
            ("for (const x of y) test('a', f)", 20),
            ("[1].forEach((n) => { test('a', f) })", 22),
        ] {
            let found = selected(source, 1).unwrap();
            let Names::At(place, _) = found.names else {
                panic!("{source}: {found:?}");
            };
            assert_eq!(place, Place { line: 1, column }, "{source}");
        }
        let suite = selected("test.describe.serial('a', () => {})", 1).unwrap();
        let place = Place {
            line: 1,
            column: 15,
        };
        assert_eq!(suite.names, Names::Within(place, Some("a".into())));
    }

    #[test]
    fn only_a_run_counts_tables_loops_and_suites() {
        for (source, open) in [
            ("test('a', f)", false),
            ("test(name, f)", false),
            ("if (x) {\n test('a', f)\n}", false),
            ("test.each([1])('a', f)", true),
            ("for (const x of y) test('a', f)", true),
            ("describe('a', () => {})", true),
        ] {
            let line = source.lines().count().min(2);
            assert_eq!(selected(source, line).unwrap().open, open, "{source}");
        }
    }

    #[test]
    fn a_function_that_declares_tests_has_unknown_callers() {
        let source = "function shared() {\n  test('a', f)\n}";
        for line in [1, 2] {
            let reason = selected(source, line).unwrap_err();
            assert!(reason.contains("only a run knows who calls"), "{reason}");
        }
        let two = "for (const x of y) {\n  test('a', f)\n  test('b', f)\n}";
        assert!(selected(two, 1).unwrap_err().contains("several tests"));
        assert!(selected(two, 3).is_ok());
    }

    #[test]
    fn a_source_that_a_run_decides_cannot_be_reviewed() {
        for source in [
            "test(name, () => {})",
            "for (const x of y) test('a', () => {})",
            "describe('x', () => { test.each([1])('a', () => {}) })",
        ] {
            let reason = source_at(source, 1).unwrap_err();
            assert!(reason.contains("only a run can name"), "{source}: {reason}");
        }
        let twice = "test('a', () => {})\ntest('a', () => {})";
        assert!(source_at(twice, 1).unwrap_err().contains("not unique"));
    }
}
