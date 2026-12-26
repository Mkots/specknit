//! `specknit auto`: the record of an implementation loop, and the decisions in
//! it that are no matter of opinion.
//!
//! The skill `/specknit-auto` starts workers and reviewers and tells what came
//! of it. Here it is decided what may start, what was changed, when a task
//! counts as done and when to stop. No model is called, and Git is only read.
//!
//! `preflight` checks the feature before a run, `record` has the files of a
//! run, `snapshot` and `scope` compare the working tree, `attempts` changes the
//! state of tasks, `closing` ends the work, `resume` takes it up again, and
//! `status` computes the next step from all of it.

mod attempts;
mod closing;
mod preflight;
mod record;
mod report;
mod resume;
mod scope;
mod snapshot;
mod stale;
mod status;

use std::collections::BTreeMap;
use std::fs::File;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::config::Config;
use crate::error::{Error, Outcome as Verdict, Result};
use crate::feature;
use crate::files;
use crate::init::hash;
use crate::output::Report;
use crate::project::Project;
use crate::runners::Registry;
use crate::snapshot::Snapshot;
use crate::task_graph::{self, Plan};
use crate::trace::Requirements;

use record::{Attempt, Run, Store};

pub use attempts::{Begun, Decision, Evidence, Note};
pub use closing::{Check, FinalCheck, RoundReport};
pub use preflight::Blocker;
pub use record::{FailingTest, Limits, Reviewer};
pub use resume::{Options as ResumeOptions, Resumed, resume};
pub use scope::Inspection;
pub use status::{Status, Step};

/// What every command here needs.
pub struct Environment<'a> {
    pub project: Project,
    pub config: Config,
    pub runners: &'a Registry,
}

/// A run together with the current files.
pub struct Session<'a> {
    env: &'a Environment<'a>,
    store: Store,
    run: Run,
    plan: Plan,
    /// As it was when the session began.
    snapshot: Snapshot<'static>,
    /// Held by whoever changes the run.
    _lock: Option<File>,
}

/// The run did not start, or not again.
#[derive(Debug, Serialize)]
pub struct Blocked {
    pub ok: bool,
    pub feature: String,
    pub blockers: Vec<Blocker>,
}

/// A run that is ready for its next step, or what is in the way.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Started<T> {
    Ready(Box<T>),
    Blocked(Blocked),
}

#[derive(Debug, Clone, Default)]
pub struct StartOptions {
    pub limits: Limits,
    /// The user agreed to go on with open items.
    pub accept_checklists: bool,
    /// Give up an unfinished run.
    pub discard: bool,
}

// [impl:auto/fr-015#1]
/// `specknit auto start`: begin a run, if the feature is ready for it.
pub fn start<'a>(
    env: &'a Environment<'a>,
    feature: Option<&str>,
    options: &StartOptions,
) -> Result<Started<Status>> {
    let project = &env.project;
    let status = feature::status(project, feature)?;
    let store = Store::new(project, &status.feature);
    if !options.discard
        && let Some(run) = store.load()?
        && run.finished.is_none()
    {
        return Err(Error::usage(format!(
            "{} has an unfinished run from {}; go on with `specknit auto resume`, or give it up with \
             --discard",
            status.feature, run.started
        )));
    }
    // a missing repository is no matter for the user of the documents
    snapshot::read(project)?;
    let blockers = preflight::blockers(env, &status, options.accept_checklists)?;
    if !blockers.is_empty() {
        return Ok(Started::Blocked(Blocked::new(status.feature, blockers)));
    }
    let lock = store.lock()?;
    store.set_aside()?;
    let tree = snapshot::capture(project, &store)?;
    let plan = task_graph::load(project, Some(&status.feature))?;
    let controller = store.next_controller(0)?;
    let mut run = Run::new(status.feature, controller, options.limits, tree);
    run.tasks_text = opened(&read_tasks(project, &plan)?);
    let done = plan.tasks.iter().filter(|task| task.done);
    run.done_before = done.map(|task| task.id.clone()).collect();
    run.known_defects = closing::defects(&Snapshot::of(project))?
        .into_iter()
        .collect();
    store.save(&run)?;
    let session = Session {
        env,
        store,
        run,
        plan,
        snapshot: traced(project)?,
        _lock: Some(lock),
    };
    Ok(Started::Ready(Box::new(session.status()?)))
}

/// The project as it is now, whatever is written later.
fn traced(project: &Project) -> Result<Snapshot<'static>> {
    let snapshot = Snapshot::of(project);
    // The final checks need both.
    snapshot.analysis()?;
    snapshot.traced()?;
    Ok(snapshot)
}

impl<'a> Session<'a> {
    fn requirements(&self) -> &Requirements {
        let requirements = self.snapshot.requirements();
        requirements.expect("they were loaded when the session began")
    }

    /// Look at a run without changing it.
    pub fn open(env: &'a Environment<'a>, feature: Option<&str>) -> Result<Self> {
        let status = feature::status(&env.project, feature)?;
        let store = Store::new(&env.project, &status.feature);
        Self::load(env, store, &status.feature, None)
    }

