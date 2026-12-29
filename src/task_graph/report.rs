//! What the three commands answer, and how it is shown.

use std::collections::BTreeMap;

use serde::Serialize;

use super::joint::{Joint, Part};
use super::order::Because;
use super::problems::{Finding, Place};
use super::schedule::{Conflict, Paths, State, Wave, group_beside, next_group, shared_path, waves};
use super::{Plan, ProjectPlan};
use crate::context::tasks::Task;
use crate::error::Outcome;
use crate::output::Report;

/// What every answer starts with.
#[derive(Debug, Clone, Serialize)]
pub struct Head {
    pub feature: String,
    pub group: String,
    pub feature_directory: String,
    pub tasks_file: String,
    /// Without problems. Otherwise there is no schedule.
    pub ok: bool,
    pub problems: Vec<Finding>,
    pub review: Vec<Finding>,
}

/// What the answers about all features start with.
#[derive(Debug, Serialize)]
pub struct Overview {
    /// Without problems. The features without any have a schedule anyway.
    pub ok: bool,
    pub features: Vec<Part>,
    pub problems: Vec<Finding>,
    pub review: Vec<Finding>,
}

/// A task that the given one waits for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependency {
    #[serde(flatten)]
    pub place: Place,
    pub because: Because,
}

#[derive(Debug, Serialize)]
pub struct ReadyReport<H> {
    #[serde(flatten)]
    pub head: H,
    /// Left out if the plan has problems.
    #[serde(flatten)]
    pub states: Option<States>,
}

#[derive(Debug, Serialize)]
pub struct States {
    pub ready: Vec<Task>,
    pub waiting: Vec<Unready>,
    pub blocked: Vec<Unready>,
    pub completed: Vec<Place>,
}

/// A task that cannot start now.
#[derive(Debug, Serialize)]
pub struct Unready {
    #[serde(flatten)]
    pub place: Place,
    /// What it needs and is open.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<Dependency>,
    /// What is in the way although it is not needed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Serialize)]
pub struct WavesReport<H> {
    #[serde(flatten)]
    pub head: H,
    /// Left out if the plan has problems.
    #[serde(flatten)]
    pub waves: Option<Waves>,
}

#[derive(Debug, Serialize)]
pub struct Waves {
    pub waves: Vec<Wave>,
    /// Tasks in no wave, because they need one of another feature that is not
    /// scheduled here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocked: Vec<Unready>,
}

#[derive(Debug, Serialize)]
pub struct GraphReport {
    #[serde(flatten)]
    pub head: Head,
    pub tasks: Vec<Node>,
    /// Open tasks that have no order, but a path in common.
    pub conflicts: Vec<Pair>,
}

#[derive(Debug, Serialize)]
pub struct Node {
    #[serde(flatten)]
    pub place: Place,
    /// `None` if the plan has problems and the task is open.
    pub state: Option<State>,
    /// The first line of its text.
    pub title: String,
    pub phase: Option<String>,
    pub parallel: bool,
    pub files: Vec<String>,
    pub needs: Vec<Dependency>,
}

#[derive(Debug, Serialize)]
pub struct Pair {
    pub tasks: [Place; 2],
    pub path: String,
}

fn title(task: &Task) -> &str {
    task.text.lines().next().unwrap_or_default()
}

impl Joint {
    fn dependencies(&self, needs: BTreeMap<usize, Because>) -> Vec<Dependency> {
        let needs = needs.into_iter().map(|(index, because)| Dependency {
            place: Place::of(&self.tasks[index]),
            because,
        });
        needs.collect()
    }

    /// The task with this ID, as the plan names it.
    pub fn find(&self, id: &str) -> Option<usize> {
        self.tasks.iter().position(|task| task.id == id)
    }

    /// What the task needs and is not in `done`.
    fn needs(&self, index: usize, done: &[bool]) -> Vec<Dependency> {
        self.dependencies(self.order.direct(index, |other| !done[other]))
    }

    /// The same in words, or `None` if it needs nothing more.
    pub fn waits(&self, index: usize, done: &[bool]) -> Option<String> {
        let open = self.needs(index, done);
        (!open.is_empty()).then(|| format!("needs {}", needs(&open)))
    }

    /// The tasks that can start and are not in `done`, but need something that
    /// is not in it either.
    fn blocked(&self, done: &[bool], aside: &[bool]) -> Vec<Unready> {
        let open = (0..self.tasks.len()).filter(|&index| !done[index] && !aside[index]);
        let blocked = open.filter_map(|index| {
            let needs = self.needs(index, done);
            (!needs.is_empty()).then(|| Unready {
                place: Place::of(&self.tasks[index]),
                needs,
                conflicts: Vec::new(),
            })
        });
        blocked.collect()
    }

