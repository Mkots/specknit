//! Running flashtrace over a project: which files are read, and what follows
//! from them. Nothing here depends on how the result is shown.

use std::path::{Path, PathBuf};

use flashtrace::analyze::analyze;
use flashtrace::defects::Problem;
use flashtrace::files::collect_files;
use flashtrace::ids::{Forward, Item};
use flashtrace::parse_code::parse_code;
use flashtrace::parse_spec::spec_parser_for;
use flashtrace::paths::extension_of;
use flashtrace::report_json::{ReportDocument, build_report_document};

use crate::error::{Error, Result};
use crate::project::Project;
use crate::sources::observe;

/// Version of the linked crate, which it does not export. The JSON report
/// carries it; a test holds it against Cargo.lock.
pub const FLASHTRACE_VERSION: &str = "0.15.1";

pub struct Analysis {
    pub files: Vec<String>,
    pub items: Vec<Item>,
    pub forwards: Vec<Forward>,
    pub problems: Vec<Problem>,
}

impl Analysis {
    /// The result as flashtrace describes it, with paths relative to `cwd`.
    pub fn document(&self, cwd: &Path) -> ReportDocument {
        build_report_document(
            &self.items,
            &self.forwards,
            &self.problems,
            cwd,
            FLASHTRACE_VERSION,
        )
    }
}

/// Every file that is traced, as an absolute path.
pub fn files(project: &Project) -> Result<Vec<PathBuf>> {
    Ok(collect(project)?.into_iter().map(PathBuf::from).collect())
}

fn collect(project: &Project) -> Result<Vec<String>> {
    let root = project.root().to_string_lossy().into_owned();
    collect_files(&[root]).map_err(|error| Error::usage(error.to_string()))
}

impl Analysis {
    /// The main flow of the flashtrace CLI, which the crate keeps private.
    pub fn new(project: &Project) -> Result<Self> {
        observe::parsed("flashtrace", project.root());
        let files = collect(project)?;
        let mut items = Vec::new();
        let mut forwards = Vec::new();
        let mut problems = Vec::new();
        for file in &files {
            let bytes = std::fs::read(file).map_err(Error::io("read", Path::new(file)))?;
            let text = String::from_utf8_lossy(&bytes);
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            let parse = spec_parser_for(&extension_of(file)).unwrap_or(parse_code);
            items.extend(parse(file, text, &mut problems, &mut forwards));
        }
        analyze(&mut items, &mut forwards, &mut problems);
        Ok(Self {
            files,
            items,
            forwards,
            problems,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reported_version_is_the_linked_one() {
        let lock = include_str!("../../Cargo.lock");
        assert!(lock.contains(&format!(
            "name = \"flashtrace\"\nversion = \"{FLASHTRACE_VERSION}\"\n"
        )));
    }
}
