//! Tests in JavaScript and TypeScript: from a tag to the titles of tests.
//!
//! Vitest and Playwright declare tests with nested calls such as
//! `describe('login', () => { test('works', ...) })`. The code is only read,
//! never run, so a title has to be a constant, and the call has to be reached
//! exactly once. Everything else is reported and not guessed.

mod declarations;
mod literal;
mod selection;

use std::path::{Path, PathBuf};

use super::{ExpectedTest, Names, Selection, Suite, TestSources, Unresolved, real};
use selection::select;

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
    manifests: Vec<PathBuf>,
}

impl JsTests {
    pub fn new(dialect: &'static Dialect, project: &Path, root: &Path) -> Self {
        // the lock file of a monorepo is above its packages
        let directories = root.ancestors().take_while(|dir| dir.starts_with(project));
        let manifests = directories.flat_map(|dir| MANIFESTS.map(|name| dir.join(name)));
        Self {
            dialect,
            root: real(root),
            manifests: manifests.collect(),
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
        &[]
    }

    fn optional_inputs(&self) -> &[PathBuf] {
        &self.manifests
    }
}
