//! Tests in JavaScript and TypeScript: from a tag to the titles of tests.
//!
//! Vitest and Playwright declare tests with nested calls such as
//! `describe('login', () => { test('works', ...) })`. The code is only read,
//! never run, so it gives the place of a declaration, and a run says how many
//! cases it has and what they are called.

mod selection;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{Declaration, Selection, Suite, TestSources, Unresolved, real};
use crate::sources::javascript::{Script, language};
use crate::sources::{SourceFile, Sources};
pub use selection::surroundings;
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

/// The path of a test. A suite without a title does not show up in it.
pub fn path<'a>(suites: impl Iterator<Item = &'a String>, title: &'a String) -> Vec<String> {
    let titles = suites.chain([title]).filter(|title| !title.is_empty());
    titles.cloned().collect()
}

pub struct JsTests {
    root: PathBuf,
    manifests: Vec<PathBuf>,
    sources: Rc<Sources>,
}

impl JsTests {
    pub fn new(sources: &Rc<Sources>, project: &Path, root: &Path) -> Self {
        // the lock file of a monorepo is above its packages
        let directories = root.ancestors().take_while(|dir| dir.starts_with(project));
        let manifests = directories.flat_map(|dir| MANIFESTS.map(|name| dir.join(name)));
        Self {
            root: real(root),
            manifests: manifests.collect(),
            sources: sources.clone(),
        }
    }

    /// A file of the workspace, with its path as [`real`] gives it.
    fn read(&self, file: &Path) -> Result<(PathBuf, Rc<SourceFile>), Unresolved> {
        let file = real(file);
        if language(&file).is_none() {
            let reason = "the file is not JavaScript or TypeScript";
            return Err(Unresolved::Elsewhere(reason.to_string()));
        }
        if !file.starts_with(&self.root) {
            return Err(Unresolved::Elsewhere(format!(
                "the file is not in the workspace {}",
                self.root.display()
            )));
        }
        let source = self.sources.file(&file);
        Ok((file, source))
    }
}

fn script(file: &SourceFile) -> Result<&Script, Unresolved> {
    let script = file.script();
    script.map_err(|reason| Unresolved::Here(reason.to_string()))
}

impl TestSources for JsTests {
    // [impl:runners/fr-005#2]
    fn select(&self, file: &Path, line: usize) -> Result<Vec<Selection>, Unresolved> {
        let (path, file) = self.read(file)?;
        let selected = select(&script(&file)?.entries, line).map_err(Unresolved::Here)?;
        Ok(vec![Selection {
            suite: Suite::File(path),
            names: selected.names,
            tests: selected.tests,
            open: selected.open,
        }])
    }

    fn declaration(&self, file: &Path, line: usize) -> Result<Declaration, Unresolved> {
        let (_, file) = self.read(file)?;
        let text = file.text().unwrap_or_default();
        declaration(text, script(&file)?, line).map_err(Unresolved::Here)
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
