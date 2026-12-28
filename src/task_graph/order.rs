//! Who waits for whom. Tasks are known by their index in the document.

use std::cell::OnceCell;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, VecDeque};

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

/// What the document says about the place of a task, which decides whom it
/// waits for besides its prerequisites. Equal numbers are equal names.
struct Rank {
    /// The first task of its feature. The place says nothing about the tasks
    /// of other features.
    feature: usize,
    phase: usize,
    story: Option<usize>,
    parallel: bool,
    /// The last task before it in its phase that has no `[P]`.
    barrier: Option<usize>,
    /// The first of the tasks with `[P]` right before it in its phase, or
    /// itself. It waits for none of them because of its place.
    start: usize,
}

/// Most tasks wait for all that come before them, so these pairs are not kept,
/// but found out from the ranks.
pub struct Order {
    ranks: Vec<Rank>,
    /// For each task its prerequisites, sorted.
    prerequisites: Vec<Vec<usize>>,
    /// For each task the prerequisites that do not exist.
    pub missing: Vec<Vec<String>>,
    /// The tasks so that each comes after those it needs. `None` if there is a
    /// cycle.
    sequence: Option<Vec<usize>>,
    reach: OnceCell<Reach>,
}

/// Whether the task may run next to others, as far as its marker goes. A
/// prerequisite in words could be any task before it.
pub fn is_parallel(task: &Task) -> bool {
    task.parallel && task.unread_prerequisites.is_empty()
}