    /// See [`Plan::beside`].
    fn states(&self, running: &[String], set_aside: &[String]) -> States {
        let done = self.done();
        let broken = self.aside();
        let mut aside = broken.clone();
        let find = |id: &String| self.find(id);
        for index in set_aside.iter().filter_map(find) {
            aside[index] = true;
        }
        let running: Vec<usize> = running.iter().filter_map(find).collect();
        let group = group_beside(&self.tasks, &self.order, &done, &running, &aside);
        let ready = group.tasks.iter().map(|&index| self.tasks[index].clone());
        let waiting = group.waiting.into_iter().map(|(index, conflicts)| Unready {
            place: Place::of(&self.tasks[index]),
            needs: Vec::new(),
            conflicts,
        });
        let completed = self.tasks[..self.own()].iter().filter(|task| task.done);
        States {
            ready: ready.collect(),
            waiting: waiting.collect(),
            blocked: self.blocked(&done, &broken),
            completed: completed.map(Place::of).collect(),
        }
    }

    fn all_waves(&self) -> Waves {
        let aside = self.aside();
        let (waves, done) = waves(&self.tasks, &self.order, &aside);
        Waves {
            waves,
            blocked: self.blocked(&done, &aside),
        }
    }
}

impl Plan {
    // [impl:task-graph/fr-004#1]
    pub fn ready(&self) -> ReadyReport<Head> {
        ReadyReport {
            head: self.head.clone(),
            states: self.beside(&[], &[]),
        }
    }

    /// What can start next to the running tasks, if those in `aside` do not
    /// start at all. `None` if the plan has problems.
    pub fn beside(&self, running: &[String], aside: &[String]) -> Option<States> {
        let states = || self.joint.states(running, aside);
        self.head.ok.then(states)
    }

    pub fn waves(&self) -> WavesReport<Head> {
        WavesReport {
            head: self.head.clone(),
            waves: self.head.ok.then(|| self.joint.all_waves()),
        }
    }

    // [impl:task-graph/fr-007#1]
    pub fn graph(&self) -> GraphReport {
        let Joint { tasks, order, .. } = &self.joint;
        let done = self.joint.done();
        let group = next_group(tasks, order, &done, &self.joint.aside());
        let state = |index: usize| {
            if done[index] {
                Some(State::Completed)
            } else if !self.head.ok {
                None
            } else if group.tasks.contains(&index) {
                Some(State::Ready)
            } else if group.waiting.iter().any(|(waiting, _)| *waiting == index) {
                Some(State::Waiting)
            } else {
                Some(State::Blocked)
            }
        };
        let nodes = self.tasks().iter().enumerate().map(|(index, task)| Node {
            place: Place::of(task),
            state: state(index),
            title: title(task).to_string(),
            phase: task.phase.clone(),
            parallel: task.parallel,
            files: task.files.clone(),
            needs: self.joint.dependencies(order.direct(index, |_| true)),
        });
        let open = || {
            self.tasks()
                .iter()
                .enumerate()
                .filter(|(_, task)| !task.done)
        };
        let mut paths = Paths::default();
        for (index, task) in open() {
            paths.add(index, task);
        }
        let mut conflicts = Vec::new();
        for (index, task) in open() {
            let near = paths.near(task).into_iter();
            for other in near.filter(|&other| other > index && !order.ordered(index, other)) {
                let other = &tasks[other];
                if let Some(path) = shared_path(task, other) {
                    let tasks = [Place::of(task), Place::of(other)];
                    conflicts.push(Pair { tasks, path });
                }
            }
        }
        GraphReport {
            head: self.head.clone(),
            tasks: nodes.collect(),
            conflicts,
        }
    }
}

impl ProjectPlan {
    fn overview(&self) -> Overview {
        let Joint {
            parts,
            problems,
            review,
            ..
        } = &self.joint;
        Overview {
            ok: problems.is_empty(),
            features: parts.clone(),
            problems: problems.clone(),
            review: review.clone(),
        }
    }

    /// What somebody who works on a task keeps from others, whatever its text says.
    /// Without any file, that is everything.
    pub fn set_files(&mut self, task: &str, files: Vec<String>) {
        if let Some(index) = self.joint.find(task) {
            let task = &mut self.joint.tasks[index];
            task.files = files;
            task.possible_files.clear();
            // If they matter, there are no files.
            task.unread_prerequisites.clear();
        }
    }

