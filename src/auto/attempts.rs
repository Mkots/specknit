//! Tasks begin, and end with an acceptance or a failure.

use serde::Serialize;

use super::record::{
    Acceptance, Attempt, End, FailingTest, Files, Outcome, Reviewer, Widened, now,
};
use super::scope::{is_permission, is_rule};
use super::status::Step;
use super::{Inspection, Session, required, snapshot};
use crate::error::{Error, Outcome as Verdict, Result};
use crate::files;
use crate::output::Report;
use crate::task_graph::{overlap, parts};

/// What the controller has to show for an acceptance.
#[derive(Debug, Clone)]
pub struct Evidence {
    /// Each with its result.
    pub checks: Vec<String>,
    pub failing_test: FailingTest,
    pub review: String,
    pub reviewer: Reviewer,
}

/// The tasks that a worker can start with.
#[derive(Debug, Serialize)]
pub struct Begun {
    pub tasks: Vec<BegunTask>,
}

#[derive(Debug, Serialize)]
pub struct BegunTask {
    pub task: String,
    pub attempt: usize,
    pub text: String,
    /// What the worker may change. Empty if the task names no file.
    pub scope: Vec<String>,
    /// Requirements with their current revision.
    pub requirements: Vec<String>,
    /// Files in the scope with changes of the user, which have to stay.
    pub user_files: Vec<String>,
    /// The failures since the last acceptance.
    pub earlier: Vec<Failure>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub attempt: usize,
    pub reason: String,
    pub evidence: String,
}

/// Whether a task was accepted.
#[derive(Debug, Serialize)]
pub struct Decision {
    pub ok: bool,
    pub task: String,
    pub problems: Vec<String>,
    pub inspection: Inspection,
}

/// A change of the record that needs no more than a sentence.
#[derive(Debug, Serialize)]
pub struct Note {
    pub message: String,
}