impl Order {
    // [impl:task-graph/fr-002#1]
    // [impl:project-plan/fr-002#1]
    /// The tasks of a feature are next to each other. Those of another one
    /// matter only as prerequisites.
    // [impl:scale/fr-009#1]
    pub fn new(tasks: &[Task]) -> Self {
        let mut by_id: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, task) in tasks.iter().enumerate() {
            by_id.entry(&task.id).or_default().push(index);
        }
        let (mut phases, mut stories) = (HashMap::new(), HashMap::new());
        let mut feature = 0;
        let mut barriers = HashMap::new();
        let mut ranks = Vec::new();
        let mut prerequisites = Vec::new();
        let mut missing = Vec::new();
        for (index, task) in tasks.iter().enumerate() {
            if tasks[feature].tasks_file != task.tasks_file {
                feature = index;
            }
            let next = phases.len();
            let phase = *phases.entry((feature, &task.phase)).or_insert(next);
            let parallel = is_parallel(task);
            let start = match ranks.last() {
                Some(Rank {
                    phase: before,
                    parallel: true,
                    start,
                    ..
                }) if parallel && *before == phase => *start,
                _ => index,
            };
            ranks.push(Rank {
                feature,
                phase,
                story: number(&mut stories, task.story.as_deref()),
                parallel,
                barrier: barriers.get(&phase).copied(),
                start,
            });
            if !parallel {
                barriers.insert(phase, index);
            }
            let mut own = Vec::new();
            let mut unknown = Vec::new();
            for id in task.prerequisites.iter().filter(|id| **id != task.id) {
                match by_id.get(id.as_str()) {
                    Some(found) => own.extend(found),
                    None => unknown.push(id.clone()),
                }
            }
            own.sort_unstable();
            prerequisites.push(own);
            missing.push(unknown);
        }
        let mut order = Self {
            ranks,
            prerequisites,
            missing,
            sequence: None,
            reach: OnceCell::new(),
        };
        order.sequence = order.sorted();
        order
    }

    pub fn has_cycle(&self) -> bool {
        self.sequence.is_none()
    }

    /// The tasks that it names, in the order of the document.
    pub fn prerequisites(&self, task: usize) -> &[usize] {
        &self.prerequisites[task]
    }

    /// Why the task itself waits for the other one, if it does.
    pub fn because(&self, task: usize, other: usize) -> Option<Because> {
        if self.prerequisites[task].binary_search(&other).is_ok() {
            return Some(Because::Prerequisite);
        }
        self.because_of_place(task, other)
    }

    fn because_of_place(&self, task: usize, other: usize) -> Option<Because> {
        if other >= task {
            return None;
        }
        let (own, before) = (&self.ranks[task], &self.ranks[other]);
        if own.feature != before.feature {
            return None;
        }
        if own.phase != before.phase {
            // different stories do not wait for each other
            let independent =
                own.story.is_some() && before.story.is_some() && own.story != before.story;
            (!independent).then_some(Because::Phase)
        } else {
            let waits = !own.parallel || own.barrier.is_some_and(|last| other <= last);
            waits.then_some(Because::Sequence)
        }
    }

    /// Something open that the task waits for. The last one, because that is
    /// usually also the last to be done. Nothing before `first_open` is open.
    pub fn blocker(&self, task: usize, done: &[bool], first_open: usize) -> Option<usize> {
        let mut named = self.prerequisites[task].iter().copied();
        let own = &self.ranks[task];
        let before = (first_open.max(own.feature)..own.start).rev();
        let before = before.filter(|&other| !done[other]);
        let mut before = before.filter(|&other| self.because_of_place(task, other).is_some());
        named.rfind(|&other| !done[other]).or_else(|| before.next())
    }

    /// The last tasks that it waits for because of its place. All others that
    /// it waits for because of that follow from them.
    fn last_before(&self, task: usize) -> Vec<usize> {
        let own = &self.ranks[task];
        let mut last = Vec::new();
        for other in (own.feature..own.start).rev() {
            if self.because_of_place(task, other).is_none() {
                continue;
            }
            last.push(other);
            // without `[P]`, it waits for everything before it that `task` waits for
            let rank = &self.ranks[other];
            let is_near = rank.phase == own.phase && rank.story == own.story;
            if !rank.parallel && (rank.story.is_none() || is_near) {
                break;
            }
        }
        last
    }

    /// Tasks that lead to everything that the given one waits for.
    fn nearest(&self, task: usize) -> Vec<usize> {
        let mut nearest = self.last_before(task);
        nearest.extend(&self.prerequisites[task]);
        nearest
    }

    /// Each task after what it needs. `None` if there is a cycle.
    fn sorted(&self) -> Option<Vec<usize>> {
        let count = self.ranks.len();
        let mut named = self.prerequisites.iter().enumerate();
        // only a prerequisite can point forward
        if named.all(|(task, named)| named.last().is_none_or(|&last| last < task)) {
            return Some((0..count).collect());
        }
        let mut sorted = Vec::with_capacity(count);
        let (mut started, mut finished) = (vec![false; count], vec![false; count]);
        for start in 0..count {
            if started[start] {
                continue;
            }
            started[start] = true;
            let mut way = vec![(start, self.nearest(start))];
            while let Some((task, open)) = way.last_mut() {
                let Some(next) = open.pop() else {
                    finished[*task] = true;
                    sorted.push(*task);
                    way.pop();
                    continue;
                };
                if !started[next] {
                    started[next] = true;
                    way.push((next, self.nearest(next)));
                } else if !finished[next] {
                    return None;
                }
            }
        }
        Some(sorted)
    }

    /// For each task whether it waits for itself, directly or not.
    pub fn on_cycles(&self) -> Vec<bool> {
        let count = self.ranks.len();
        if !self.has_cycle() {
            return vec![false; count];
        }
        let needs: Vec<Vec<usize>> = (0..count).map(|task| self.nearest(task)).collect();
        let mut needed_by = vec![Vec::new(); count];
        for (task, needs) in needs.iter().enumerate() {
            for &other in needs {
                needed_by[other].push(task);
            }
        }
        // Two tasks wait for each other if each is found from the other one.
        // After a walk along the needs, the last task that was finished is in a
        // knot that nothing outside of it waits for.
        let mut seen = vec![false; count];
        let finished: Vec<usize> = (0..count)
            .flat_map(|start| walk(start, &needs, &mut seen))
            .collect();
        let mut seen = vec![false; count];
        let mut on_cycles = vec![false; count];
        for &start in finished.iter().rev() {
            let knot = walk(start, &needed_by, &mut seen);
            if knot.len() > 1 {
                for task in knot {
                    on_cycles[task] = true;
                }
            }
        }
        on_cycles
    }

    fn reach(&self) -> &Reach {
        self.reach.get_or_init(|| Reach::new(self))
    }

    /// Whether one of them has to wait for the other one.
    pub fn ordered(&self, a: usize, b: usize) -> bool {
        let reach = self.reach();
        contains(reach.of(a), b) || contains(reach.of(b), a)
    }

    /// What the task needs, reduced to what matters to a person: all of its
    /// prerequisites, and else only what does not follow from the rest. Only
    /// tasks for which `counts` is true are taken into account.
    pub fn direct(&self, task: usize, counts: impl Fn(usize) -> bool) -> BTreeMap<usize, Because> {
        let mut needs = self.last_before(task);
        if !needs.iter().all(|&other| counts(other)) {
            // what follows from one that does not count can still matter
            let own = &self.ranks[task];
            let before = (own.feature..own.start).filter(|&other| counts(other));
            let before = before.filter(|&other| self.because_of_place(task, other).is_some());
            needs = before.collect();
        }
        let named = self.prerequisites[task].iter().copied();
        needs.extend(named.filter(|&other| counts(other)));
        if needs.is_empty() {
            return BTreeMap::new();
        }
        let reach = self.reach();
        let mut follows = vec![0; reach.width];
        for &other in &needs {
            merge(&mut follows, reach.of(other));
        }
        let needs = needs.into_iter().filter_map(|other| {
            let because = self.because(task, other)?;
            let is_kept = because == Because::Prerequisite || !contains(&follows, other);
            is_kept.then_some((other, because))
        });
        needs.collect()
    }

    /// The shortest way from one task to another one along what they need, with
    /// both ends. From a task to itself, this is a cycle.
    pub fn path(&self, from: usize, to: usize, only_prerequisites: bool) -> Option<Vec<usize>> {
        let mut previous: HashMap<usize, usize> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        while let Some(task) = queue.pop_front() {
            let needs = |next: usize| match self.because(task, next) {
                Some(because) => !only_prerequisites || because == Because::Prerequisite,
                None => false,
            };
            if needs(to) {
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
            let next: Vec<usize> = if only_prerequisites {
                self.prerequisites[task].clone()
            } else {
                let near = self.ranks[task].feature..task;
                let named = self.prerequisites[task].iter().copied();
                let named = named.filter(|next| !near.contains(next));
                let mut next: Vec<usize> = named.collect();
                next.extend(near.clone().filter(|&next| needs(next)));
                next.sort_unstable();
                next
            };
            for next in next {
                if let Entry::Vacant(entry) = previous.entry(next) {
                    entry.insert(task);
                    queue.push_back(next);
                }
            }
        }
        None
    }
}