    /// `running` has the tasks that somebody works on.
    pub fn ready(&self, running: &[String]) -> ReadyReport<Overview> {
        ReadyReport {
            head: self.overview(),
            states: Some(self.joint.states(running, &[])),
        }
    }

    // [impl:project-plan/fr-006#1]
    pub fn waves(&self) -> WavesReport<Overview> {
        WavesReport {
            head: self.overview(),
            waves: Some(self.joint.all_waves()),
        }
    }
}

/// What the answers have in common in the text.
pub trait Header {
    fn title(&self) -> String;
    fn is_ok(&self) -> bool;
    /// The problems and points to review.
    fn findings(&self) -> [&[Finding]; 2];
    /// The document of the tasks that do not name one.
    fn tasks_file(&self) -> &str;
    /// Whatever else belongs above the schedule.
    fn note(&self) -> Option<(String, Vec<String>)>;
    /// What to say about the problems.
    fn problems_title(&self) -> &'static str;

    /// The problems and points to review, with their severity.
    fn messages(&self) -> impl Iterator<Item = (&'static str, String)> {
        let [problems, review] = self.findings();
        let problems = problems.iter().map(|finding| ("error", finding));
        let review = review.iter().map(|finding| ("review", finding));
        problems.chain(review).map(|(kind, finding)| {
            let line = finding
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            let file = finding.tasks_file.as_deref();
            let file = file.unwrap_or(self.tasks_file());
            (kind, format!("{file}{line}  {}", finding.message))
        })
    }

    /// The whole answer, with the blocks of a command between the problems and
    /// the points to review.
    fn frame(&self, blocks: Vec<(String, Vec<String>)>) -> String {
        let mut lines = vec![self.title()];
        let findings = |wanted: &str, mark: &str| {
            let messages = self.messages().filter(|(kind, _)| *kind == wanted);
            let lines = messages.map(|(_, message)| format!("{mark} {message}"));
            lines.collect::<Vec<_>>()
        };
        let problems = self.problems_title();
        let mut all = vec![(problems.to_string(), findings("error", "✘"))];
        all.extend(self.note());
        all.extend(blocks);
        all.push(("To review".to_string(), findings("review", "⚠")));
        for (title, entries) in all {
            if !entries.is_empty() {
                lines.extend([String::new(), title]);
                lines.extend(entries.iter().map(|entry| format!("  {entry}")));
            }
        }
        lines.join("\n")
    }

    fn header_outcome(&self) -> Outcome {
        Outcome::of(self.is_ok())
    }
}

impl Header for Head {
    fn title(&self) -> String {
        let (directory, group) = (&self.feature_directory, &self.group);
        format!("Feature {directory} (ID group {group})")
    }

    fn is_ok(&self) -> bool {
        self.ok
    }

    fn findings(&self) -> [&[Finding]; 2] {
        [&self.problems, &self.review]
    }

    fn tasks_file(&self) -> &str {
        &self.tasks_file
    }

    fn note(&self) -> Option<(String, Vec<String>)> {
        None
    }

    fn problems_title(&self) -> &'static str {
        "Problems. Nothing can be scheduled until they are solved"
    }
}

impl Header for Overview {
    fn title(&self) -> String {
        let planned = self.features.iter().filter(|part| part.planned).count();
        let all = self.features.len();
        format!("All features ({planned} of {all} have a tasks.md)")
    }

    fn is_ok(&self) -> bool {
        self.ok
    }

    fn findings(&self) -> [&[Finding]; 2] {
        [&self.problems, &self.review]
    }

    fn tasks_file(&self) -> &str {
        "tasks.md"
    }

    fn note(&self) -> Option<(String, Vec<String>)> {
        let left_out = self.features.iter().filter_map(|part| {
            let directory = &part.feature_directory;
            if !part.planned {
                Some(format!("{directory}  has no tasks.md"))
            } else if !part.ok {
                Some(format!(
                    "{directory}  has problems, open tasks: {}",
                    part.open
                ))
            } else {
                None
            }
        });
        Some(("Not in this plan".to_string(), left_out.collect()))
    }

    fn problems_title(&self) -> &'static str {
        "Problems. The features that they are about are not scheduled until they are solved"
    }
}

impl Unready {
    /// Why it cannot start.
    pub fn why(&self) -> String {
        if self.needs.is_empty() {
            conflicts(&self.conflicts)
        } else {
            format!("needs {}", needs(&self.needs))
        }
    }
}

