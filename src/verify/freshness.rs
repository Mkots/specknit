//! Whether results still say something about the code.

use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use jiff::Timestamp;

use super::source::Source;
use crate::artifacts::is_html_report;
use crate::error::{Error, Result};
use crate::git;
use crate::project::Project;

// [impl:verify/fr-006#1]
// [impl:runners/fr-008#1]
/// A report says nothing about code that was changed after the run started.
/// If that cannot be found out, there is no verdict either.
pub fn refuse_outdated(project: &Project, sources: &[Source], traced: &[PathBuf]) -> Result<()> {
    for source in sources {
        if let Some(reason) = outdated(project, source, sources, traced)? {
            return Err(Error::usage(reason));
        }
    }
    Ok(())
}

/// Why the report of `source` is too old, if it is. `sources` are all reports
/// of the project, which can be among the traced files themselves.
pub fn outdated(
    project: &Project,
    source: &Source,
    sources: &[Source],
    traced: &[PathBuf],
) -> Result<Option<String>> {
    // documents that change while the work is tracked, not what is tested
    let documents = ["specs", ".specify", ".claude"].map(|dir| project.root().join(dir));
    let is_output = |file: &Path| {
        sources.iter().any(|source| {
            let directory = source.tests.output_directory();
            source.files.iter().any(|report| report == file)
                || directory.is_some_and(|dir| file.starts_with(dir))
        })
    };
    // [impl:reporters/fr-013#1]
    // A checkout gives every file a new time, but Git knows what was tested.
    let mut tested: Option<BTreeSet<String>> = None;
    let traced = traced.iter().filter(|file| !is_output(file));
    let required = traced.chain(source.tests.inputs());
    let required = required.map(|file| (file, true));
    let optional = source.tests.optional_inputs().iter();
    for (file, required) in required.chain(optional.map(|file| (file, false))) {
        if documents.iter().any(|dir| file.starts_with(dir)) {
            continue;
        }
        let modified = std::fs::metadata(file).and_then(|data| data.modified());
        let modified = change_time(file, modified, required)?;
        if modified.is_some_and(|modified| modified > source.run.started) && !is_html_report(file) {
            let commit = source
                .run
                .origin
                .as_ref()
                .and_then(|origin| origin.commit.as_ref());
            let tested = tested.get_or_insert_with(|| {
                commit.map_or_else(BTreeSet::new, |commit| git::unchanged_in(project, commit))
            });
            if tested.contains(&project.relative(file)) {
                continue;
            }
            return Ok(Some(format!(
                "the test results in {} are older than {}; run the tests again",
                source.results.display(),
                file.display()
            )));
        }
    }
    Ok(None)
}

// [impl:verify/fr-009#1]
/// When `file` was changed, from what the file system says about it. `None` if
/// it does not exist and is not `required`.
fn change_time(
    file: &Path,
    modified: io::Result<SystemTime>,
    required: bool,
) -> Result<Option<Timestamp>> {
    let modified = match modified {
        Err(error) if error.kind() == ErrorKind::NotFound && !required => return Ok(None),
        modified => modified.and_then(|modified| {
            Timestamp::try_from(modified)
                .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
        }),
    };
    modified
        .map(Some)
        .map_err(Error::io("determine the age of", file))
}

/// The file system errors that a privileged user, as in CI, cannot provoke.
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn failure(kind: ErrorKind, required: bool) -> Result<Option<Timestamp>> {
        change_time(Path::new("src/lib.rs"), Err(kind.into()), required)
    }

    #[test]
    fn only_an_optional_file_may_be_missing() {
        assert_eq!(failure(ErrorKind::NotFound, false).unwrap(), None);
        assert!(failure(ErrorKind::NotFound, true).is_err());
    }

    #[test]
    fn an_inaccessible_file_is_never_taken_for_a_missing_one() {
        for required in [true, false] {
            let error = failure(ErrorKind::PermissionDenied, required).unwrap_err();
            let message = error.to_string();
            assert!(message.contains("src/lib.rs"), "{message}");
            assert!(message.contains("permission denied"), "{message}");
        }
    }

    #[test]
    fn a_time_out_of_range_is_not_ignored() {
        // later than the year 9999
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1 << 40);
        let error = change_time(Path::new("src/lib.rs"), Ok(time), true).unwrap_err();
        assert!(error.to_string().contains("src/lib.rs"), "{error}");
    }
}
