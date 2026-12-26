//! Whether results still say something about the code.

use std::collections::BTreeSet;
use std::fmt::Display;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use jiff::Timestamp;

use super::fingerprint::{Commit, Current};
use super::source::Source;
use crate::artifacts::is_html_report;
use crate::error::{Error, Result};
use crate::project::Project;
use crate::runners::Tested;
use crate::trace::can_be_traced;

/// How old the results of a source are.
#[derive(Debug, Default)]
pub struct Age {
    /// Why they are about something else than what is there now.
    pub outdated: Option<String>,
    /// Why they cannot show that, although the settings demand it.
    pub unproven: Option<String>,
    /// Why only the times of the files say that they are current.
    pub warning: Option<String>,
}

/// A report says nothing about code that was changed after the run started.
/// If that cannot be found out, there is no verdict either.
pub fn refuse_outdated(
    project: &Project,
    sources: &[Source],
    traced: &[PathBuf],
) -> Result<Vec<Age>> {
    let current = Current::new(project);
    read_all(project, sources, traced, &current)?;
    let mut ages = Vec::new();
    for source in sources {
        let age = age(
            project,
            source,
            sources,
            traced,
            &mut Ran::of(source, &current),
        )?;
        if let Some(reason) = age.outdated.or(age.unproven) {
            return Err(Error::usage(reason));
        }
        ages.push(Age {
            warning: age.warning,
            ..Age::default()
        });
    }
    Ok(ages)
}

/// Read what [`age`] will ask for, for all sources at once.
pub fn read_all(
    project: &Project,
    sources: &[Source],
    traced: &[PathBuf],
    current: &Current,
) -> Result<()> {
    let is_known = |source: &Source| {
        let tested = source.run.tested.as_ref();
        tested.is_some_and(|tested| current.commit(&tested.commit).is_some())
    };
    if !sources.iter().any(is_known) {
        return Ok(());
    }
    let own = sources.iter().flat_map(|source| {
        let inputs = source.tests.inputs().iter();
        inputs.chain(source.tests.optional_inputs())
    });
    let files = traced.iter().chain(own);
    let files = files.filter(|file| !is_document(project, file));
    current.read(files.filter_map(|file| name_in(project, file)))
}

/// Documents that change while the work is tracked, not what is tested.
fn is_document(project: &Project, file: &Path) -> bool {
    ["specs", ".specify", ".claude"]
        .iter()
        .any(|dir| file.starts_with(project.root().join(dir)))
}

// [impl:verify/fr-006#2]
// [impl:runners/fr-008#2]
/// Hold the report of `source` against the files. `sources` are all reports of
/// the project, which can be among the traced files themselves.
pub fn age(
    project: &Project,
    source: &Source,
    sources: &[Source],
    traced: &[PathBuf],
    ran: &mut Ran,
) -> Result<Age> {
    let is_output = |file: &Path| {
        sources.iter().any(|source| {
            let directory = source.tests.output_directory();
            source.files.iter().any(|report| report == file)
                || directory.is_some_and(|dir| file.starts_with(dir))
        })
    };
    let is_tested = |file: &Path| !is_document(project, file) && !is_output(file);
    let traced = traced.iter().filter(|file| !is_output(file));
    let required = traced.chain(source.tests.inputs());
    let required = required.map(|file| (file, true));
    let optional = source.tests.optional_inputs().iter();
    let files = required.chain(optional.map(|file| (file, false)));
    let files: Vec<(&PathBuf, bool)> = files
        .filter(|(file, _)| !is_document(project, file))
        .collect();

    let results = source.results.display().to_string();
    let mut age = Age::default();
    let required = source.require_fingerprint;
    match ran.doubt() {
        Some(doubt) if required => {
            age.unproven = Some(format!(
                "{results} does not prove what was tested, as `verify.require_fingerprint` \
                 demands: {doubt}"
            ));
            return Ok(age);
        }
        // The rest says how to change that in detail.
        Some(doubt) => {
            let doubt = doubt.lines().next().unwrap_or_default();
            age.warning = Some(format!(
                "only the times of the files say that the results are current: {doubt}"
            ));
        }
        None => {}
    }
    // [impl:fingerprint/fr-006#1]
    if let Some(reason) = required.then(|| ran.other_commit()).flatten() {
        age.unproven = Some(format!("{results} {reason}; run the tests again"));
        return Ok(age);
    }
    for (file, is_required) in &files {
        match ran.change(project, file, *is_required)? {
            Some(_) if is_html_report(file) => {}
            Some(change) => {
                age.outdated = Some(change.message(&results, &file.display()));
                return Ok(age);
            }
            None => {}
        }
    }
    // [impl:fingerprint/fr-007#1]
    if let Some(file) = ran.unseen.first() {
        let doubt = format!("{file} is ignored by Git or outside of the project");
        if required {
            age.unproven = Some(format!("{results} does not prove what was tested: {doubt}"));
        } else {
            age.warning = Some(format!(
                "only its time says that a file is what was tested: {doubt}"
            ));
        }
    }
    // A file of a kind that is not looked at would not have counted before. It
    // can have been the last one of its kind.
    let kinds: BTreeSet<_> = files
        .iter()
        .filter_map(|(file, _)| file.extension())
        .collect();
    let deleted = ran.deleted()?.into_iter().find(|file| {
        let path = project.root().join(file);
        let is_known = path.extension().is_some_and(|kind| kinds.contains(kind));
        is_tested(&path) && (is_known || can_be_traced(&path))
    });
    age.outdated = deleted.map(|file| Changed::Content.message(&results, &file));
    Ok(age)
}