impl Dependency {
    fn text(&self) -> String {
        let because = match self.because {
            Because::Prerequisite => "prerequisite",
            Because::Phase => "earlier phase",
            Because::Sequence => "before it in the phase",
        };
        format!("{} ({because})", self.place.id)
    }
}

fn conflicts(conflicts: &[Conflict]) -> String {
    let conflicts: Vec<_> = conflicts.iter().map(Conflict::text).collect();
    conflicts.join(", ")
}

fn needs(needs: &[Dependency]) -> String {
    let needs: Vec<_> = needs.iter().map(Dependency::text).collect();
    needs.join(", ")
}

fn files(files: &[String]) -> String {
    if files.is_empty() {
        "no files named".to_string()
    } else {
        files.join(", ")
    }
}

fn blocked(tasks: &[Unready]) -> Vec<String> {
    let tasks = tasks.iter();
    let tasks = tasks.map(|task| format!("{}  needs {}", task.place.id, needs(&task.needs)));
    tasks.collect()
}

/// The words for an empty schedule.
fn nothing(is_completed: bool) -> String {
    if is_completed {
        "nothing, all tasks are completed".to_string()
    } else {
        "nothing".to_string()
    }
}

impl<H: Header + Serialize> Report for ReadyReport<H> {
    fn text(&self) -> String {
        let Some(states) = &self.states else {
            return self.head.frame(Vec::new());
        };
        let mut ready = Vec::new();
        for task in &states.ready {
            ready.push(format!("{}  {}", task.id, title(task)));
            let file = task.tasks_file.as_deref();
            let (file, line) = (file.unwrap_or(self.head.tasks_file()), task.line);
            ready.push(format!("      {file}:{line}  {}", files(&task.files)));
        }
        if ready.is_empty() {
            ready.push(nothing(states.blocked.is_empty() && self.head.is_ok()));
        }
        let waiting = states.waiting.iter();
        let waiting = waiting.map(|t| format!("{}  {}", t.place.id, conflicts(&t.conflicts)));
        let blocked = blocked(&states.blocked);
        let completed: Vec<_> = states.completed.iter().map(|t| t.id.as_str()).collect();
        let completed = (!completed.is_empty()).then(|| completed.join(", "));
        self.head.frame(vec![
            ("Ready, can start together".to_string(), ready),
            (
                "Waiting for a ready task to get out of the way".to_string(),
                waiting.collect(),
            ),
            ("Blocked".to_string(), blocked),
            ("Completed".to_string(), completed.into_iter().collect()),
        ])
    }

    fn outcome(&self) -> Outcome {
        self.head.header_outcome()
    }
}

impl<H: Header + Serialize> Report for WavesReport<H> {
    fn text(&self) -> String {
        let Some(waves) = &self.waves else {
            return self.head.frame(Vec::new());
        };
        let mut lines = Vec::new();
        for wave in &waves.waves {
            let ids: Vec<_> = wave.tasks.iter().map(|t| t.place.id.as_str()).collect();
            lines.push(format!("{:>2}  {}", wave.wave, ids.join(", ")));
            let held = wave.waiting.iter();
            lines.extend(
                held.map(|t| format!("      later: {} {}", t.place.id, conflicts(&t.conflicts))),
            );
        }
        if lines.is_empty() {
            lines.push(nothing(waves.blocked.is_empty() && self.head.is_ok()));
        }
        let title = "Waves, if every task succeeds";
        let blocked_title = "In no wave, because of a task that is not scheduled here";
        self.head.frame(vec![
            (title.to_string(), lines),
            (blocked_title.to_string(), blocked(&waves.blocked)),
        ])
    }

    fn outcome(&self) -> Outcome {
        self.head.header_outcome()
    }
}

impl Report for GraphReport {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for task in &self.tasks {
            let state = match task.state {
                Some(State::Ready) => "ready",
                Some(State::Waiting) => "waiting",
                Some(State::Blocked) => "blocked",
                Some(State::Completed) => "completed",
                None => "open",
            };
            let (id, title) = (&task.place.id, &task.title);
            lines.push(format!("{id}  [{state}]  {title}"));
            if !task.needs.is_empty() {
                lines.push(format!("      needs {}", needs(&task.needs)));
            }
        }
        let pairs = self.conflicts.iter().map(|pair| {
            let [a, b] = &pair.tasks;
            format!("{} and {} share {}", a.id, b.id, pair.path)
        });
        self.head.frame(vec![
            ("Tasks".to_string(), lines),
            (
                "Conflicts, not at the same time".to_string(),
                pairs.collect(),
            ),
        ])
    }

    fn outcome(&self) -> Outcome {
        self.head.header_outcome()
    }
}
