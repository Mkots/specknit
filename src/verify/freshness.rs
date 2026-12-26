//! Whether results still say something about the code.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsStr;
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
use crate::git;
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
) -> Result<(Vec<Age>, Vec<Ran>)> {
    let current = Current::new(project);
    let checked = Checked::new(project, sources, traced);
    checked.read(&current)?;
    let (mut ages, mut rans) = (Vec::new(), Vec::new());
    for source in sources {
        let mut ran = Ran::of(source, &current);
        let age = checked.age(source, &mut ran)?;
        if let Some(reason) = age.outdated.or(age.unproven) {
            return Err(Error::usage(reason));
        }
        ages.push(Age {
            warning: age.warning,
            ..Age::default()
        });
        rans.push(ran);
    }
    Ok((ages, rans))
}

/// Documents that change while the work is tracked, not what is tested.
fn is_document(project: &Project, file: &Path) -> bool {
    let inside = file.strip_prefix(project.root());
    inside.is_ok_and(|inside| {
        ["specs", ".specify", ".claude"]
            .iter()
            .any(|dir| inside.starts_with(dir))
    })
}

/// The files that all reports of a project are held against. What does not
/// depend on a single report is found out once.
pub struct Checked<'a> {
    project: &'a Project,
    sources: &'a [Source],
    outputs: Outputs<'a>,
    /// The traced files that count.
    traced: Vec<&'a Path>,
    kinds: BTreeSet<&'a OsStr>,
    /// What became of the traced files since a run of certain content.
    states: RefCell<Vec<(Option<Tested>, States)>>,
    /// Whether Git tracks each report, or why that is not known.
    tracked: BTreeMap<PathBuf, std::result::Result<bool, String>>,
}

type States = Rc<Vec<(usize, State)>>;

/// What the runs wrote, which can be among the traced files.
struct Outputs<'a> {
    reports: HashSet<&'a Path>,
    directories: BTreeSet<&'a Path>,
}

impl Outputs<'_> {
    fn contain(&self, file: &Path) -> bool {
        self.reports.contains(file) || self.directories.iter().any(|dir| file.starts_with(dir))
    }
}

impl<'a> Checked<'a> {
    pub fn new(project: &'a Project, sources: &'a [Source], traced: &'a [PathBuf]) -> Self {
        let reports = sources.iter().flat_map(|source| &source.files);
        let directories = sources.iter().map(|source| source.tests.output_directory());
        let outputs = Outputs {
            reports: reports.map(PathBuf::as_path).collect(),
            directories: directories.flatten().collect(),
        };
        let traced = traced.iter().map(PathBuf::as_path);
        let traced = traced.filter(|file| !outputs.contain(file) && !is_document(project, file));
        let traced: Vec<&Path> = traced.collect();
        Self {
            project,
            sources,
            kinds: traced.iter().filter_map(|file| file.extension()).collect(),
            outputs,
            traced,
            states: RefCell::default(),
            tracked: git::tracked(sources.iter().flat_map(|source| &source.files)),
        }
    }

    /// Read what [`age`](Self::age) will ask for, for all sources at once.
    pub fn read(&self, current: &Current) -> Result<()> {
        let is_known = |source: &Source| {
            let tested = source.run.tested.as_ref();
            tested.is_some_and(|tested| current.commit(&tested.commit).is_some())
        };
        if !self.sources.iter().any(is_known) {
            return Ok(());
        }
        let own = self.sources.iter().flat_map(|source| {
            let inputs = source.tests.inputs().iter();
            inputs.chain(source.tests.optional_inputs())
        });
        let own: BTreeSet<&Path> = own.map(PathBuf::as_path).collect();
        let own = own
            .into_iter()
            .filter(|file| !is_document(self.project, file));
        let files = self.traced.iter().copied().chain(own);
        current.read(files.filter_map(|file| name_in(self.project, file)))
    }

