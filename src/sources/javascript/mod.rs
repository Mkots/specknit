//! JavaScript and TypeScript, as everything that is asked about a file.
//!
//! A syntax tree cannot outlive the memory it is in, so [`Script`] takes from
//! it what the adapters and `inputs` need: `declarations` the tests,
//! `module` the imports and declarations, and `options` what the configuration
//! of a runner names. `syntax` is the parser with its tokens.

pub mod declarations;
pub mod module;
pub mod options;
pub mod syntax;

use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use oxc_allocator::Allocator;
use oxc_span::SourceType;

use declarations::Entry;
use module::Module;
use options::Options;
use syntax::{END, parse};

/// How runners declare tests.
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

/// Vitest and Playwright together. What only one of them has means nothing to
/// the other, so the source need not tell which one runs it.
const DIALECT: Dialect = Dialect {
    tests: &["test", "it"],
    suites: &["describe", "suite"],
    modifiers: &[
        "only",
        "skip",
        "todo",
        "fails",
        "concurrent",
        "sequential",
        "shuffle",
        "fixme",
        "fail",
        "serial",
        "parallel",
    ],
    conditions: &["skipIf", "runIf"],
    generators: &["each", "for"],
    untitled_suites: true,
};

/// The language of a file, or `None` if it is not JavaScript or TypeScript.
/// JavaScript can have JSX, whatever the name of the file says.
pub fn language(file: &Path) -> Option<SourceType> {
    let language = SourceType::from_path(file).ok()?;
    Some(language.with_jsx(language.is_javascript() || language.is_jsx()))
}

/// What is in a file.
pub struct Script {
    /// The declarations of tests, statement by statement.
    pub entries: Vec<Entry>,
    pub module: Module,
    /// Empty for a file that is no configuration of a runner.
    pub options: Options,
}

impl Script {
    pub fn parse(file: &Path, text: &Rc<str>) -> Result<Self, String> {
        let language = language(file).ok_or("the file is not JavaScript or TypeScript")?;
        Self::read(file, text, language)
    }

    fn read(file: &Path, text: &Rc<str>, language: SourceType) -> Result<Self, String> {
        let allocator = Allocator::default();
        let parsed = parse(&allocator, text, language)?;
        let entries = declarations::read(text, &parsed.program, &DIALECT);
        let module = Module::new(text, &parsed, &tests(&entries));
        Ok(Self {
            entries,
            module,
            options: match options::is_configuration(file) {
                true => Options::read(text, &parsed.program),
                false => Options::default(),
            },
        })
    }

    /// The tokens of the statement at `bytes`, without comments. The end of a
    /// statement is a token too, because it need not be visible.
    pub fn tokens(&self, text: &str, bytes: &Range<usize>) -> Vec<String> {
        let mut tokens = self.module.tokens(bytes);
        // Without a semicolon, a statement is no more than the call in it.
        if !text[bytes.clone()].ends_with(';') {
            tokens.pop_if(|token| *token == END);
        }
        tokens.into_iter().map(str::to_string).collect()
    }
}

fn tests(entries: &[Entry]) -> Vec<Range<usize>> {
    let tests = entries.iter().filter(|entry| entry.is_test());
    tests.map(|entry| entry.bytes.clone()).collect()
}