impl Session<'_> {
    /// `specknit auto begin`: start an attempt at each of the tasks.
    pub fn begin(&mut self, tasks: &[String]) -> Result<Begun> {
        let status = self.status()?;
        let mut offered = Vec::new();
        for (index, id) in tasks.iter().enumerate() {
            if tasks[..index].contains(id) {
                return Err(Error::usage(format!("{id} is named twice")));
            }
            let found = status.offered.iter().find(|task| task.id == *id);
            offered.push(found.ok_or_else(|| {
                let why = status.why_not(id);
                Error::usage(format!("{id} cannot start now: {why}"))
            })?);
        }
        let clock = self.run.tick();
        let mut fresh = None;
        for task in offered {
            let id = &task.id;
            let last = self.run.last(id);
            // a task that was accepted once begins anew
            let unfinished = last.filter(|last| match &last.end {
                Some(end) => !matches!(end.outcome, Outcome::Accepted(_)),
                None => false,
            });
            let (since, tree) = match (unfinished, &fresh) {
                (Some(last), _) => (last.since, last.tree.clone()),
                (None, Some(tree)) => (clock, Clone::clone(tree)),
                (None, None) => {
                    let tree = snapshot::capture(&self.env.project, &self.store)?;
                    (clock, fresh.insert(tree).clone())
                }
            };
            let widened = unfinished.map_or(Vec::new(), |last| last.widened.clone());
            let attempt = Attempt {
                task: id.clone(),
                text: task.text.clone(),
                number: last.map_or(1, |last| last.number + 1),
                began: clock,
                began_at: now(),
                since,
                tree,
                scope: [&task.files[..], &task.possible_files].concat(),
                widened,
                requirements: self.fingerprints(task.requirements.iter().map(|r| r.key.as_str())),
                end: None,
            };
            self.run.attempts.push(attempt);
        }
        self.run.finished = None;
        self.save()?;
        let begun = tasks.iter().map(|id| self.begun(id));
        Ok(Begun {
            tasks: begun.collect::<Result<_>>()?,
        })
    }

    fn begun(&self, id: &str) -> Result<BegunTask> {
        let attempt = self.running_attempt(id)?;
        let keys = attempt.requirements.keys();
        let current = keys.filter_map(|key| self.requirements().find(key));
        let in_scope = |path: &&String| attempt.scope().any(|entry| overlap(entry, path));
        let user_files = self.run.user_files.iter();
        Ok(BegunTask {
            task: id.to_string(),
            attempt: attempt.number,
            text: attempt.text.clone(),
            scope: attempt.scope().map(str::to_string).collect(),
            requirements: current.map(|item| item.id.clone()).collect(),
            user_files: user_files.filter(in_scope).cloned().collect(),
            earlier: self.failures(id),
        })
    }

    /// The attempts at a task since its last acceptance.
    fn series(&self, task: &str) -> Vec<&Attempt> {
        let attempts = self.run.attempts.iter().rev();
        let own = attempts.filter(|attempt| attempt.task == task);
        let open = own.take_while(|attempt| {
            let end = attempt.end.as_ref();
            !end.is_some_and(|end| matches!(end.outcome, Outcome::Accepted(_)))
        });
        let mut series: Vec<_> = open.collect();
        series.reverse();
        series
    }

    pub(super) fn failures(&self, task: &str) -> Vec<Failure> {
        let series = self.series(task).into_iter();
        let failures = series.filter_map(|attempt| match &attempt.end.as_ref()?.outcome {
            Outcome::Failed {
                reason, evidence, ..
            } => Some(Failure {
                attempt: attempt.number,
                reason: reason.clone(),
                evidence: evidence.clone(),
            }),
            _ => None,
        });
        failures.collect()
    }

    // [impl:auto/fr-007#1]
    /// Why there is no further attempt at a task, if so.
    pub(super) fn set_aside(&self, task: &str) -> Option<String> {
        let allowed = self.run.retries.get(task).copied().unwrap_or_default();
        let mut failures = 0;
        for attempt in self.series(task) {
            let Some(end) = attempt.end.as_ref().filter(|end| end.clock > allowed) else {
                continue;
            };
            if let Outcome::Failed { no_progress, .. } = &end.outcome {
                failures += 1;
                if *no_progress {
                    let number = attempt.number;
                    return Some(format!(
                        "attempt {number} left the files as the one before, so another one would \
                         not help"
                    ));
                }
            }
        }
        let limit = self.run.limits.attempts;
        (failures >= limit).then(|| format!("{failures} attempts failed, and the limit is {limit}"))
    }

    // [impl:auto/fr-006#1]
    /// `specknit auto pass`: accept a task and check its box, unless something
    /// that can be computed speaks against it.
    pub fn pass(&mut self, task: &str, evidence: Evidence) -> Result<Decision> {
        let checks = evidence
            .checks
            .iter()
            .map(|check| required("--check", check));
        let checks = checks.collect::<Result<Vec<_>>>()?;
        let review = required("--review", &evidence.review)?;
        let failing_test = match &evidence.failing_test {
            FailingTest::Seen(text) => FailingTest::Seen(required("--failing-test", text)?),
            FailingTest::None(text) => FailingTest::None(required("--no-failing-test", text)?),
        };
        let inspection = self.inspect(task, false)?;
        let mut problems = inspection.problems();
        problems.extend(self.plan_problems()?);
        let text = &self.running_attempt(task)?.text;
        let is_same = |other: &crate::context::Task| other.id == task && other.text == *text;
        if !self.plan.tasks().iter().any(is_same) {
            problems.push(format!(
                "the text of {task} changed since the attempt began"
            ));
        }
        if !problems.is_empty() {
            return Ok(Decision {
                ok: false,
                task: task.to_string(),
                problems,
                inspection,
            });
        }
        let acceptance = Acceptance {
            checks,
            failing_test,
            review,
            reviewer: evidence.reviewer,
            marked: false,
            reopened: None,
        };
        let mut files = inspection.files();
        // a second look covers what was accepted before, changed or not
        for path in self.accepted_files(task) {
            let hash = snapshot::hash_of(&self.env.project, &path)?;
            files.insert(path, hash);
        }
        self.end(task, files, Outcome::Accepted(acceptance))?;
        // an interruption from here on is completed by `resume`
        self.mark(task)?;
        Ok(Decision {
            ok: true,
            task: task.to_string(),
            problems,
            inspection,
        })
    }

    /// The files of the last acceptance of a task, even if it was opened again.
    fn accepted_files(&self, task: &str) -> Vec<String> {
        let attempts = self.run.attempts.iter().rev();
        let mut ends = attempts
            .filter(|attempt| attempt.task == task)
            .filter_map(|attempt| attempt.end.as_ref());
        let last = ends.find(|end| matches!(end.outcome, Outcome::Accepted(_)));
        last.map_or(Vec::new(), |end| end.files.keys().cloned().collect())
    }

    /// Check the box of an accepted task.
    pub(super) fn mark(&mut self, task: &str) -> Result<()> {
        self.set_box(task, true)?;
        if let Some(Attempt { end: Some(end), .. }) = self.run.last_mut(task)
            && let Outcome::Accepted(acceptance) = &mut end.outcome
        {
            acceptance.marked = true;
        }
        self.save()
    }

    /// `specknit auto fail`: record a rejection or another failure.
    pub fn fail(&mut self, task: &str, reason: &str, evidence: &str) -> Result<Note> {
        let reason = required("--reason", reason)?;
        let evidence = required("--evidence", evidence)?;
        let files = self.inspect(task, false)?.files();
        let earlier = self.series(task).into_iter().rev().find_map(|attempt| {
            let end = attempt.end.as_ref()?;
            matches!(end.outcome, Outcome::Failed { .. }).then_some(&end.files)
        });
        let no_progress = earlier == Some(&files);
        let outcome = Outcome::Failed {
            reason,
            evidence,
            no_progress,
        };
        self.end(task, files, outcome)?;
        let next = match self.set_aside(task) {
            Some(why) => format!("It is set aside: {why}"),
            None => "It can be tried again".to_string(),
        };
        Ok(Note::new(format!("{task} failed. {next}")))
    }

    pub(super) fn end(&mut self, task: &str, files: Files, outcome: Outcome) -> Result<()> {
        let clock = self.run.tick();
        let attempt = self.run.last_mut(task);
        let attempt = attempt.ok_or_else(|| Error::usage(format!("{task} is not running")))?;
        attempt.end = Some(End {
            at: now(),
            clock,
            files,
            outcome,
        });
        self.save()
    }

    /// `specknit auto widen`: let a running task change another file.
    pub fn widen(&mut self, task: &str, path: &str, reason: &str) -> Result<Note> {
        let reason = required("--reason", reason)?;
        let path = self.path(path)?;
        self.running_attempt(task)?;
        if is_permission(&path) || is_rule(&path) {
            return Err(Error::usage(format!(
                "{path} decides what a task may do or has to fulfil, so only the user can put it \
                 into a task"
            )));
        }
        for other in self.run.running().filter(|other| other.task != task) {
            if other.scope().any(|entry| overlap(entry, &path)) {
                return Err(Error::usage(format!(
                    "{path} is in the scope of {}, which is running; wait for its end",
                    other.task
                )));
            }
        }
        if let Some(attempt) = self.run.last_mut(task) {
            attempt.widened.push(Widened {
                path: path.clone(),
                reason,
            });
        }
        self.save()?;
        Ok(Note::new(format!("{task} may change {path}")))
    }

    /// `specknit auto keep`: a file has changes that the user made during the
    /// run. From now on they are the state that tasks start from.
    pub fn keep(&mut self, path: &str) -> Result<Note> {
        let path = self.path(path)?;
        if path == self.plan.head.tasks_file {
            return Err(Error::usage(
                "changes of the task list are taken over by `specknit auto resume`",
            ));
        }
        let now = snapshot::keep(&self.env.project, &self.store, &path)?;
        let trees = self
            .run
            .attempts
            .iter_mut()
            .map(|attempt| &mut attempt.tree);
        for tree in trees.chain([&mut self.run.tree]) {
            tree.files.insert(path.clone(), now.clone());
        }
        self.run.user_files.insert(path.clone());
        self.save()?;
        Ok(Note::new(format!("{path} counts as changed by the user")))
    }

    // the path as it is in the reports, from the root of the project
    fn path(&self, path: &str) -> Result<String> {
        let root = self.env.project.root();
        files::inside(root, &root.join(path))?;
        if parts(path).is_empty() {
            return Err(Error::usage(format!("{path} is not a file of the project")));
        }
        Ok(self
            .env
            .project
            .relative(&files::normalize(&root.join(path))))
    }

    /// `specknit auto reopen`: an accepted task needs another look.
    pub fn reopen(&mut self, task: &str, reason: &str) -> Result<Note> {
        let reason = required("--reason", reason)?;
        if !self.is_done(task) {
            return Err(Error::usage(format!("{task} is not done")));
        }
        if let Some(running) = self.run.running().next() {
            return Err(Error::usage(format!(
                "{} is running and may rely on {task}; wait for its end",
                running.task
            )));
        }
        if let Some(Attempt { end: Some(end), .. }) = self.run.last_mut(task)
            && let Outcome::Accepted(acceptance) = &mut end.outcome
        {
            acceptance.reopened = Some(reason);
        }
        self.run.done_before.remove(task);
        self.run.finished = None;
        self.save()?;
        self.set_box(task, false)?;
        Ok(Note::new(format!("{task} is open again")))
    }

    /// Whether the next step is the one that a command is for.
    pub(super) fn expect_step(&self, step: Step) -> Result<()> {
        let status = self.status()?;
        if status.next == step {
            return Ok(());
        }
        let mut message = format!("the next step is another one: {}", status.next.text());
        for reason in &status.reasons {
            message += &format!("\n  {reason}");
        }
        Err(Error::usage(message))
    }
}

impl Note {
    pub(super) fn new(message: String) -> Self {
        Self { message }
    }
}

impl Report for Note {
    fn text(&self) -> String {
        self.message.clone()
    }
}

impl Report for Begun {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for task in &self.tasks {
            lines.push(format!(
                "{}, attempt {}: {}",
                task.task, task.attempt, task.text
            ));
            let failures = task.earlier.iter();
            let failures =
                failures.map(|f| format!("{}: {} ({})", f.attempt, f.reason, f.evidence));
            for (title, entries) in [
                ("Scope", task.scope.clone()),
                ("Requirements", task.requirements.clone()),
                (
                    "With changes of the user, which have to stay",
                    task.user_files.clone(),
                ),
                ("Failed attempts", failures.collect()),
            ] {
                super::report::block(&mut lines, title, &entries);
            }
        }
        lines.join("\n")
    }
}

impl Report for Decision {
    fn text(&self) -> String {
        if self.ok {
            return format!("{} is accepted, and its box is checked", self.task);
        }
        let mut lines = vec![format!("{} is not accepted, and still running", self.task)];
        super::report::block(&mut lines, "Problems", &self.problems);
        lines.join("\n")
    }

    fn outcome(&self) -> Verdict {
        Verdict::of(self.ok)
    }
}