    /// The traced files that are not certainly the same as in this run, by
    /// their place in the list. Runs that tested the same content share this.
    fn states(&self, ran: &Ran) -> States {
        let tested = ran.tested.as_ref().ok().map(|(tested, _)| tested);
        let known = self.states.borrow();
        if let Some((_, states)) = known.iter().find(|(other, _)| other.as_ref() == tested) {
            return states.clone();
        }
        drop(known);
        let states = self.traced.iter().enumerate();
        let states = states.filter_map(|(index, file)| {
            let state = ran.state(self.project, file, true);
            let state = state.unwrap_or(State::Inaccessible);
            (state != State::Same).then_some((index, state))
        });
        let states = Rc::new(states.collect());
        let mut known = self.states.borrow_mut();
        known.push((tested.cloned(), Rc::clone(&states)));
        states
    }

    /// The first file that is something else than when the run started.
    fn first_change(
        &self,
        source: &'a Source,
        ran: &mut Ran,
    ) -> Result<Option<(&'a Path, Changed)>> {
        for (index, state) in self.states(ran).iter() {
            let file = self.traced[*index];
            let change = match state {
                // which says why
                State::Inaccessible => ran.change(self.project, file, true)?,
                state => ran.since(state),
            };
            if let Some(change) = change.filter(|_| !is_html_report(file)) {
                return Ok(Some((file, change)));
            }
        }
        for (file, is_required) in self.own(source) {
            let change = ran.change(self.project, file, is_required)?;
            if let Some(change) = change.filter(|_| !is_html_report(file)) {
                return Ok(Some((file, change)));
            }
        }
        Ok(None)
    }

    // [impl:verify/fr-006#2]
    // [impl:runners/fr-008#2]
    /// Hold the report of `source`, which is one of all, against the files. One
    /// that Git tracks says nothing about them.
    pub fn age(&self, source: &'a Source, ran: &mut Ran) -> Result<Age> {
        let unknown = match self.refuse_tracked(source) {
            Ok(unknown) => unknown,
            Err(reason) => {
                return Ok(Age {
                    unproven: Some(reason),
                    ..Age::default()
                });
            }
        };
        let mut age = self.compared(source, ran)?;
        if let Some(unknown) = unknown {
            age.warning = Some(match age.warning {
                Some(warning) => format!("{warning}; {unknown}"),
                None => unknown,
            });
        }
        Ok(age)
    }

    // [impl:verify/fr-017#1]
    /// The error is about a report that Git tracks. If that is not known, there
    /// is a warning, or also an error if the settings demand a proof.
    fn refuse_tracked(&self, source: &Source) -> std::result::Result<Option<String>, String> {
        let files = || {
            let files = source.files.iter();
            files.filter_map(|file| Some((file, self.tracked.get(file)?)))
        };
        if let Some((file, _)) = files().find(|(_, is_tracked)| **is_tracked == Ok(true)) {
            return Err(format!(
                "{} is tracked by Git, so nothing shows that a test run wrote it; remove it with \
                 `git rm --cached`, and let Git ignore it",
                file.display()
            ));
        }
        let unknown = files().find_map(|(file, is_tracked)| {
            let reason = is_tracked.as_ref().err()?;
            let file = file.display();
            Some(format!(
                "it is not known whether Git tracks {file}: {reason}"
            ))
        });
        match unknown {
            Some(unknown) if source.require_fingerprint => Err(unknown),
            unknown => Ok(unknown),
        }
    }

