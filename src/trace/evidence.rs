//! What the trace offers to `specknit verify`: the tags of tests and the files
//! that were read, whatever `specknit trace` would print.

use std::path::{Path, PathBuf};

use flashtrace::report_json::ReportDocument;
use serde::Serialize;

use super::analysis::Analysis;
use super::shown;
use crate::project::Project;

/// What `specknit verify` holds against the results of a test run.
pub struct Evidence {
    pub test_tags: Vec<TestTag>,
    /// Every file that was traced.
    pub files: Vec<PathBuf>,
    /// Defective items and problems of the project.
    pub defects: usize,
}

/// A tag of the kind `test` in code.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct TestTag {
    pub id: String,
    /// From the root of the project, or from the working directory in a report
    /// for the user.
    pub file: String,
    pub line: usize,
    /// The requirements and design items that need this test.
    pub wanted_by: Vec<String>,
}

impl TestTag {
    /// The same for someone in `cwd`, if this one starts at the root of the
    /// project.
    pub fn seen_from(&self, cwd: &Path, project: &Project) -> Self {
        Self {
            file: shown(cwd, &project.root().join(&self.file)),
            ..self.clone()
        }
    }
}

impl Evidence {
    pub fn new(traced: &Analysis, project: &Project) -> Self {
        of(traced, &traced.document(project.root()))
    }
}

pub(super) fn of(traced: &Analysis, document: &ReportDocument) -> Evidence {
    let test_tags = document
        .items
        .iter()
        .filter(|item| item.origin == "code" && item.id.starts_with("test:"))
        .map(|item| TestTag {
            id: item.id.clone(),
            file: item.location.file.clone(),
            line: item.location.line,
            wanted_by: item.wanted_by.iter().map(|by| by.id.clone()).collect(),
        })
        .collect();
    Evidence {
        test_tags,
        files: traced.files.iter().map(PathBuf::from).collect(),
        defects: document.summary.defective_items + document.summary.problems,
    }
}
