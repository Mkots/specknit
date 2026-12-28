//! Which tasks run together. The plan has to be free of problems.

use std::collections::{BTreeSet, HashMap};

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
    /// Nobody can tell what it waits for. Only said about tasks of different
    /// features, because inside of one it counts as a missing `[P]`.
    InWords,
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
                    Alone::InWords => "has a prerequisite in words",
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

// [impl:project-plan/fr-005#1]
/// Why two tasks cannot run together, whatever they share, and which of them is
/// the reason. `[P]` is a statement about the own feature, so that a missing
/// one keeps nobody else from working.
fn apart<'a>(first: &'a Task, second: &'a Task) -> Option<(&'a Task, Alone)> {
    let is_one_feature = first.tasks_file == second.tasks_file;
    [first, second].into_iter().find_map(|task| {
        let reason = if is_one_feature {
            alone(task)
        } else if task.files.is_empty() {
            Some(Alone::NoFiles)
        } else {
            (!task.unread_prerequisites.is_empty()).then_some(Alone::InWords)
        };
        Some((task, reason?))
    })
}

// [impl:task-graph/fr-005#1]
/// The next group when the tasks in `done` are done. Whoever comes first in
/// the document goes first.
pub fn next_group(tasks: &[Task], order: &Order, done: &[bool], aside: &[bool]) -> Group {
    group_beside(tasks, order, done, &[], aside)
}

/// The tasks that can join those in `running`. Tasks for which `aside` is true
/// are open, but do not start and are in nobody's way.
pub fn group_beside(
    tasks: &[Task],
    order: &Order,
    done: &[bool],
    running: &[usize],
    aside: &[bool],
) -> Group {
    let first_open = first_open(done, 0);
    let is_free = |index: &usize| {
        let taken = done[*index] || aside[*index] || running.contains(index);
        !taken && order.blocker(*index, done, first_open).is_none()
    };
    let free: Vec<usize> = (0..tasks.len()).filter(is_free).collect();
    group_of(tasks, &free, running)
}

/// Of the tasks in `free`, those that can join the ones in `running`.
fn group_of(tasks: &[Task], free: &[usize], running: &[usize]) -> Group {
    let mut group: Vec<usize> = running.to_vec();
    let mut waiting: Vec<(usize, Vec<Conflict>)> = Vec::new();
    let mut seen: Vec<usize> = running.to_vec();
    let mut paths = Paths::default();
    for (place, &index) in seen.iter().enumerate() {
        paths.add(place, &tasks[index]);
    }
    for &index in free {
        let task = &tasks[index];
        // also those that wait: they keep their place in the line
        let near = paths.near(task).into_iter().map(|place| seen[place]);
        let shared = near.filter_map(|other| {
            let path = shared_path(task, &tasks[other])?;
            let with = Place::of(&tasks[other]);
            Some(Conflict::SharedPath { with, path })
        });
        let mut conflicts: Vec<Conflict> = shared.collect();
        let mut members = group.iter().map(|&member| &tasks[member]);
        let single = members.find_map(|member| Some((member, apart(member, task)?)));
        if let Some((member, (single, reason))) = single {
            conflicts.push(Conflict::RunsAlone {
                with: Place::of(member),
                alone: single.id.clone(),
                reason,
            });
        }
        paths.add(seen.len(), task);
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

/// The first task that is not done, from `start` on.
fn first_open(done: &[bool], start: usize) -> usize {
    let open = done[start..].iter().position(|done| !done);
    open.map_or(done.len(), |open| start + open)
}

// [impl:task-graph/fr-006#1]
/// All groups, if each task succeeds, and which tasks are done afterwards.
/// Those for which `aside` is true do not start.
pub fn waves(tasks: &[Task], order: &Order, aside: &[bool]) -> (Vec<Wave>, Vec<bool>) {
    let mut done: Vec<bool> = tasks.iter().map(|task| task.done).collect();
    let mut waves = Vec::new();
    let mut free: BTreeSet<usize> = BTreeSet::new();
    // By one task that they wait for. They are looked at again when that is
    // done, and not in each wave.
    let mut waiting: Vec<Vec<usize>> = vec![Vec::new(); tasks.len()];
    let mut undecided: Vec<usize> = (0..tasks.len()).collect();
    undecided.retain(|&index| !done[index] && !aside[index]);
    let mut first = 0;
    loop {
        first = first_open(&done, first);
        for index in std::mem::take(&mut undecided) {
            match order.blocker(index, &done, first) {
                Some(blocker) => waiting[blocker].push(index),
                None => _ = free.insert(index),
            }
        }
        let free_now: Vec<usize> = free.iter().copied().collect();
        let group = group_of(tasks, &free_now, &[]);
        if group.tasks.is_empty() {
            return (waves, done);
        }
        for &index in &group.tasks {
            done[index] = true;
            free.remove(&index);
            undecided.append(&mut waiting[index]);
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

/// Tasks by the paths that they name, to find those that can share one without
/// a look at every other task.
#[derive(Default)]
pub struct Paths {
    /// By the path itself.
    ending: HashMap<String, Vec<usize>>,
    /// By each directory that the path is in.
    below: HashMap<String, Vec<usize>>,
}

impl Paths {
    /// Remember the paths of a task under a number.
    pub fn add(&mut self, number: usize, task: &Task) {
        for path in named(task) {
            let mut directories = prefixes(path);
            let path = directories.pop().unwrap_or_default();
            self.ending.entry(path).or_default().push(number);
            for directory in directories {
                self.below.entry(directory).or_default().push(number);
            }
        }
    }

    /// The numbers of the tasks for which [`shared_path`] finds something,
    /// sorted.
    pub fn near(&self, task: &Task) -> Vec<usize> {
        let mut near = Vec::new();
        for path in named(task) {
            let prefixes = prefixes(path);
            let around = prefixes.iter().filter_map(|path| self.ending.get(path));
            near.extend(around.flatten());
            let inside = prefixes.last().and_then(|path| self.below.get(path));
            near.extend(inside.into_iter().flatten());
        }
        near.sort_unstable();
        near.dedup();
        near
    }
}

/// The empty path, each directory on the way, and the path itself.
fn prefixes(path: &str) -> Vec<String> {
    let parts = parts(path);
    (0..=parts.len()).map(|to| parts[..to].join("/")).collect()
}

/// A name that is no file yet counts too, since two tasks may be about to
/// create it.
fn named(task: &Task) -> impl Iterator<Item = &String> {
    task.files.iter().chain(&task.possible_files)
}

/// A path that both tasks name, or that one names inside of a directory of the
/// other one.
pub fn shared_path(a: &Task, b: &Task) -> Option<String> {
    named(a).find_map(|a| {
        let other = named(b).find(|b| overlap(a, b))?;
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
