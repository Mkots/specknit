//! Adapters for test runners.
//!
//! An adapter has two jobs, which stay separate: [`Runner::sources`] gives
//! access to the declarations in the code, to find the tests behind a tag, and
//! [`Runner::read`] turns a report into a normalized [`TestRun`]. It decides
//! nothing about requirements: whether results are fresh and whether a tag is
//! verified is up to `verify`.
//!
//! To support another runner, implement [`Runner`], add it to [`RUNNERS`] and
//! check it with the conformance helper in `tests/common/adapter.rs`.

pub(crate) mod js_tests;
mod junit;
mod nextest;
pub(crate) mod rust_tests;
mod specknit;
mod tested;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use jiff::Timestamp;
use serde::Serialize;

use crate::error::Result;
pub use crate::sources::Sources;

pub use crate::sources::javascript::declarations::Place;
pub use nextest::Nextest;
pub use specknit::Specknit;
pub use tested::{Fingerprint, WorkingTree};

/// The runners that a project can name. The first one is the default.
pub const RUNNERS: &Registry = &[&Nextest, &Specknit];

pub type Registry = [&'static dyn Runner];

/// Where the migration from 0.1 is described.
const GUIDE: &str = "https://github.com/Mkots/specknit/blob/main/docs/migrations/0.2.md";

// [impl:reporters/fr-014#1]
/// What to do with the runner's own JSON, which 0.1 could read.
fn migration(runner: &str) -> String {
    format!(
        "specknit no longer reads the JSON of {runner} itself. Install the reporter \
         @mkots/specknit-{runner}, and use the runner `specknit`: {GUIDE}"
    )
}

/// The message for a name that is not in the registry.
pub fn unknown(runners: &Registry, name: &str) -> String {
    if ["vitest", "playwright"].contains(&name) {
        return format!("the runner `{name}` was removed. {}", migration(name));
    }
    let names = runners.iter().map(|runner| format!("`{}`", runner.name()));
    let names = names.collect::<Vec<_>>().join(", ");
    format!("unknown runner `{name}`, expected one of {names}")
}

pub fn find(runners: &Registry, name: &str) -> Option<&'static dyn Runner> {
    runners.iter().find(|runner| runner.name() == name).copied()
}

// [impl:runners/fr-010#1]
pub trait Runner: Sync {
    /// How options and `specknit.toml` call it.
    fn name(&self) -> &'static str;

    /// The directory from the root of the project where reporters write, if
    /// this runner is a format of reports that name their own workspace. They
    /// are read as a set, and paths in them start at the project.
    fn directory(&self) -> Option<&'static str> {
        None
    }

    /// How to produce a report. Shown when there is no usable one.
    fn hint(&self) -> &'static str;

    /// Why a report does not say which files were tested, and what to do.
    fn fingerprint_hint(&self) -> &'static str {
        "the report does not say which files were tested"
    }

    /// What is between the parts of a test's path when it is shown.
    fn separator(&self) -> &'static str;

    /// Prepare to find tests in the workspace at `root`, which is `project`
    /// or a directory in it. An error means that there is no such workspace.
    /// Files with tests are read from `files`.
    fn sources(
        &self,
        files: &Rc<Sources>,
        project: &Path,
        root: &Path,
    ) -> Result<Box<dyn TestSources>>;

    /// Read a report. Relative paths in it start at `root`. An error says
    /// what is wrong with the report, for example that it does not say when
    /// the run started.
    fn read(&self, report: &str, root: &Path) -> std::result::Result<TestRun, String>;
}

/// The declarations of tests in one workspace.
pub trait TestSources {
    /// The tests behind a tag, by the place of the tag.
    fn select(&self, file: &Path, line: usize) -> std::result::Result<Vec<Selection>, Unresolved>;

    /// The directory that all files of this workspace are in, as returned by
    /// [`real`]. For a file outside of it, [`select`](Self::select) gives
    /// [`Unresolved::Elsewhere`]. `None` if that is not certain.
    fn workspace(&self) -> Option<&Path> {
        None
    }

    /// What one run is about as a whole, if the reports do not say from which
    /// source they are. Several reports about it have to be of the same run.
    fn whole(&self) -> Option<&Path> {
        None
    }

    /// The source of what [`select`](Self::select) finds at a tag, for comparing
    /// it with an earlier one. An error says why it is not certain which source
    /// that is.
    fn declaration(
        &self,
        _file: &Path,
        _line: usize,
    ) -> std::result::Result<Declaration, Unresolved> {
        let reason = "the adapter of the runner does not tell the source of a test";
        Err(Unresolved::Here(reason.to_string()))
    }

    /// Files that influence a run, whether or not the trace sees them. They
    /// have to exist.
    fn inputs(&self) -> &[PathBuf];

    /// Like [`inputs`](Self::inputs), for files that a workspace need not
    /// have, such as a lock file.
    fn optional_inputs(&self) -> &[PathBuf] {
        &[]
    }

    /// Where the runner writes. Files in it are never sources.
    fn output_directory(&self) -> Option<&Path> {
        None
    }

    /// Where the runner writes its report unless it is told otherwise.
    fn default_report(&self) -> Option<PathBuf> {
        None
    }
}

/// A test, or a module or suite of tests, as it is in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Modules or suites in the file, and its own name.
    pub path: Vec<String>,
    pub first_line: usize,
    /// As written.
    pub text: String,
    /// What the text means to a compiler: without comments and white space.
    pub tokens: Vec<String>,
}

