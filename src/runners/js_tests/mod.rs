//! Tests in JavaScript and TypeScript: from a tag to the titles of tests.
//!
//! Vitest and Playwright declare tests with nested calls such as
//! `describe('login', () => { test('works', ...) })`. The code is only read,
//! never run, so it gives the place of a declaration, and a run says how many
//! cases it has and what they are called.

mod declarations;
mod selection;
pub(crate) mod syntax;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use oxc_span::SourceType;

use super::{Declaration, Selection, Suite, TestSources, Unresolved, real};
use declarations::Entry;
pub use selection::Surroundings;
use selection::{declaration, select};

pub const SEPARATOR: &str = " > ";

/// Files that change what is tested and that the trace does not read.
const MANIFESTS: [&str; 6] = [
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];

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

/// See [`selection::surroundings`].
pub fn surroundings(
    text: &str,
    language: SourceType,
    line: Option<usize>,
) -> Result<Surroundings, String> {
    selection::surroundings(text, language, &DIALECT, line)
}

/// The path of a test. A suite without a title does not show up in it.
pub fn path<'a>(suites: impl Iterator<Item = &'a String>, title: &'a String) -> Vec<String> {
    let titles = suites.chain([title]).filter(|title| !title.is_empty());
    titles.cloned().collect()
}

pub struct JsTests {
    root: PathBuf,
    manifests: Vec<PathBuf>,
    /// The file that was asked for last, because its tags come one after the
    /// other.
    last: RefCell<Option<Rc<Parsed>>>,
}

/// A file with the tests that it declares.
struct Parsed {
    /// See [`real`].
    path: PathBuf,
    text: String,
    language: SourceType,
    /// An error says why it cannot be parsed.
    entries: Result<Vec<Entry>, String>,
}

impl JsTests {
    pub fn new(project: &Path, root: &Path) -> Self {
        // the lock file of a monorepo is above its packages
        let directories = root.ancestors().take_while(|dir| dir.starts_with(project));
        let manifests = directories.flat_map(|dir| MANIFESTS.map(|name| dir.join(name)));
        Self {
            root: real(root),
            manifests: manifests.collect(),
            last: RefCell::default(),
        }
    }

    fn read(&self, file: &Path) -> Result<Rc<Parsed>, Unresolved> {
        let file = real(file);
        if let Some(last) = &*self.last.borrow()
            && last.path == file
        {
            return Ok(last.clone());
        }
        let language = language(&file).ok_or_else(|| {
            let reason = "the file is not JavaScript or TypeScript";
            Unresolved::Elsewhere(reason.to_string())
        })?;
        if !file.starts_with(&self.root) {
            return Err(Unresolved::Elsewhere(format!(
                "the file is not in the workspace {}",
                self.root.display()
            )));
        }
        let text =
            std::fs::read_to_string(&file).map_err(|error| Unresolved::Here(error.to_string()))?;
        let parsed = Rc::new(Parsed {
            entries: declarations::read(&text, language, &DIALECT),
            path: file,
            text,
            language,
        });
        *self.last.borrow_mut() = Some(parsed.clone());
        Ok(parsed)
    }
}

impl TestSources for JsTests {
    // [impl:runners/fr-005#2]
    fn select(&self, file: &Path, line: usize) -> Result<Vec<Selection>, Unresolved> {
        let file = self.read(file)?;
        let entries = file.entries.as_ref();
        let selected = entries.map_err(Clone::clone);
        let selected = selected.and_then(|entries| select(entries, line));
        let selected = selected.map_err(Unresolved::Here)?;
        Ok(vec![Selection {
            suite: Suite::File(file.path.clone()),
            names: selected.names,
            tests: selected.tests,
            open: selected.open,
        }])
    }

    fn declaration(&self, file: &Path, line: usize) -> Result<Declaration, Unresolved> {
        let file = self.read(file)?;
        let entries = file.entries.as_ref();
        let found = entries.map_err(Clone::clone);
        found
            .and_then(|entries| declaration(&file.text, file.language, entries, line))
            .map_err(Unresolved::Here)
    }

    fn workspace(&self) -> Option<&Path> {
        Some(&self.root)
    }

    fn inputs(&self) -> &[PathBuf] {
        &[]
    }

    fn optional_inputs(&self) -> &[PathBuf] {
        &self.manifests
    }
}