/// What became of a file after a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Changed {
    /// It has another content, or is new or gone.
    Content,
    /// It has a later time, and nothing is known about its content.
    Time,
}

impl Changed {
    pub fn message(self, results: &impl Display, file: &impl Display) -> String {
        match self {
            Self::Content => format!(
                "the test results in {results} are about another content of {file}; run the \
                 tests again"
            ),
            Self::Time => {
                format!("the test results in {results} are older than {file}; run the tests again")
            }
        }
    }
}

/// When a run was, and what it was about.
#[derive(Debug, Clone)]
pub struct Ran {
    started: Timestamp,
    tested: std::result::Result<(Tested, Rc<Commit>), String>,
    current: Rc<Current>,
    /// Files that were held against the run only by their time, although the
    /// others are known.
    unseen: BTreeSet<String>,
}

impl Ran {
    pub fn of(source: &Source, current: &Rc<Current>) -> Self {
        // [impl:fingerprint/fr-005#1]
        let tested = match &source.run.tested {
            None => Err(source.runner.fingerprint_hint().to_string()),
            Some(tested) => match current.commit(&tested.commit) {
                Some(commit) => Ok((tested.clone(), commit)),
                None => Err(format!(
                    "the commit {} is not in this repository, so its files are unknown; fetch \
                     it, or run the tests again",
                    tested.commit
                )),
            },
        };
        Self {
            started: source.run.started,
            tested,
            current: current.clone(),
            unseen: BTreeSet::new(),
        }
    }

    /// Why nothing but the times is known.
    fn doubt(&self) -> Option<&str> {
        self.tested.as_ref().err().map(String::as_str)
    }

    /// What the run tested, if something else is checked out.
    fn other_commit(&self) -> Option<String> {
        let (tested, _) = self.tested.as_ref().ok()?;
        let head = self.current.head().unwrap_or("nothing");
        let differs = head != tested.commit;
        let commit = &tested.commit;
        differs.then(|| format!("is about the commit {commit}, and {head} is checked out"))
    }

    /// Prepare for questions about many files.
    pub fn read<'a>(&self, project: &Project, files: impl Iterator<Item = &'a Path>) -> Result<()> {
        if self.tested.is_err() {
            return Ok(());
        }
        let names = files.filter_map(|file| name_in(project, file));
        self.current.read(names)
    }

    // [impl:fingerprint/fr-002#1]
    // [impl:reporters/fr-013#2]
    /// Whether the file is something else than when the run started.
    pub fn change(
        &mut self,
        project: &Project,
        file: &Path,
        required: bool,
    ) -> Result<Option<Changed>> {
        let by_time = || -> Result<Option<Changed>> {
            let modified = std::fs::metadata(file).and_then(|data| data.modified());
            let modified = change_time(file, modified, required)?;
            let is_newer = modified.is_some_and(|modified| modified > self.started);
            Ok(is_newer.then_some(Changed::Time))
        };
        let Ok((tested, commit)) = &self.tested else {
            return by_time();
        };
        let Some(name) = name_in(project, file) else {
            self.unseen.insert(file.display().to_string());
            return by_time();
        };
        let now = self.current.id(&name)?;
        if required && now.is_none() {
            // which says why
            by_time()?;
        }
        let differed = tested.files.as_ref().and_then(|files| files.get(&name));
        let then = match differed {
            Some(id) => id.as_ref(),
            None => commit.ids.get(&name),
        };
        if then.is_none() && now.is_some() && !self.current.is_visible(&name)? {
            self.unseen.insert(name);
            return by_time();
        }
        if then != now.as_ref() {
            return Ok(Some(Changed::Content));
        }
        // Git knows where a link leads. What is there has a content of its own.
        if file.is_symlink()
            && let Ok(target) = file.canonicalize()
            && let Ok(root) = project.root().canonicalize()
        {
            let Ok(target) = target.strip_prefix(root) else {
                self.unseen.insert(name);
                return by_time();
            };
            return self.change(project, &project.root().join(target), required);
        }
        Ok(None)
    }

    /// Files that the run had and that are gone.
    fn deleted(&self) -> Result<Vec<String>> {
        let Ok((tested, commit)) = &self.tested else {
            return Ok(Vec::new());
        };
        let differed = tested.files.iter().flatten();
        let was_there = |file: &String| {
            let files = tested.files.as_ref();
            files.is_none_or(|files| files.get(file).is_none_or(Option::is_some))
        };
        let of_commit = commit.deleted.iter().filter(|file| was_there(file));
        let mut deleted: Vec<String> = of_commit.cloned().collect();
        for (file, id) in differed {
            if id.is_some() && self.current.id(file)?.is_none() {
                deleted.push(file.clone());
            }
        }
        Ok(deleted)
    }
}

/// Its path from the root of the project, also if one of both goes through a
/// link. `None` if it is not in the project.
fn name_in(project: &Project, file: &Path) -> Option<String> {
    if file.starts_with(project.root()) {
        return Some(project.relative(file));
    }
    let root = project.root().canonicalize().ok()?;
    let inside = file.strip_prefix(root).ok()?;
    Some(project.relative(&project.root().join(inside)))
}

// [impl:verify/fr-009#2]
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