/// Why no tests were selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unresolved {
    /// The file does not belong to this workspace. Another report may know it.
    Elsewhere(String),
    /// The file belongs here, but the tag cannot be linked to a test.
    Here(String),
}

/// One run of a test runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRun {
    /// What the runner calls this run, if the report says so.
    pub id: Option<String>,
    pub started: Timestamp,
    pub cases: Vec<TestCase>,
    /// Errors that belong to no single case.
    pub errors: Vec<RunError>,
    /// Why the cases need not be all that there are. A test that only a run
    /// can count is uncertain then.
    pub partial: Option<String>,
    /// Why the run is no evidence for the project as a whole, whatever its
    /// cases say. Includes [`partial`](Self::partial).
    pub problems: Vec<String>,
    /// Set if the report says where it comes from.
    pub origin: Option<Origin>,
    /// Set if it is known which files the run tested.
    pub tested: Option<Tested>,
}

/// The fingerprint of the files that a run tested, taken when it started:
/// what Git needs to tell the content of each file that it does not ignore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tested {
    pub commit: String,
    /// Files that differed from the commit, from the root of the project, with
    /// the IDs of their content. `None` for one that was gone.
    /// Without a map, nothing differed in the whole repository.
    pub files: Option<BTreeMap<String, Option<String>>>,
}

impl TestRun {
    /// A run of everything, without errors outside of its cases.
    pub fn new(id: Option<String>, started: Timestamp, cases: Vec<TestCase>) -> Self {
        Self {
            id,
            started,
            cases,
            errors: Vec::new(),
            partial: None,
            problems: Vec::new(),
            origin: None,
            tested: None,
        }
    }
}

/// What a report says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The runner behind the report.
    pub producer: String,
    /// What was run as a whole. It can have several shards.
    pub source: String,
    /// From 1.
    pub shard: usize,
    pub shards: usize,
    /// The workspace.
    pub root: PathBuf,
}

/// An error in a hook, in a file or in the whole run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunError {
    pub message: String,
    /// Without a file, it is about all tests of the run.
    pub file: Option<PathBuf>,
    pub context: Option<String>,
    /// The suite whose hook failed, with those around it.
    pub suites: Vec<Enclosing>,
}

/// A suite around a case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enclosing {
    pub title: String,
    pub place: Option<Place>,
}

/// One execution of a test. Repetitions and projects are cases of their own,
/// but the attempts of a retried test are one case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    pub suite: Suite,
    /// Enclosing modules or suites, and the name of the test.
    pub path: Vec<String>,
    /// Where it is declared, if the report says so.
    pub place: Option<Place>,
    /// The suites with their places, if the report has them.
    pub suites: Vec<Enclosing>,
    /// The project or browser it ran in, if the report says so.
    pub context: Option<String>,
    pub status: Status,
    /// The number of the attempt that made it pass, from 1, if the report tells.
    pub passing_attempt: Option<usize>,
    /// Whether the report would tell if the test had been repeated.
    pub tells_attempts: bool,
}

/// What a test belongs to, as the runner identifies it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Suite {
    /// Such as a test binary.
    Name(String),
    /// A source file, as returned by [`real`].
    File(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Passed,
    /// Failed at first and passed when it was repeated.
    Flaky,
    Failed,
    /// Failed as the test declares. That shows a known defect and no
    /// requirement.
    ExpectedFailure,
    Skipped,
    /// Known from the source or listed by the runner, but never started.
    NotRun,
}

/// The tests one tag stands for, in one suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub suite: Suite,
    pub names: Names,
    /// Tests that the source defines there. The report can have more.
    pub tests: Vec<ExpectedTest>,
    /// Whether only a run knows how many cases there are.
    pub open: bool,
}

/// A test that has to be in the results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedTest {
    pub path: Vec<String>,
    pub names: Names,
    /// How many different names it has in the results at least.
    pub cases: usize,
}

/// Which paths in the results belong to a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Names {
    /// This test and nothing below it.
    Only(Vec<String>),
    /// A test that can have cases below its own name.
    AtOrBelow(Vec<String>),
    /// A module or suite.
    Below(Vec<String>),
    /// The test that is declared here. If its title is constant, a case with
    /// another one is not trusted to be from here.
    At(Place, Option<String>),
    /// The suite that is declared here, likewise.
    Within(Place, Option<String>),
}

impl Names {
    // [impl:reporters/fr-004#1]
    pub fn contain(&self, case: &TestCase) -> bool {
        match self {
            Names::At(place, title) => {
                let title = title.as_ref().filter(|title| !title.is_empty());
                case.place == Some(*place)
                    && title.is_none_or(|title| case.path.last() == Some(title))
            }
            Names::Within(place, title) => case.suites.iter().any(|suite| {
                suite.place == Some(*place)
                    && title.as_ref().is_none_or(|title| suite.title == *title)
            }),
            _ => self.contain_path(&case.path),
        }
    }

    /// A place is not a path, so it contains none.
    pub fn contain_path(&self, test: &[String]) -> bool {
        match self {
            Names::Only(path) => test == path,
            Names::AtOrBelow(path) => test.starts_with(path),
            Names::Below(path) => test.len() > path.len() && test.starts_with(path),
            Names::At(..) | Names::Within(..) => false,
        }
    }
}

/// Symbolic links resolved, so that paths from different programs compare.
pub fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}
