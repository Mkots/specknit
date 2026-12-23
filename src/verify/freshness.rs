//! Whether results still say something about the code.

use std::path::{Path, PathBuf};

use jiff::Timestamp;

use super::source::Source;
use crate::artifacts::is_html_report;
use crate::error::{Error, Result};
use crate::project::Project;

// [impl:verify/fr-006#1]
// [impl:runners/fr-008#1]
/// A report says nothing about code that was changed after the run started.
pub fn refuse_outdated(project: &Project, sources: &[Source], traced: &[PathBuf]) -> Result<()> {
    // documents that change while the work is tracked, not what is tested
    let documents = ["specs", ".specify", ".claude"].map(|dir| project.root().join(dir));
    // the reports themselves can be among the traced files
    let is_output = |file: &Path| {
        sources.iter().any(|source| {
            let directory = source.tests.output_directory();
            file == source.results || directory.is_some_and(|dir| file.starts_with(dir))
        })
    };
    let traced: Vec<_> = traced.iter().filter(|file| !is_output(file)).collect();
    for source in sources {
        for file in traced.iter().copied().chain(source.tests.inputs()) {
            if documents.iter().any(|dir| file.starts_with(dir)) {
                continue;
            }
            // Cargo.lock need not exist
            let Ok(modified) = std::fs::metadata(file).and_then(|data| data.modified()) else {
                continue;
            };
            if Timestamp::try_from(modified).is_ok_and(|modified| modified > source.run.started)
                && !is_html_report(file)
            {
                return Err(Error::usage(format!(
                    "the test results in {} are older than {}; run the tests again",
                    source.results.display(),
                    file.display()
                )));
            }
        }
    }
    Ok(())
}
