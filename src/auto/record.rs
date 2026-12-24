//! The files of a run: `.specify/auto/<feature>/record.json`, and copies of
//! files next to it. Git ignores the directory, because it is about one working
//! tree and can hold uncommitted text.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files;
use crate::output::to_json;
use crate::project::Project;

/// Raised when an older specknit could not read the record anymore.
const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub version: u32,
    pub feature: String,
    /// The number of the only session that may change the run.
    pub controller: u32,
    pub started: String,
    pub limits: Limits,
    /// Counts what happened, to tell what came first.
    pub clock: u32,
    /// The working tree at the start.
    pub tree: Tree,
    /// Files with changes of the user, which no task may undo.
    pub user_files: BTreeSet<String>,
    /// Tasks that were done before the start, or that the user confirmed.
    pub done_before: BTreeSet<String>,
    /// `tasks.md` with all boxes open, as it was last agreed on.
    pub tasks_text: String,
    /// Defects of the trace at the start, without line numbers.
    pub known_defects: BTreeSet<String>,
    pub attempts: Vec<Attempt>,
    pub rounds: Vec<Round>,
    /// When the user allowed a further try at a task.
    pub retries: BTreeMap<String, u32>,
    /// When the last resumption was.
    pub resumed: u32,
    /// When a final check failed, and why.
    pub failed_checks: Vec<FailedCheck>,
    pub finished: Option<Finished>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Tasks at a time.
    pub parallel: usize,
    /// Failed attempts for each task.
    pub attempts: usize,
    /// Rounds of convergence, and failed final checks.
    pub rounds: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            parallel: 3,
            attempts: 3,
            rounds: 3,
        }
    }
}

/// The content of the project's files, as the difference to a commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    pub commit: String,
    /// Files that differ, with the hash of their content, or `None` if they were
    /// deleted.
    pub files: Files,
}