    /// The age without a look at Git.
    fn compared(&self, source: &'a Source, ran: &mut Ran) -> Result<Age> {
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
        if let Some((file, change)) = self.first_change(source, ran)? {
            age.outdated = Some(change.message(&results, &file.display()));
            return Ok(age);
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
        let is_known = |kind: &OsStr| {
            let mut own = self.own(source);
            self.kinds.contains(kind) || own.any(|(file, _)| file.extension() == Some(kind))
        };
        let deleted = ran.deleted()?.into_iter().find(|file| {
            let path = self.project.root().join(file);
            let is_tested = !is_document(self.project, &path) && !self.outputs.contain(&path);
            is_tested && (path.extension().is_some_and(is_known) || can_be_traced(&path))
        });
        age.outdated = deleted.map(|file| Changed::Content.message(&results, &file));
        Ok(age)
    }

    /// What the runner of a source reads besides, and whether it has to exist.
    fn own(&self, source: &'a Source) -> impl Iterator<Item = (&'a Path, bool)> {
        let required = source.tests.inputs().iter().map(|file| (file, true));
        let optional = source.tests.optional_inputs().iter();
        let files = required.chain(optional.map(|file| (file, false)));
        let files = files.map(|(file, is_required)| (file.as_path(), is_required));
        let project = self.project;
        files.filter(move |(file, _)| !is_document(project, file))
    }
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

/// What is known about a file, whenever the run started.
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// It has the content that the run had.
    Same,
    /// It has another one.
    Content,
    /// Only its time is known, or not even that if it does not exist.
    Time {
        modified: Option<Timestamp>,
        /// Its name, if the content of the others is known.
        unseen: Option<String>,
    },
    Inaccessible,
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

    /// Whether the content of the files that it tested is known.
    pub fn is_known(&self) -> bool {
        self.tested.is_ok()
    }

    /// Prepare for questions about many files.
    pub fn read<'a>(&self, project: &Project, files: impl Iterator<Item = &'a Path>) -> Result<()> {
        if self.tested.is_err() {
            return Ok(());
        }
        let names = files.filter_map(|file| name_in(project, file));
        self.current.read(names)
    }

    /// Whether the file is something else than when the run started.
    pub fn change(
        &mut self,
        project: &Project,
        file: &Path,
        required: bool,
    ) -> Result<Option<Changed>> {
        let state = self.state(project, file, required)?;
        Ok(self.since(&state))
    }

    /// What a state means for a run that started when this one did.
    fn since(&mut self, state: &State) -> Option<Changed> {
        match state {
            State::Same | State::Inaccessible => None,
            State::Content => Some(Changed::Content),
            State::Time { modified, unseen } => {
                self.unseen.extend(unseen.clone());
                let is_newer = modified.is_some_and(|modified| modified > self.started);
                is_newer.then_some(Changed::Time)
            }
        }
    }

    // [impl:fingerprint/fr-002#1]
    // [impl:reporters/fr-013#2]
    /// Compare a file with what the run tested.
    fn state(&self, project: &Project, file: &Path, required: bool) -> Result<State> {
        let by_time = |unseen: Option<String>| -> Result<State> {
            let modified = std::fs::metadata(file).and_then(|data| data.modified());
            let modified = change_time(file, modified, required)?;
            Ok(State::Time { modified, unseen })
        };
        let Ok((tested, commit)) = &self.tested else {
            return by_time(None);
        };
        let Some(name) = name_in(project, file) else {
            return by_time(Some(file.display().to_string()));
        };
        let now = self.current.id(&name)?;
        if required && now.is_none() {
            // which says why
            by_time(None)?;
        }
        let differed = tested.files.as_ref().and_then(|files| files.get(&name));
        let then = match differed {
            Some(id) => id.as_ref(),
            None => commit.ids.get(&name),
        };
        if then.is_none() && now.is_some() && !self.current.is_visible(&name)? {
            return by_time(Some(name));
        }
        if then != now.as_ref() {
            return Ok(State::Content);
        }
        // Git knows where a link leads. What is there has a content of its own.
        if file.is_symlink()
            && let Ok(target) = file.canonicalize()
            && let Ok(root) = project.root().canonicalize()
        {
            let Ok(target) = target.strip_prefix(root) else {
                return by_time(Some(name));
            };
            return self.state(project, &project.root().join(target), required);
        }
        Ok(State::Same)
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
