//! Who waits for whom. Tasks are known by their index in the document.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, VecDeque};

use serde::Serialize;

use crate::context::tasks::Task;

/// Why a task waits for another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Because {
    /// It names the other one.
    Prerequisite,
    /// The other one is in an earlier phase.
    Phase,
    /// One of them has no `[P]`, and the other one comes first in their phase.
    Sequence,
}

pub struct Order {
    /// For each task everything that it waits for, not only its neighbours.
    needs: Vec<BTreeMap<usize, Because>>,
    /// For each task the prerequisites that do not exist.
    pub missing: Vec<Vec<String>>,
    /// The tasks so that each comes after those it needs. In a plan with a
    /// cycle, this is the order of the document.
    sequence: Vec<usize>,
    /// `reach[a][b]`: `a` waits for `b`, directly or not.
    reach: Vec<Vec<bool>>,
}

/// Whether the task may run next to others, as far as its marker goes. A
/// prerequisite in words could be any task before it.
pub fn is_parallel(task: &Task) -> bool {
    task.parallel && task.unread_prerequisites.is_empty()
}

impl Order {
    // [impl:task-graph/fr-002#1]
    pub fn new(tasks: &[Task]) -> Self {
        let mut by_id: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, task) in tasks.iter().enumerate() {
            by_id.entry(&task.id).or_default().push(index);
        }
        let mut needs = Vec::new();
        let mut missing = Vec::new();
        for (index, task) in tasks.iter().enumerate() {
            let before = &tasks[..index];
            let same_phase = |other: &Task| other.phase == task.phase;
            let barrier = before
                .iter()
                .rposition(|other| same_phase(other) && !is_parallel(other));
            let mut own = BTreeMap::new();
            for (other_index, other) in before.iter().enumerate() {
                if task.comes_after_phase_of(other) {
                    own.insert(other_index, Because::Phase);
                } else if same_phase(other)
                    && (!is_parallel(task) || barrier.is_some_and(|last| other_index <= last))
                {
                    own.insert(other_index, Because::Sequence);
                }
            }
            let mut unknown = Vec::new();
            for id in task.prerequisites.iter().filter(|id| **id != task.id) {
                match by_id.get(id.as_str()) {
                    Some(found) => {
                        own.extend(found.iter().map(|&found| (found, Because::Prerequisite)));
                    }
                    None => unknown.push(id.clone()),
                }
            }
            needs.push(own);
            missing.push(unknown);
        }
        let sequence = sorted(&needs).unwrap_or_else(|| (0..tasks.len()).collect());
        let reach = reach(&needs, &sequence);
        Self {
            needs,
            missing,
            sequence,
            reach,
        }
    }

    pub fn needs(&self, task: usize) -> &BTreeMap<usize, Because> {
        &self.needs[task]
    }

    /// Whether one of them has to wait for the other one.
    pub fn ordered(&self, a: usize, b: usize) -> bool {
        self.reach[a][b] || self.reach[b][a]
    }

    /// What the task needs, reduced to what matters to a person: all of its
    /// prerequisites, and else only what does not follow from the rest. Only
    /// tasks for which `counts` is true are taken into account.
    pub fn direct(&self, task: usize, counts: impl Fn(usize) -> bool) -> BTreeMap<usize, Because> {
        let needs = &self.needs[task];
        let mut follows = vec![false; self.needs.len()];
        let mut direct = BTreeMap::new();
        // the last ones first, so that nothing later can lead to a kept one
        let last_first = self.sequence.iter().rev();
        for &other in last_first.filter(|&&other| counts(other)) {
            let Some(&because) = needs.get(&other) else {
                continue;
            };
            if because == Because::Prerequisite || !follows[other] {
                direct.insert(other, because);
                merge(&mut follows, &self.reach[other]);
            }
        }
        direct
    }

    /// The shortest way from one task to another one along what they need, with
    /// both ends. From a task to itself, this is a cycle.
    pub fn path(&self, from: usize, to: usize, only_prerequisites: bool) -> Option<Vec<usize>> {
        let mut previous: HashMap<usize, usize> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        while let Some(task) = queue.pop_front() {
            for (&next, &because) in &self.needs[task] {
                let skipped = only_prerequisites && because != Because::Prerequisite;
                if skipped || previous.contains_key(&next) {
                    continue;
                }
                previous.insert(next, task);
                if next == to {
                    let mut path = vec![to];
                    let mut last = task;
                    while last != from {
                        path.push(last);
                        last = previous[&last];
                    }
                    path.push(from);
                    path.reverse();
                    return Some(path);
                }
                queue.push_back(next);
            }
        }
        None
    }
}

fn merge(into: &mut [bool], from: &[bool]) {
    for (into, from) in into.iter_mut().zip(from) {
        *into |= from;
    }
}

/// Each task after what it needs, and otherwise as in the document. `None` if
/// there is a cycle.
fn sorted(needs: &[BTreeMap<usize, Because>]) -> Option<Vec<usize>> {
    let mut open: Vec<usize> = needs.iter().map(BTreeMap::len).collect();
    let mut needed_by = vec![Vec::new(); needs.len()];
    for (task, needs) in needs.iter().enumerate() {
        for &other in needs.keys() {
            needed_by[other].push(task);
        }
    }
    let free = (0..needs.len()).filter(|&task| open[task] == 0);
    let mut free: BinaryHeap<_> = free.map(Reverse).collect();
    let mut sorted = Vec::new();
    while let Some(Reverse(task)) = free.pop() {
        sorted.push(task);
        for &next in &needed_by[task] {
            open[next] -= 1;
            if open[next] == 0 {
                free.push(Reverse(next));
            }
        }
    }
    (sorted.len() == needs.len()).then_some(sorted)
}

/// In a plan with a cycle, what points forward in the document is left out.
fn reach(needs: &[BTreeMap<usize, Because>], sequence: &[usize]) -> Vec<Vec<bool>> {
    let mut reach: Vec<Vec<bool>> = vec![Vec::new(); needs.len()];
    for &task in sequence {
        let mut own = vec![false; needs.len()];
        for &other in needs[task].keys() {
            if !reach[other].is_empty() {
                own[other] = true;
                merge(&mut own, &reach[other]);
            }
        }
        reach[task] = own;
    }
    reach
}
