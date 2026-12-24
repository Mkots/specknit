//! Tests in JavaScript and TypeScript: from a tag to the titles of tests.
//!
//! Vitest and Playwright declare tests with nested calls such as
//! `describe('login', () => { test('works', ...) })`. The code is only read,
//! never run, so it gives the place of a declaration, and a run says how many
//! cases it has and what they are called.

pub(crate) mod declarations;
pub(crate) mod literal;
mod selection;

use std::path::{Path, PathBuf};

use super::{Declaration, Selection, Suite, TestSources, Unresolved, real};
pub use selection::Surroundings;
use selection::{declaration, select};
use tree_sitter::Language;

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

/// The grammar for a file, or `None` if it is not JavaScript or TypeScript.
pub fn language(file: &Path) -> Option<Language> {
    let extension = file.extension()?.to_string_lossy();
    let is = |extensions: &[&str]| extensions.contains(&extension.as_ref());
    if is(&TYPESCRIPT) {
        Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
    } else if is(&TSX) {
        Some(tree_sitter_typescript::LANGUAGE_TSX.into())
    } else {
        None
    }
}

/// See [`selection::surroundings`].
pub fn surroundings(
    text: &str,
    language: &Language,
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
}

impl JsTests {
    pub fn new(project: &Path, root: &Path) -> Self {
        // the lock file of a monorepo is above its packages
        let directories = root.ancestors().take_while(|dir| dir.starts_with(project));
        let manifests = directories.flat_map(|dir| MANIFESTS.map(|name| dir.join(name)));
        Self {
            root: real(root),
            manifests: manifests.collect(),
        }
    }

    /// The real path of a file of this workspace, its grammar and its text.
    fn read(&self, file: &Path) -> Result<(PathBuf, Language, String), Unresolved> {
        let file = real(file);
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
        Ok((file, language, text))
    }
}

impl TestSources for JsTests {
    // [impl:runners/fr-005#2]
    fn select(&self, file: &Path, line: usize) -> Result<Vec<Selection>, Unresolved> {
        let (file, language, text) = self.read(file)?;
        let selected = select(&text, &language, &DIALECT, line).map_err(Unresolved::Here)?;
        Ok(vec![Selection {
            suite: Suite::File(file),
            names: selected.names,
            tests: selected.tests,
            open: selected.open,
        }])
    }

    fn declaration(&self, file: &Path, line: usize) -> Result<Declaration, Unresolved> {
        let (_, language, text) = self.read(file)?;
        declaration(&text, &language, &DIALECT, line).map_err(Unresolved::Here)
    }

    fn inputs(&self) -> &[PathBuf] {
        &[]
    }

    fn optional_inputs(&self) -> &[PathBuf] {
        &self.manifests
    }
}
