//! What to do next, from the record and the files.

use serde::Serialize;

use super::attempts::Failure;
use super::record::{Attempt, FailedCheck, Finished, Limits, Round};
use super::stale::Stale;
use super::{Session, opened, read_tasks, snapshot};
use crate::context::Task;
use crate::error::Result;
use crate::files::overlap;
use crate::task_graph::{Conflict, Finding, Header, Place, Unready};

/// What the controller has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Begin the offered tasks.
    Start,
    /// Nothing more can start until a running task ends.
    Wait,
    /// Look again at accepted tasks.
    Recheck,
    Converge,
    /// Run the final check.
    Finish,
    /// Report to the user, who has to decide.
    Stop,
    /// Nothing is left.
    Complete,
}

impl Step {
    pub fn text(self) -> &'static str {
        match self {
            Self::Start => "start tasks",
            Self::Wait => "wait for the running tasks",
            Self::Recheck => "look again at accepted tasks",
            Self::Converge => "run the convergence",
            Self::Finish => "run the final check",
            Self::Stop => "stop and report",
            Self::Complete => "nothing, the run is complete",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub feature: String,
    pub group: String,
    pub feature_directory: String,
    pub tasks_file: String,
    pub started: String,
    /// Commands that change the run need this number.
    pub controller: u32,
    pub limits: Limits,
    pub next: Step,
    /// Why it is this step.
    pub reasons: Vec<String>,
    /// Tasks that can start now, together and next to the running ones.
    pub offered: Vec<Task>,
    pub running: Vec<Running>,
    pub waiting: Vec<Unready>,
    pub blocked: Vec<Unready>,
    pub set_aside: Vec<SetAside>,
    /// Accepted in this run.
    pub accepted: Vec<String>,
    /// Done before the run, or confirmed by the user.
    pub done_before: Vec<String>,
    pub recheck: Vec<Stale>,
    /// Points about the plan that need no decision now.
    pub review: Vec<Finding>,
    /// Everything that was tried, with its evidence.
    pub attempts: Vec<Attempt>,
    pub rounds: Vec<Round>,
    pub failed_checks: Vec<FailedCheck>,
    pub finished: Option<Finished>,
}

#[derive(Debug, Serialize)]
pub struct Running {
    pub task: String,
    pub attempt: usize,
    pub since: String,
}

/// A task that is not tried again.
#[derive(Debug, Serialize)]
pub struct SetAside {
    pub task: String,
    pub reason: String,
    pub failures: Vec<Failure>,
}

impl Status {
    /// Why a task cannot begin.
    pub(super) fn why_not(&self, id: &str) -> String {
        let unready = self.waiting.iter().chain(&self.blocked);
        if let Some(unready) = unready.into_iter().find(|task| task.place.id == id) {
            return unready.why();
        }
        if let Some(aside) = self.set_aside.iter().find(|task| task.task == id) {
            return format!("it is set aside, because {}", aside.reason);
        }
        if self.running.iter().any(|running| running.task == id) {
            return "it is running".to_string();
        }
        if self
            .accepted
            .iter()
            .chain(&self.done_before)
            .any(|done| done == id)
        {
            return "it is done".to_string();
        }
        if self.next == Step::Stop {
            return self.reasons.join("; ");
        }
        "it is not in the task list, or over the limit of tasks at a time".to_string()
    }
}

impl Session<'_> {
    /// What makes the task list unusable until somebody decides.
    pub(super) fn plan_problems(&self) -> Result<Vec<String>> {
        let head = &self.plan.head;
        let problems = head.messages().filter(|(kind, _)| *kind == "error");
        let mut problems: Vec<_> = problems.map(|(_, message)| message).collect();
        if opened(&read_tasks(&self.env.project, &self.plan)?) != self.run.tasks_text {
            problems.push(format!(
                "{} changed: record appended tasks with `specknit auto converge`, and changes of \
                 the user with `specknit auto resume`",
                head.tasks_file
            ));
        }
        for task in self.unexplained_boxes() {
            problems.push(format!(
                "{task} is checked in {}, but was not accepted: open the box again, or resume with \
                 `--confirm {task}` if the user says that it is done",
                head.tasks_file
            ));
        }
        Ok(problems)
    }

