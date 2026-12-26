//! What a run tested, for a runner whose report has no place for it, and the
//! content of the files that it is held against.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files;
use crate::git::{self, Change};
use crate::output::Report;
use crate::project::Project;
use crate::runners::{Fingerprint, Tested, WorkingTree};

/// Each run has a file with its ID as the name here.
const RUNS: &str = ".specknit/runs";
/// How many of them are kept.
const KEPT: usize = 20;
const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunFile {
    schema_version: u32,
    #[serde(flatten)]
    fingerprint: Fingerprint,
}

/// What `specknit fingerprint` did.
#[derive(Debug, Serialize)]
pub struct Recorded {
    pub run: String,
    pub file: String,
    pub commit: String,
    /// How many files of the project differ from the commit.
    pub changed: usize,
}

impl Report for Recorded {
    fn text(&self) -> String {
        let Self {
            run, file, commit, ..
        } = self;
        let changed = match self.changed {
            0 => String::new(),
            1 => " and 1 changed file".to_string(),
            count => format!(" and {count} changed files"),
        };
        format!("{file}: the run {run} tests the commit {commit}{changed}")
    }
}

// [impl:fingerprint/fr-004#1]
/// Write down what the run with this ID is about to test.
pub fn record(project: &Project, run: &str) -> Result<Recorded> {
    let file = file_of(project, run).ok_or_else(|| {
        Error::usage(format!(
            "bad ID of a run `{run}`, expected letters, digits, `.`, `_` and `-`"
        ))
    })?;
    let tree = git::working_tree(project)
        .map_err(|error| error.within("only Git can tell what is tested"))?;
    let recorded = Recorded {
        run: run.to_string(),
        file: project.relative(&file),
        commit: tree.commit.clone(),
        changed: tree.files.len(),
    };
    let fingerprint = if tree.is_clean {
        Fingerprint {
            commit: Some(tree.commit),
            working_tree: None,
        }
    } else {
        Fingerprint {
            commit: None,
            working_tree: Some(WorkingTree {
                commit: tree.commit,
                files: tree.files,
            }),
        }
    };
    let content = RunFile {
        schema_version: VERSION,
        fingerprint,
    };
    let text = serde_json::to_string_pretty(&content).expect("it has only strings") + "\n";
    let root = project.root();
    let dir = root.join(RUNS);
    // Refuse a bad destination before the first change.
    files::target(root, &file)?;
    // The same that the reporters write.
    let ignore = dir.with_file_name(".gitignore");
    if files::read_optional(&ignore)?.is_none() {
        files::create(root, &ignore, "*\n")?;
    }
    files::replace(root, &file, text)?;
    remove_old(root, &dir, &file)?;
    Ok(recorded)
}

/// `None` if the ID cannot be the name of a file.
fn file_of(project: &Project, run: &str) -> Option<PathBuf> {
    let is_name = run.starts_with(|c: char| c.is_ascii_alphanumeric())
        && run
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    is_name.then(|| project.root().join(RUNS).join(format!("{run}.json")))
}

/// Keep the last runs, among them the one in `new`.
fn remove_old(root: &Path, dir: &Path, new: &Path) -> Result<()> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(Error::io("read", dir))? {
        let path = entry.map_err(Error::io("read", dir))?.path();
        if path.extension().is_none_or(|extension| extension != "json") || path == *new {
            continue;
        }
        // Another process can have removed it.
        if let Ok(modified) = path.metadata().and_then(|data| data.modified()) {
            found.push((modified, path));
        }
    }
    found.sort();
    found.reverse();
    for (_, path) in found.iter().skip(KEPT - 1) {
        let _ = files::remove(root, path);
    }
    Ok(())
}

/// What was written down about a run. An error says why that cannot be used.
pub fn recorded(project: &Project, run: &str) -> std::result::Result<Option<Tested>, String> {
    let Some(file) = file_of(project, run) else {
        return Ok(None);
    };
    let refused = |reason: String| format!("{}: {reason}", project.relative(&file));
    let text = files::read_text_optional(&file).map_err(|error| error.to_string())?;
    let Some(text) = text else {
        return Ok(None);
    };
    let content: RunFile = serde_json::from_str(&text).map_err(|e| refused(e.to_string()))?;
    if content.schema_version != VERSION {
        let version = content.schema_version;
        return Err(refused(format!("it has the unknown version {version}")));
    }
    content.fingerprint.read().map_err(refused)
}

/// The files as they are now. Each is read once, however many reports are held
/// against it.
#[derive(Debug)]
pub struct Current {
    project: Project,
    head: OnceCell<Option<String>>,
    /// By path from the root of the project. `None` if there is no such file.
    ids: RefCell<BTreeMap<String, Option<String>>>,
    commits: RefCell<BTreeMap<String, Option<Rc<Commit>>>>,
    visible: OnceCell<BTreeSet<String>>,
}

/// The files of the project in a commit.
#[derive(Debug)]
pub struct Commit {
    pub ids: BTreeMap<String, String>,
    /// Those that are gone now.
    pub deleted: Vec<String>,
}

impl Current {
    pub fn new(project: &Project) -> Rc<Self> {
        Rc::new(Self {
            project: project.clone(),
            head: OnceCell::new(),
            ids: RefCell::default(),
            commits: RefCell::default(),
            visible: OnceCell::new(),
        })
    }

    /// The commit that is checked out.
    pub fn head(&self) -> Option<&str> {
        let head = self.head.get_or_init(|| git::head(&self.project).ok());
        head.as_deref()
    }

    /// `None` if this repository does not have it.
    pub fn commit(&self, id: &str) -> Option<Rc<Commit>> {
        if let Some(found) = self.commits.borrow().get(id) {
            return found.clone();
        }
        let load = || {
            let ids = git::ids_in(&self.project, id)?;
            let changed = git::changed_since(&self.project, id)?;
            let deleted = changed.into_iter();
            let deleted = deleted.filter(|(_, change)| *change == Change::Deleted);
            Ok::<_, Error>(Commit {
                ids,
                deleted: deleted.map(|(file, _)| file).collect(),
            })
        };
        let found = load().ok().map(Rc::new);
        let mut commits = self.commits.borrow_mut();
        commits.insert(id.to_string(), found.clone());
        found
    }

    /// Read these files at once, which is much faster than one by one.
    pub fn read(&self, files: impl IntoIterator<Item = String>) -> Result<()> {
        let mut ids = self.ids.borrow_mut();
        let new: BTreeSet<String> = files
            .into_iter()
            .filter(|file| !ids.contains_key(file))
            .collect();
        if !new.is_empty() {
            let new: Vec<String> = new.into_iter().collect();
            ids.extend(git::content_ids(&self.project, &new)?);
        }
        Ok(())
    }

    /// What is in a file now, or `None` if there is none.
    pub fn id(&self, file: &str) -> Result<Option<String>> {
        self.read([file.to_string()])?;
        Ok(self.ids.borrow().get(file).cloned().flatten())
    }

    /// Whether Git can tell something about a file that is there.
    pub fn is_visible(&self, file: &str) -> Result<bool> {
        if self.visible.get().is_none() {
            let _ = self.visible.set(git::visible(&self.project)?);
        }
        Ok(self.visible.get().is_some_and(|files| files.contains(file)))
    }
}
