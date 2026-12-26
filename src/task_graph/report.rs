//! What the three commands answer, and how it is shown.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Plan;
use super::order::Because;
use super::problems::{Finding, Place};
use super::schedule::{Conflict, Paths, State, Wave, group_beside, next_group, shared_path, waves};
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

/// A task that the given one waits for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependency {
    #[serde(flatten)]
    pub place: Place,
    pub because: Because,
}

#[derive(Debug, Serialize)]
pub struct ReadyReport {
    #[serde(flatten)]
    pub head: Head,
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
pub struct WavesReport {
    #[serde(flatten)]
    pub head: Head,
    /// Left out if the plan has problems.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waves: Option<Vec<Wave>>,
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

impl Plan {
    fn done(&self) -> Vec<bool> {
        self.tasks.iter().map(|task| task.done).collect()
    }

    fn dependencies(&self, needs: BTreeMap<usize, Because>) -> Vec<Dependency> {
        let needs = needs.into_iter().map(|(index, because)| Dependency {
            place: Place::of(&self.tasks[index]),
            because,
        });
        needs.collect()
    }

    // [impl:task-graph/fr-004#1]
    pub fn ready(&self) -> ReadyReport {
        ReadyReport {
            head: self.head.clone(),
            states: self.beside(&[], &[]),
        }
    }

    /// What can start next to the running tasks, if those in `aside` do not
    /// start at all. `None` if the plan has problems.
    pub fn beside(&self, running: &[String], aside: &[String]) -> Option<States> {
        self.head.ok.then(|| {
            let done = self.done();
            let indexes = |ids: &[String]| -> Vec<usize> {
                let named = |&index: &usize| ids.contains(&self.tasks[index].id);
                (0..self.tasks.len()).filter(named).collect()
            };
            let (running, aside) = (indexes(running), indexes(aside));
            let group = group_beside(&self.tasks, &self.order, &done, &running, &aside);
            let mut blocked = Vec::new();
            let open = self.tasks.iter().enumerate();
            for (index, task) in open.filter(|(_, task)| !task.done) {
                let needs = self.order.direct(index, |other| !done[other]);
                if !needs.is_empty() {
                    blocked.push(Unready {
                        place: Place::of(task),
                        needs: self.dependencies(needs),
                        conflicts: Vec::new(),
                    });
                }
            }
            let ready = group.tasks.iter().map(|&index| self.tasks[index].clone());
            let waiting = group.waiting.into_iter().map(|(index, conflicts)| Unready {
                place: Place::of(&self.tasks[index]),
                needs: Vec::new(),
                conflicts,
            });
            let completed = self.tasks.iter().filter(|task| task.done);
            States {
                ready: ready.collect(),
                waiting: waiting.collect(),
                blocked,
                completed: completed.map(Place::of).collect(),
            }
        })
    }

    pub fn waves(&self) -> WavesReport {
        let ok = self.head.ok;
        WavesReport {
            head: self.head.clone(),
            waves: ok.then(|| waves(&self.tasks, &self.order)),
        }
    }

    // [impl:task-graph/fr-007#1]
    pub fn graph(&self) -> GraphReport {
        let done = self.done();
        let group = next_group(&self.tasks, &self.order, &done);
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
        let nodes = self.tasks.iter().enumerate().map(|(index, task)| Node {
            place: Place::of(task),
            state: state(index),
            title: title(task).to_string(),
            phase: task.phase.clone(),
            parallel: task.parallel,
            files: task.files.clone(),
            needs: self.dependencies(self.order.direct(index, |_| true)),
        });
        let open = || self.tasks.iter().enumerate().filter(|(_, task)| !task.done);
        let mut paths = Paths::default();
        for (index, task) in open() {
            paths.add(index, task);
        }
        let mut conflicts = Vec::new();
        for (index, task) in open() {
            let near = paths.near(task).into_iter();
            for other in near.filter(|&other| other > index && !self.order.ordered(index, other)) {
                let other = &self.tasks[other];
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

impl Head {
    /// The problems and points to review, with their severity.
    pub fn messages(&self) -> impl Iterator<Item = (&'static str, String)> {
        let problems = self.problems.iter().map(|finding| ("error", finding));
        let review = self.review.iter().map(|finding| ("review", finding));
        problems.chain(review).map(|(kind, finding)| {
            let line = finding
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            let file = &self.tasks_file;
            (kind, format!("{file}{line}  {}", finding.message))
        })
    }

    /// The whole answer, with the blocks of a command between the problems and
    /// the points to review.
    fn text(&self, blocks: Vec<(String, Vec<String>)>) -> String {
        let (directory, group) = (&self.feature_directory, &self.group);
        let mut lines = vec![format!("Feature {directory} (ID group {group})")];
        let findings = |wanted: &str, mark: &str| {
            let messages = self.messages().filter(|(kind, _)| *kind == wanted);
            let lines = messages.map(|(_, message)| format!("{mark} {message}"));
            lines.collect::<Vec<_>>()
        };
        let problems = "Problems. Nothing can be scheduled until they are solved";
        let mut all = vec![(problems.to_string(), findings("error", "✘"))];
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

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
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

const NOTHING_LEFT: &str = "nothing, all tasks are completed";

impl Report for ReadyReport {
    fn text(&self) -> String {
        let Some(states) = &self.states else {
            return self.head.text(Vec::new());
        };
        let mut ready = Vec::new();
        for task in &states.ready {
            ready.push(format!("{}  {}", task.id, title(task)));
            let (file, line) = (&self.head.tasks_file, task.line);
            ready.push(format!("      {file}:{line}  {}", files(&task.files)));
        }
        if ready.is_empty() {
            ready.push(NOTHING_LEFT.to_string());
        }
        let waiting = states.waiting.iter();
        let waiting = waiting.map(|t| format!("{}  {}", t.place.id, conflicts(&t.conflicts)));
        let blocked = states.blocked.iter();
        let blocked = blocked.map(|t| format!("{}  needs {}", t.place.id, needs(&t.needs)));
        let completed: Vec<_> = states.completed.iter().map(|t| t.id.as_str()).collect();
        let completed = (!completed.is_empty()).then(|| completed.join(", "));
        self.head.text(vec![
            ("Ready, can start together".to_string(), ready),
            (
                "Waiting for a ready task to get out of the way".to_string(),
                waiting.collect(),
            ),
            ("Blocked".to_string(), blocked.collect()),
            ("Completed".to_string(), completed.into_iter().collect()),
        ])
    }

    fn outcome(&self) -> Outcome {
        self.head.outcome()
    }
}

impl Report for WavesReport {
    fn text(&self) -> String {
        let Some(waves) = &self.waves else {
            return self.head.text(Vec::new());
        };
        let mut lines = Vec::new();
        for wave in waves {
            let ids: Vec<_> = wave.tasks.iter().map(|t| t.place.id.as_str()).collect();
            lines.push(format!("{:>2}  {}", wave.wave, ids.join(", ")));
            let held = wave.waiting.iter();
            lines.extend(
                held.map(|t| format!("      later: {} {}", t.place.id, conflicts(&t.conflicts))),
            );
        }
        if lines.is_empty() {
            lines.push(NOTHING_LEFT.to_string());
        }
        let title = "Waves, if every task succeeds";
        self.head.text(vec![(title.to_string(), lines)])
    }

    fn outcome(&self) -> Outcome {
        self.head.outcome()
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
        self.head.text(vec![
            ("Tasks".to_string(), lines),
            (
                "Conflicts, not at the same time".to_string(),
                pairs.collect(),
            ),
        ])
    }

    fn outcome(&self) -> Outcome {
        self.head.outcome()
    }
}