    /// Change a run, as the controller with this number.
    pub fn control(
        env: &'a Environment<'a>,
        feature: Option<&str>,
        controller: u32,
    ) -> Result<Self> {
        let status = feature::status(&env.project, feature)?;
        let store = Store::new(&env.project, &status.feature);
        if store.load()?.is_none() {
            return Err(no_run(&status.feature));
        }
        let lock = store.lock()?;
        let session = Self::load(env, store, &status.feature, Some(lock))?;
        let current = session.run.controller;
        if controller != current {
            return Err(Error::usage(format!(
                "controller {controller} was replaced by {current}, so another session goes on \
                 with this run; stop, and change nothing more"
            )));
        }
        Ok(session)
    }

    fn load(
        env: &'a Environment<'a>,
        store: Store,
        feature: &str,
        lock: Option<File>,
    ) -> Result<Self> {
        let run = store.load()?.ok_or_else(|| no_run(feature))?;
        Ok(Self {
            env,
            store,
            run,
            plan: task_graph::load(&env.project, Some(feature))?,
            snapshot: traced(&env.project)?,
            _lock: lock,
        })
    }

    fn save(&self) -> Result<()> {
        self.store.save(&self.run)
    }

    fn reload_plan(&mut self) -> Result<()> {
        self.plan = task_graph::load(&self.env.project, Some(&self.run.feature))?;
        Ok(())
    }

    /// Whether the box of the task is checked.
    fn is_done(&self, task: &str) -> bool {
        let mut tasks = self.plan.tasks.iter();
        tasks.any(|other| other.id == task && other.done)
    }

    /// The last attempt at a task, if it was accepted and the box is checked.
    fn accepted(&self, task: &str) -> Option<&Attempt> {
        let attempt = self.run.last(task)?;
        (attempt.acceptance().is_some() && self.is_done(task)).then_some(attempt)
    }

    fn running_attempt(&self, task: &str) -> Result<&Attempt> {
        let attempt = self.run.last(task).filter(|attempt| attempt.is_running());
        attempt.ok_or_else(|| Error::usage(format!("{task} is not running")))
    }

    /// The requirements in `references`, each with a hash of its ID and text.
    fn fingerprints<'r>(
        &self,
        references: impl Iterator<Item = &'r str>,
    ) -> BTreeMap<String, String> {
        let known = references.filter_map(|key| self.requirements().find(key));
        let known = known.map(|item| {
            let text = format!("{}\n{}\n{:?}", item.id, item.statement, item.needs);
            (item.key.clone(), hash(text.as_bytes()))
        });
        known.collect()
    }

    fn changed_requirements(&self, before: &BTreeMap<String, String>) -> Vec<String> {
        let now = self.fingerprints(before.keys().map(String::as_str));
        let changed = before
            .iter()
            .filter(|(key, hash)| now.get(*key) != Some(hash));
        changed.map(|(key, _)| key.clone()).collect()
    }

    /// Check or open the box of one task, and leave everything else.
    fn set_box(&mut self, task: &str, done: bool) -> Result<()> {
        let project = &self.env.project;
        self.plan = task_graph::load(project, Some(&self.run.feature))?;
        let found = self.plan.tasks.iter().find(|other| other.id == task);
        let line = found
            .ok_or_else(|| Error::usage(format!("the task list has no {task} anymore")))?
            .line;
        let text = read_tasks(project, &self.plan)?;
        let lines = text
            .split_inclusive('\n')
            .enumerate()
            .map(|(index, content)| {
                if index + 1 == line {
                    let mark = if done { "[x]" } else { "[ ]" };
                    BOX.replace(content, format!("${{before}}{mark}${{after}}"))
                        .into_owned()
                } else {
                    content.to_string()
                }
            });
        let text: String = lines.collect();
        let path = project.root().join(&self.plan.head.tasks_file);
        files::replace(project.root(), &path, text)?;
        self.reload_plan()
    }
}

static BOX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?<before>\s*[-*]\s+)\[[ xX]\](?<after>\s+T\d+\b)")
        .expect("the pattern is a valid constant")
});

/// A task list with all boxes open, to compare everything else.
fn opened(text: &str) -> String {
    BOX.replace_all(text, "${before}[ ]${after}").into_owned()
}

fn read_tasks(project: &Project, plan: &Plan) -> Result<String> {
    let path = project.root().join(&plan.head.tasks_file);
    std::fs::read_to_string(&path).map_err(Error::io("read", &path))
}

fn no_run(feature: &str) -> Error {
    Error::usage(format!(
        "{feature} has no run; begin with `specknit auto start`"
    ))
}

/// Texts that were given on the command line must say something.
fn required(name: &str, text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::usage(format!("{name} is empty")));
    }
    Ok(text.to_string())
}

impl Blocked {
    fn new(feature: String, blockers: Vec<Blocker>) -> Self {
        Self {
            ok: false,
            feature,
            blockers,
        }
    }
}

impl<T: Report> Report for Started<T> {
    fn text(&self) -> String {
        match self {
            Self::Ready(report) => report.text(),
            Self::Blocked(blocked) => blocked.text(),
        }
    }

    fn outcome(&self) -> Verdict {
        match self {
            Self::Ready(report) => report.outcome(),
            Self::Blocked(_) => Verdict::Defects,
        }
    }
}
