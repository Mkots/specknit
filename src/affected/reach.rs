//! Which files code and tests rely on, on both sides of a comparison.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::inputs::Files;

/// The imports between files, from some files on.
pub struct Reach {
    /// Who relies on a file directly.
    users: BTreeMap<String, BTreeSet<String>>,
    /// Files with something that nobody can resolve.
    doubtful: BTreeSet<String>,
}

/// The next file on the shortest way to one of some targets.
pub struct Ways(HashMap<String, Option<String>>);

impl Reach {
    // [impl:affected/fr-009#1]
    /// Read each file once on each side, code under test included.
    pub fn new(now: &Files, before: &Files, starts: &BTreeSet<&str>) -> Self {
        let mut reach = Self {
            users: BTreeMap::new(),
            doubtful: BTreeSet::new(),
        };
        for side in [now, before] {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            let there = starts.iter().filter(|file| side.exists(file));
            let mut open: VecDeque<String> = there.map(|file| file.to_string()).collect();
            seen.extend(open.iter().cloned());
            while let Some(file) = open.pop_front() {
                let (next, is_doubtful) = side.neighbours(&file, starts.contains(file.as_str()));
                if is_doubtful {
                    reach.doubtful.insert(file.clone());
                }
                for next in next {
                    let users = reach.users.entry(next.clone()).or_default();
                    users.insert(file.clone());
                    if seen.insert(next.clone()) {
                        open.push_back(next);
                    }
                }
            }
        }
        reach
    }

    pub fn doubtful(&self) -> impl Iterator<Item = &str> {
        self.doubtful.iter().map(String::as_str)
    }

    /// From any file to the nearest of `targets`.
    pub fn ways<'a>(&self, targets: impl Iterator<Item = &'a str>) -> Ways {
        let mut open: VecDeque<String> = targets.map(str::to_string).collect();
        let mut next: HashMap<String, Option<String>> =
            open.iter().map(|file| (file.clone(), None)).collect();
        while let Some(file) = open.pop_front() {
            for user in self.users.get(&file).into_iter().flatten() {
                if !next.contains_key(user) {
                    next.insert(user.clone(), Some(file.clone()));
                    open.push_back(user.clone());
                }
            }
        }
        Ways(next)
    }
}

impl Ways {
    /// From the file, which is the first, to the target. `None` if there is
    /// none within reach.
    pub fn way(&self, file: &str) -> Option<Vec<String>> {
        let mut way = vec![file.to_string()];
        let mut next = self.0.get(file)?;
        while let Some(file) = next {
            way.push(file.clone());
            next = &self.0[file];
        }
        Some(way)
    }
}
