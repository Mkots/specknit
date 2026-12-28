//! Going on with a run in a new session.

use serde::Serialize;

use super::record::{Limits, Outcome, Run, Store};
use super::status::Status;
use super::{Blocked, Environment, Session, Started, opened, preflight, read_tasks, snapshot};
use crate::error::{Error, Outcome as Verdict, Result};
use crate::feature;
use crate::output::Report;

/// What the user decided since the run stopped.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub parallel: Option<usize>,
    pub attempts: Option<usize>,
    pub rounds: Option<usize>,
    pub accept_checklists: bool,
    /// Tasks that may be tried again although they are set aside.
    pub retry: Vec<String>,
    /// Tasks that the user finished.
    pub confirm: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Resumed {
    /// Attempts that were running when the session ended.
    pub interrupted: Vec<String>,
    /// Accepted tasks whose box was not checked yet.
    pub marked: Vec<String>,
    /// Files that changed since the last attempt at an open task ended.
    pub edited_since: Vec<String>,
    /// Changes since the start that no task explains.
    pub unexplained: Vec<String>,
    #[serde(flatten)]
    pub status: Status,
}

// [impl:auto/fr-008#1]
/// `specknit auto resume`: become the controller of a run.
pub fn resume<'a>(
    env: &'a Environment<'a>,
    feature: Option<&str>,
    options: &Options,
) -> Result<Started<Resumed>> {
    let status = feature::status(&env.project, feature)?;
    let store = Store::new(&env.project, &status.feature);
    if store.load()?.is_none() {
        return Err(super::no_run(&status.feature));
    }
    let lock = store.lock()?;
    let blockers = preflight::blockers(env, &status, options.accept_checklists)?;
    if !blockers.is_empty() {
        return Ok(Started::Blocked(Blocked::new(status.feature, blockers)));
    }
    let mut session = Session::load(env, store, &status.feature, Some(lock))?;
    for id in options.retry.iter().chain(&options.confirm) {
        if !session.plan.tasks().iter().any(|task| task.id == *id) {
            return Err(Error::usage(format!("the task list has no {id}")));
        }
    }
    if let Some(id) = options.confirm.iter().find(|id| !session.is_done(id)) {
        return Err(Error::usage(format!(
            "the box of {id} is open; check it to confirm the task"
        )));
    }

    let controller = session.store.next_controller(session.run.controller)?;
    let clock = session.run.tick();
    let run = &mut session.run;
    run.controller = controller;
    run.resumed = clock;
    run.limits = Limits {
        parallel: options.parallel.unwrap_or(run.limits.parallel),
        attempts: options.attempts.unwrap_or(run.limits.attempts),
        rounds: options.rounds.unwrap_or(run.limits.rounds),
    };
    run.retries
        .extend(options.retry.iter().map(|id| (id.clone(), clock)));
    run.done_before.extend(options.confirm.iter().cloned());
    run.tasks_text = opened(&read_tasks(&env.project, &session.plan)?);
    session.save()?;

    let running = session.run.running().map(|attempt| attempt.task.clone());
    let interrupted: Vec<String> = running.collect();
    for task in &interrupted {
        let files = session.inspect(task, false)?.files();
        session.end(task, files, Outcome::Interrupted)?;
    }
    let marked = unmarked(&session.run);
    for task in &marked {
        session.mark(task)?;
    }
    let (edited_since, unexplained) = session.unattributed()?;
    Ok(Started::Ready(Box::new(Resumed {
        interrupted,
        marked,
        edited_since,
        unexplained,
        status: session.status()?,
    })))
}

/// Tasks whose acceptance was cut off before the box was checked.
fn unmarked(run: &Run) -> Vec<String> {
    let last = |id: &str| run.last(id).and_then(|attempt| attempt.acceptance());
    let tasks = run.attempts.iter().map(|attempt| attempt.task.clone());
    let mut tasks: Vec<String> = tasks
        .filter(|id| last(id).is_some_and(|acceptance| !acceptance.marked))
        .collect();
    tasks.dedup();
    tasks
}

impl Session<'_> {
    /// Files that somebody edited after an attempt had failed, and changes that
    /// belong to no attempt.
    fn unattributed(&self) -> Result<(Vec<String>, Vec<String>)> {
        let mut edited = Vec::new();
        let mut unexplained = Vec::new();
        for changed in snapshot::changes(&self.env.project, &self.run.tree)? {
            if changed.path == self.plan.head.tasks_file {
                continue;
            }
            let ends = self.run.attempts.iter().filter_map(|a| a.end.as_ref());
            let mut known = ends
                .filter_map(|end| end.files.get(&changed.path))
                .peekable();
            if known.peek().is_none() {
                unexplained.push(changed.path);
            } else if !known.any(|hash| *hash == changed.hash) {
                edited.push(changed.path);
            }
        }
        Ok((edited, unexplained))
    }
}

impl Report for Resumed {
    fn text(&self) -> String {
        let mut lines = vec!["The run goes on".to_string()];
        for (title, entries) in [
            ("Interrupted", &self.interrupted),
            ("Accepted before, and checked now", &self.marked),
            ("Edited since the last attempt", &self.edited_since),
            (
                "Changed since the start, and explained by no task",
                &self.unexplained,
            ),
        ] {
            super::report::block(&mut lines, title, entries);
        }
        lines.extend([String::new(), self.status.text()]);
        lines.join("\n")
    }

    fn outcome(&self) -> Verdict {
        self.status.outcome()
    }
}
