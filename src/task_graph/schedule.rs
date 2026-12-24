//! Which tasks run together. The plan has to be free of problems.

use serde::Serialize;

use super::order::{Order, is_parallel};
use super::problems::Place;
use crate::context::tasks::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Can start now, together with the others.
    Ready,
    /// Needs nothing, but another task that could start is in the way.
    Waiting,
    /// Something that it needs is open.
    Blocked,
    Completed,
}

/// Why a task shares its group with no other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Alone {
    NotParallel,
    /// Nobody can tell what it writes.
    NoFiles,
}

/// Why two tasks that do not need each other cannot run together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Conflict {
    SharedPath {
        with: Place,
        path: String,
    },
    /// One of both, `alone`, runs without company.
    RunsAlone {
        with: Place,
        alone: String,
        reason: Alone,
    },
}

impl Conflict {
    pub fn text(&self) -> String {
        match self {
            Self::SharedPath { with, path } => format!("shares {path} with {}", with.id),
            Self::RunsAlone {
                with,
                alone,
                reason,
            } => {
                let reason = match reason {
                    Alone::NotParallel => "is not marked [P]",
                    Alone::NoFiles => "names no file",
                };
                format!("goes after {}, because {alone} {reason}", with.id)
            }
        }
    }
}

/// Tasks that run together, as indexes, and the others that could have.
pub struct Group {
    pub tasks: Vec<usize>,
    pub waiting: Vec<(usize, Vec<Conflict>)>,
}

/// A group in the preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wave {
    pub wave: usize,
    pub tasks: Vec<WaveTask>,
    /// Tasks that need nothing more, but have to go into a later wave.
    pub waiting: Vec<Held>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaveTask {
    #[serde(flatten)]
    pub place: Place,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    #[serde(flatten)]
    pub place: Place,
    pub conflicts: Vec<Conflict>,
}

fn alone(task: &Task) -> Option<Alone> {
    if !is_parallel(task) {
        Some(Alone::NotParallel)
    } else if task.files.is_empty() {
        Some(Alone::NoFiles)
    } else {
        None
    }
}

// [impl:task-graph/fr-005#1]
/// The next group when the tasks in `done` are done. Whoever comes first in
/// the document goes first.
pub fn next_group(tasks: &[Task], order: &Order, done: &[bool]) -> Group {
    group_beside(tasks, order, done, &[], &[])
}

/// The tasks that can join those in `running`. Tasks in `aside` are open, but
/// do not start and are in nobody's way.
pub fn group_beside(
    tasks: &[Task],
    order: &Order,
    done: &[bool],
    running: &[usize],
    aside: &[usize],
) -> Group {
    let is_free = |index: &usize| {
        let taken = done[*index] || running.contains(index) || aside.contains(index);
        !taken && order.needs(*index).keys().all(|&n| done[n])
    };
    let mut group: Vec<usize> = running.to_vec();
    let mut waiting: Vec<(usize, Vec<Conflict>)> = Vec::new();
    let mut seen: Vec<usize> = running.to_vec();
    for index in (0..tasks.len()).filter(is_free) {
        let task = &tasks[index];
        // also those that wait: they keep their place in the line
        let shared = seen.iter().filter_map(|&other| {
            let path = shared_path(task, &tasks[other])?;
            let with = Place::of(&tasks[other]);
            Some(Conflict::SharedPath { with, path })
        });
        let mut conflicts: Vec<Conflict> = shared.collect();
        if let Some(&first) = group.first() {
            let first = &tasks[first];
            let single = [first, task];
            let single = single.iter().find_map(|task| Some((task, alone(task)?)));
            if let Some((single, reason)) = single {
                conflicts.push(Conflict::RunsAlone {
                    with: Place::of(first),
                    alone: single.id.clone(),
                    reason,
                });
            }
        }
        seen.push(index);
        if conflicts.is_empty() {
            group.push(index);
        } else {
            waiting.push((index, conflicts));
        }
    }
    Group {
        tasks: group.split_off(running.len()),
        waiting,
    }
}

// [impl:task-graph/fr-006#1]
/// All groups, if each task succeeds.
pub fn waves(tasks: &[Task], order: &Order) -> Vec<Wave> {
    let mut done: Vec<bool> = tasks.iter().map(|task| task.done).collect();
    let mut waves = Vec::new();
    loop {
        let group = next_group(tasks, order, &done);
        if group.tasks.is_empty() {
            return waves;
        }
        for &index in &group.tasks {
            done[index] = true;
        }
        let members = group.tasks.iter().map(|&index| WaveTask {
            place: Place::of(&tasks[index]),
            files: tasks[index].files.clone(),
        });
        let held = group.waiting.into_iter().map(|(index, conflicts)| Held {
            place: Place::of(&tasks[index]),
            conflicts,
        });
        waves.push(Wave {
            wave: waves.len() + 1,
            tasks: members.collect(),
            waiting: held.collect(),
        });
    }
}

/// A path that both tasks name, or that one names inside of a directory of the
/// other one.
pub fn shared_path(a: &Task, b: &Task) -> Option<String> {
    // a name that is no file yet counts too, since both may be about to create it
    let paths = |task: &Task| [&task.files[..], &task.possible_files].concat();
    let others = paths(b);
    paths(a).iter().find_map(|a| {
        let other = others.iter().find(|b| overlap(a, b))?;
        // the narrower one
        let narrower = if parts(a).len() >= parts(other).len() {
            a
        } else {
            other
        };
        Some(narrower.clone())
    })
}

pub fn overlap(a: &str, b: &str) -> bool {
    parts(a).iter().zip(&parts(b)).all(|(a, b)| a == b)
}

/// The names in a path, up to the first wildcard. Some file systems do not
/// tell upper and lower case apart.
pub fn parts(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part if part.contains(['*', '?', '{']) => break,
            part => parts.push(part.to_lowercase()),
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_overlap_by_their_parts() {
        for (a, b) in [
            ("src/a.rs", "src/a.rs"),
            ("src/", "src/auth/login.rs"),
            ("src/auth", "src/auth/login.rs"),
            ("src/x/../a.rs", "./src//a.rs"),
            ("README.md", "readme.md"),
            ("src/*.rs", "src/a.rs"),
            ("*.md", "docs/a.txt"),
        ] {
            assert!(overlap(a, b) && overlap(b, a), "{a} {b}");
        }
        for (a, b) in [
            ("src/a.rs", "src/b.rs"),
            ("src/auth/", "src/auth.rs"),
            ("app/[id]/page.tsx", "app/[name]/page.tsx"),
            ("src/*.rs", "tests/a.rs"),
        ] {
            assert!(!overlap(a, b) && !overlap(b, a), "{a} {b}");
        }
    }
}