/// The tasks that can be found from `start` and were not seen yet, each after
/// those that were found from it.
fn walk(start: usize, next: &[Vec<usize>], seen: &mut [bool]) -> Vec<usize> {
    let mut finished = Vec::new();
    if std::mem::replace(&mut seen[start], true) {
        return finished;
    }
    let mut way = vec![(start, next[start].iter())];
    while let Some((task, open)) = way.last_mut() {
        match open.next() {
            Some(&other) => {
                if !std::mem::replace(&mut seen[other], true) {
                    way.push((other, next[other].iter()));
                }
            }
            None => {
                finished.push(*task);
                way.pop();
            }
        }
    }
    finished
}

/// Equal names get equal numbers.
fn number<'a>(numbers: &mut HashMap<&'a str, usize>, name: Option<&'a str>) -> Option<usize> {
    let next = numbers.len();
    name.map(|name| *numbers.entry(name).or_insert(next))
}

/// Which tasks each one waits for, directly or not: a bit for each pair.
struct Reach {
    /// The numbers in a row.
    width: usize,
    rows: Vec<u64>,
}

impl Reach {
    /// In a plan with a cycle, what points forward in the document is left out.
    fn new(order: &Order) -> Self {
        let count = order.ranks.len();
        let width = count.div_ceil(64);
        let mut reach = Self {
            width,
            rows: vec![0; width * count],
        };
        let in_document: Vec<usize>;
        let sequence = if let Some(sequence) = &order.sequence {
            sequence
        } else {
            in_document = (0..count).collect();
            &in_document
        };
        let mut finished = vec![false; count];
        let mut own = vec![0; width];
        for &task in sequence {
            own.fill(0);
            for other in order.nearest(task) {
                if finished[other] {
                    own[other / 64] |= 1 << (other % 64);
                    merge(&mut own, reach.of(other));
                }
            }
            reach.rows[task * width..][..width].copy_from_slice(&own);
            finished[task] = true;
        }
        reach
    }