    // [impl:auto/fr-003#1]
    /// `specknit auto status`
    pub fn status(&self) -> Result<Status> {
        let run = &self.run;
        let running: Vec<String> = run.running().map(|attempt| attempt.task.clone()).collect();
        let open = || self.plan.tasks().iter().filter(|task| !task.done);
        let mut set_aside = Vec::new();
        for task in open() {
            if let Some(reason) = self.set_aside(&task.id)
                && !running.contains(&task.id)
            {
                set_aside.push(SetAside {
                    task: task.id.clone(),
                    reason,
                    failures: self.failures(&task.id),
                });
            }
        }
        let aside: Vec<String> = set_aside.iter().map(|task| task.task.clone()).collect();
        let states = self.plan.beside(&running, &aside);
        let (offered, mut waiting, blocked) = states.map_or_else(Default::default, |states| {
            (states.ready, states.waiting, states.blocked)
        });
        let (mut offered, held) = self.beside_widened(offered);
        waiting.extend(held);
        offered.truncate(run.limits.parallel.saturating_sub(running.len()));

        let recheck = self.stale()?;
        let mut problems = self.plan_problems()?;
        let questions = run.rounds.last().filter(|round| round.clock > run.resumed);
        let questions = questions.into_iter().flat_map(|round| &round.questions);
        problems.extend(questions.map(|question| format!("a question for the user: {question}")));

        let (next, reasons) = if !problems.is_empty() {
            offered.clear();
            (Step::Stop, problems)
        } else if !offered.is_empty() {
            (Step::Start, Vec::new())
        } else if !running.is_empty() {
            (Step::Wait, Vec::new())
        } else if open().next().is_some() {
            let aside = set_aside.iter();
            let aside = aside.map(|task| format!("{} is set aside: {}", task.task, task.reason));
            // [impl:project-plan/fr-008#1]
            let elsewhere = blocked.iter().filter(|task| {
                let mut needs = task.needs.iter();
                needs.any(|need| need.place.tasks_file.is_some())
            });
            let elsewhere = elsewhere.map(|task| {
                let (id, why) = (&task.place.id, task.why());
                format!("{id} {why}, and this run does not work on other features")
            });
            (Step::Stop, aside.chain(elsewhere).collect())
        } else if !recheck.is_empty() {
            let reasons = recheck.iter();
            let reasons = reasons.map(|t| format!("{}: {}", t.task, t.reasons.join(", ")));
            (Step::Recheck, reasons.collect())
        } else {
            self.closing_step()?
        };
        let accepted = self.plan.tasks().iter();
        let accepted = accepted.filter(|task| self.accepted(&task.id).is_some());
        let accepted: Vec<String> = accepted.map(|task| task.id.clone()).collect();
        let done = self.plan.tasks().iter().filter(|task| task.done);
        let done_before = done.filter(|task| !accepted.contains(&task.id));
        let head = &self.plan.head;
        Ok(Status {
            feature: head.feature.clone(),
            group: head.group.clone(),
            feature_directory: head.feature_directory.clone(),
            tasks_file: head.tasks_file.clone(),
            started: run.started.clone(),
            controller: run.controller,
            limits: run.limits,
            next,
            reasons,
            offered,
            running: run
                .running()
                .map(|attempt| Running {
                    task: attempt.task.clone(),
                    attempt: attempt.number,
                    since: attempt.began_at.clone(),
                })
                .collect(),
            waiting,
            blocked,
            set_aside,
            done_before: done_before.map(|task| task.id.clone()).collect(),
            accepted,
            recheck,
            review: head.review.clone(),
            attempts: run.attempts.clone(),
            rounds: run.rounds.clone(),
            failed_checks: run.failed_checks.clone(),
            finished: run.finished.clone(),
        })
    }

    /// The task graph knows only the files in the text of a task. Hold back
    /// those that meet a file which was added to the scope of another one.
    fn beside_widened(&self, tasks: Vec<Task>) -> (Vec<Task>, Vec<Unready>) {
        let mut taken: Vec<(String, Vec<String>)> = Vec::new();
        for attempt in self.run.running() {
            let scope = attempt.scope().map(str::to_string).collect();
            taken.push((attempt.task.clone(), scope));
        }
        let (mut offered, mut held) = (Vec::new(), Vec::new());
        for task in tasks {
            let mut scope = [&task.files[..], &task.possible_files].concat();
            // a further attempt keeps what was added for the one before
            let last = self.run.last(&task.id);
            let last = last.filter(|last| last.acceptance().is_none());
            let widened = last.into_iter().flat_map(|last| &last.widened);
            scope.extend(widened.map(|widened| widened.path.clone()));
            let conflicts = taken.iter().filter_map(|(other, files)| {
                let path = scope.iter().find(|a| files.iter().any(|b| overlap(a, b)))?;
                let other = self.plan.tasks().iter().find(|task| task.id == *other)?;
                Some(Conflict::SharedPath {
                    with: Place::of(other),
                    path: path.clone(),
                })
            });
            let conflicts: Vec<_> = conflicts.collect();
            if conflicts.is_empty() {
                taken.push((task.id.clone(), scope));
                offered.push(task);
            } else {
                held.push(Unready {
                    place: Place::of(&task),
                    needs: Vec::new(),
                    conflicts,
                });
            }
        }
        (offered, held)
    }

    /// The step when all tasks are done.
    fn closing_step(&self) -> Result<(Step, Vec<String>)> {
        let run = &self.run;
        if let Some(finished) = &run.finished {
            let changed = snapshot::changes(&self.env.project, &finished.tree)?;
            if changed.is_empty() {
                return Ok((Step::Complete, Vec::new()));
            }
            let paths: Vec<_> = changed
                .iter()
                .map(|changed| changed.path.as_str())
                .collect();
            let reason = format!("changed since the final check: {}", paths.join(", "));
            return Ok((Step::Finish, vec![reason]));
        }
        let limit = run.limits.rounds;
        let ends = run
            .attempts
            .iter()
            .filter_map(|attempt| attempt.end.as_ref());
        let last_end = ends.map(|end| end.clock).max().unwrap_or_default();
        let is_clean = |round: &&Round| round.added.is_empty() && round.questions.is_empty();
        let clean = run.rounds.last().filter(is_clean);
        if clean.is_some_and(|round| round.clock > last_end) {
            let failed = run.failed_checks.iter().rev();
            let failed: Vec<_> = failed
                .take_while(|check| check.clock > run.resumed)
                .collect();
            if failed.len() < limit {
                return Ok((Step::Finish, Vec::new()));
            }
            let mut reasons = vec![format!("the final check failed {} times", failed.len())];
            reasons.extend(failed[0].reasons.clone());
            return Ok((Step::Stop, reasons));
        }
        if run.rounds.len() < limit {
            return Ok((Step::Converge, Vec::new()));
        }
        let reason = format!(
            "all {limit} rounds of convergence are used up, and none has confirmed the current \
             state"
        );
        Ok((Step::Stop, vec![reason]))
    }
}