/// Paths with the hash of the content, or `None` for a file that is gone.
pub type Files = BTreeMap<String, Option<String>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attempt {
    pub task: String,
    /// The text of the task at that time.
    pub text: String,
    /// From 1 for each task.
    pub number: usize,
    pub began: u32,
    pub began_at: String,
    /// When the first attempt since the last acceptance began. `tree` is from
    /// that time.
    pub since: u32,
    pub tree: Tree,
    /// The files that the task names. Without any, nobody knows the scope.
    pub scope: Vec<String>,
    pub widened: Vec<Widened>,
    /// The requirements that the task names, with a hash of ID and text.
    pub requirements: BTreeMap<String, String>,
    pub end: Option<End>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Widened {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct End {
    pub at: String,
    pub clock: u32,
    /// What the task had changed by then.
    pub files: Files,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum Outcome {
    Accepted(Acceptance),
    Failed {
        reason: String,
        evidence: String,
        /// The files were the same after the attempt before.
        no_progress: bool,
    },
    /// The session ended. This does not count as a failure.
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Acceptance {
    pub checks: Vec<String>,
    pub failing_test: FailingTest,
    pub review: String,
    pub reviewer: Reviewer,
    /// Whether the box in `tasks.md` was checked as well.
    pub marked: bool,
    /// Why the task was opened again.
    pub reopened: Option<String>,
}

/// Whether a test failed before the change.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FailingTest {
    /// Which one, and how.
    Seen(String),
    /// Why there is none.
    None(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Reviewer {
    /// Another agent with a fresh context.
    Independent,
    /// The controller or the author of the change.
    SameSession,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Round {
    pub at: String,
    pub clock: u32,
    /// The tasks that were appended.
    pub added: Vec<String>,
    /// What only the user can answer.
    pub questions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedCheck {
    pub clock: u32,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finished {
    pub at: String,
    /// The working tree that was checked.
    pub tree: Tree,
    pub tests: Vec<String>,
    /// Defects of other features from before the start.
    pub known_defects: Vec<String>,
}

impl Attempt {
    pub fn is_running(&self) -> bool {
        self.end.is_none()
    }

    /// Set if it was accepted and not opened again since.
    pub fn acceptance(&self) -> Option<&Acceptance> {
        match &self.end.as_ref()?.outcome {
            Outcome::Accepted(acceptance) if acceptance.reopened.is_none() => Some(acceptance),
            _ => None,
        }
    }

    /// All files that it may change.
    pub fn scope(&self) -> impl Iterator<Item = &str> {
        let widened = self.widened.iter().map(|widened| widened.path.as_str());
        self.scope.iter().map(String::as_str).chain(widened)
    }
}

impl Run {
    pub fn new(feature: String, controller: u32, limits: Limits, tree: Tree) -> Self {
        Self {
            version: VERSION,
            feature,
            controller,
            started: now(),
            limits,
            clock: 0,
            user_files: tree.files.keys().cloned().collect(),
            tree,
            done_before: BTreeSet::new(),
            tasks_text: String::new(),
            known_defects: BTreeSet::new(),
            attempts: Vec::new(),
            rounds: Vec::new(),
            retries: BTreeMap::new(),
            resumed: 0,
            failed_checks: Vec::new(),
            finished: None,
        }
    }

    pub fn tick(&mut self) -> u32 {
        self.clock += 1;
        self.clock
    }

    pub fn running(&self) -> impl Iterator<Item = &Attempt> {
        self.attempts.iter().filter(|attempt| attempt.is_running())
    }

    /// The last attempt at a task.
    pub fn last(&self, task: &str) -> Option<&Attempt> {
        self.attempts
            .iter()
            .rev()
            .find(|attempt| attempt.task == task)
    }

    pub fn last_mut(&mut self, task: &str) -> Option<&mut Attempt> {
        self.attempts
            .iter_mut()
            .rev()
            .find(|attempt| attempt.task == task)
    }
}

pub fn now() -> String {
    jiff::Timestamp::now().strftime("%FT%TZ").to_string()
}

/// Where the runs of a feature are.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
    auto: PathBuf,
    dir: PathBuf,
}

impl Store {
    pub fn new(project: &Project, feature: &str) -> Self {
        let auto = project.specify_dir().join("auto");
        Self {
            root: project.root().to_path_buf(),
            dir: auto.join(feature),
            auto,
        }
    }

    fn record(&self) -> PathBuf {
        self.dir.join("record.json")
    }

    // [impl:auto/fr-002#1]
    /// Wait for other commands that change this run. Released on drop.
    pub fn lock(&self) -> Result<File> {
        // before anything else, so that Git never sees the rest
        let ignore = self.auto.join(".gitignore");
        if files::read_optional(&ignore)?.is_none() {
            files::replace(&self.root, &ignore, "*\n")?;
        }
        let path = self.dir.join("lock");
        files::create(&self.root, &path, "")?;
        let path = files::target(&self.root, &path)?;
        let file = File::options().write(true).open(&path);
        let file = file.map_err(Error::io("open", &path))?;
        file.lock().map_err(Error::io("lock", &path))?;
        Ok(file)
    }

    pub fn load(&self) -> Result<Option<Run>> {
        let path = self.record();
        let Some(text) = files::read_text_optional(&path)? else {
            return Ok(None);
        };
        let unreadable = |reason: String| {
            Error::usage(format!(
                "{}: {reason}; `specknit auto start --discard` begins a new run",
                path.display()
            ))
        };
        let run: Run = serde_json::from_str(&text).map_err(|e| unreadable(e.to_string()))?;
        if run.version != VERSION {
            return Err(unreadable(format!(
                "it has the version {}, and this specknit reads {VERSION}",
                run.version
            )));
        }
        Ok(Some(run))
    }

    pub fn save(&self, run: &Run) -> Result<()> {
        files::replace(&self.root, &self.record(), to_json(run)? + "\n")
    }

    /// A number that no session of this feature had, also in runs that were given
    /// up. `known` is the last one in the record.
    pub fn next_controller(&self, known: u32) -> Result<u32> {
        let path = self.dir.join("controller");
        let text = files::read_text_optional(&path)?.unwrap_or_default();
        let next = text.trim().parse().unwrap_or(0).max(known) + 1;
        files::replace(&self.root, &path, format!("{next}\n"))?;
        Ok(next)
    }

    /// Keep the record of the last run under another name, without its copies.
    pub fn set_aside(&self) -> Result<()> {
        if let Some(text) = files::read_optional(&self.record())? {
            files::replace(&self.root, &self.dir.join("previous.json"), text)?;
        }
        let copies = files::inside(&self.root, &self.dir.join("files"))?;
        match std::fs::remove_dir_all(&copies) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(Error::io("remove", &copies)(error))
            }
            _ => Ok(()),
        }
    }

    /// Keep a copy of a content.
    pub fn keep(&self, hash: &str, content: &[u8]) -> Result<()> {
        let path = self.dir.join("files").join(hash);
        if path.is_file() {
            return Ok(());
        }
        files::replace(&self.root, &path, content)
    }

    pub fn content(&self, hash: &str) -> Result<Vec<u8>> {
        let path = self.dir.join("files").join(hash);
        std::fs::read(&path).map_err(Error::io("read", &path))
    }
}