    fn of(&self, task: usize) -> &[u64] {
        &self.rows[task * self.width..][..self.width]
    }
}

fn contains(row: &[u64], task: usize) -> bool {
    row[task / 64] & (1 << (task % 64)) != 0
}

fn merge(into: &mut [u64], from: &[u64]) {
    for (into, from) in into.iter_mut().zip(from) {
        *into |= from;
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::context::tasks::parse;

    /// Everything that each task waits for, directly or not, without any
    /// shortcut. `None` if there is a cycle.
    fn closure(order: &Order) -> Option<Vec<Vec<bool>>> {
        let all = 0..order.ranks.len();
        let row = |a| all.clone().map(|b| order.because(a, b).is_some()).collect();
        let mut reach: Vec<Vec<bool>> = all.clone().map(row).collect();
        for via in all.clone() {
            for a in all.clone().filter(|&a| a != via) {
                if reach[a][via] {
                    let next = reach[via].clone();
                    reach[a].iter_mut().zip(next).for_each(|(a, b)| *a |= b);
                }
            }
        }
        all.clone().all(|a| !reach[a][a]).then_some(reach)
    }

    /// Four tasks in every mixture of two phases, three stories and `[P]`,
    /// with a prerequisite that points backwards, forwards or nowhere.
    #[test]
    fn the_shortcuts_lose_nothing() {
        const TASKS: usize = 4;
        const RANKS: usize = 2 * 3 * 2;
        const PLANS: usize = RANKS * RANKS * RANKS * RANKS;
        let samples = "- [ ] T000 x\n- [ ] T001 x\n- [ ] T002 x\n- [ ] T003 x\n";
        let samples = parse(samples, "a", Path::new("/nowhere"));
        for plan in 0..PLANS * 3 {
            let mut tasks = samples.clone();
            let mut rest = plan / 3;
            for task in &mut tasks {
                task.phase = Some(["Phase 1", "Phase 2"][rest % 2].to_string());
                task.story = [None, Some("US1"), Some("US2")][rest / 2 % 3].map(str::to_string);
                task.parallel = rest / 6 % 2 == 0;
                rest /= RANKS;
            }
            match plan % 3 {
                0 => {}
                1 => tasks[3].prerequisites.push("T000".to_string()),
                _ => tasks[0].prerequisites.push("T002".to_string()),
            }
            let order = Order::new(&tasks);
            let reach = closure(&order);
            assert_eq!(order.has_cycle(), reach.is_none(), "{tasks:?}");
            let waits_for_itself = |task| order.path(task, task, false).is_some();
            let on_cycles: Vec<bool> = (0..TASKS).map(waits_for_itself).collect();
            assert_eq!(order.on_cycles(), on_cycles, "{tasks:?}");
            let Some(reach) = reach else {
                continue;
            };
            for done in 0..1 << TASKS {
                let done: Vec<bool> = (0..TASKS).map(|task| done >> task & 1 == 1).collect();
                let first_open = done.iter().position(|done| !done).unwrap_or(TASKS);
                for task in 0..TASKS {
                    let open = |other: &usize| !done[*other];
                    let needs = (0..TASKS).filter(open);
                    let needs = needs.filter_map(|b| Some((b, order.because(task, b)?)));
                    let needs: BTreeMap<_, _> = needs.collect();
                    let blocker = order.blocker(task, &done, first_open);
                    assert_eq!(blocker.is_some(), !needs.is_empty(), "{tasks:?} {done:?}");
                    assert!(blocker.is_none_or(|b| needs.contains_key(&b)));
                    let mut direct = needs.clone();
                    direct.retain(|b, because| {
                        *because == Because::Prerequisite || !needs.keys().any(|&a| reach[a][*b])
                    });
                    let found = order.direct(task, |other| !done[other]);
                    assert_eq!(found, direct, "{task} of {tasks:?} {done:?}");
                    for other in (0..TASKS).filter(|&other| other != task) {
                        let ordered = reach[task][other] || reach[other][task];
                        assert_eq!(order.ordered(task, other), ordered, "{tasks:?}");
                    }
                }
            }
        }
    }
}
