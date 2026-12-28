//! What changed in the implementation of a requirement, and what in a test.

use std::collections::BTreeSet;

use super::report::{Part, What};
use crate::bindings::Relation;
use crate::error::Result;
use crate::inputs::{Doubt, Files, Input, Kind, Place};
use crate::review::Compared;
use crate::snapshot::Snapshot;
use crate::trace::{Link, Requirement, Requirements};

/// Specs, plans and skills, which no test in doubt is about.
const DOCUMENTS: [&str; 3] = ["specs/", ".specify/", ".claude/"];

/// Both states of the files.
pub struct Sides<'a> {
    now: &'a Files,
    before: &'a Files,
    compared: &'a Compared,
    requirements: &'a Requirements,
}

/// What changed in the implementation.
#[derive(Default)]
pub struct Implementation {
    pub parts: Vec<Part>,
    pub unknown: Vec<String>,
    /// The files of its tags, on both sides.
    files: BTreeSet<String>,
    /// The fingerprints of the declarations that changed, on both sides.
    sources: BTreeSet<String>,
}

/// What changed in a test and in what it relies on.
#[derive(Default)]
pub struct Test {
    pub parts: Vec<Part>,
    pub unknown: Vec<String>,
}

impl<'a> Sides<'a> {
    pub fn new(snapshot: &'a Snapshot, compared: &'a Compared) -> Result<Self> {
        Ok(Self {
            now: snapshot.files()?,
            before: compared.before.files()?,
            requirements: snapshot.requirements()?,
            compared,
        })
    }

    /// Whether the project still has a tag with this ID, for whatever.
    pub fn has_tag(&self, key: &str) -> bool {
        self.requirements.tags.iter().any(|tag| tag.key() == key)
    }

    fn is_changed(&self, file: &str) -> bool {
        let files = &self.compared.review.comparison.changed_files;
        files.contains_key(file)
    }

    // [impl:joint-change/fr-002#1]
    pub fn code(&self, old: &Requirement, new: &Requirement) -> Implementation {
        let mut found = Implementation::default();
        let is_code = |link: &&Link| !link.is_test();
        let mut open: Vec<&Link> = old.links.iter().filter(is_code).collect();
        let now: Vec<&Link> = new.links.iter().filter(is_code).collect();
        let files = open.iter().chain(&now).map(|link| link.file.clone());
        found.files = files.collect();
        // The tag in the same file is meant, or else one that moved.
        let mut moved = Vec::new();
        for link in now {
            let same = |other: &&Link| other.key() == link.key() && other.file == link.file;
            match open.iter().position(same) {
                Some(at) => self.compare(open.remove(at), link, &mut found),
                None => moved.push(link),
            }
        }
        for link in moved {
            match open.iter().position(|other| other.key() == link.key()) {
                Some(at) => self.compare(open.remove(at), link, &mut found),
                None => self.alone(link, "the tag is new", &mut found),
            }
        }
        for link in open {
            self.alone(link, "the tag is gone", &mut found);
        }
        let bound = self.compared.review.bound.get(&new.key);
        for bound in bound.into_iter().flatten() {
            let is_test = || {
                let mut links = old.links.iter().chain(&new.links);
                links.any(|link| link.is_test() && link.file == bound.file)
            };
            if bound.relation == Relation::Ownership
                && !found.files.contains(&bound.file)
                && !is_test()
            {
                let part = Part::new(What::Binding, &bound.file, 1);
                found.parts.push(part.saying(&bound.claim()));
            }
        }
        found.parts.sort();
        found.parts.dedup();
        found
    }

    /// The code at a tag that both sides have.
    fn compare(&self, old: &Link, new: &Link, found: &mut Implementation) {
        let places = || {
            let now = self.now.code_at(&new.file, new.line);
            (now, self.before.code_at(&old.file, old.line))
        };
        let is_same_file = old.file == new.file;
        if is_same_file && !self.is_changed(&new.file) {
            // The tag can be at a module whose code is in another file.
            if let (Some(Place::Elsewhere { file, dir }), _) = places() {
                self.module(new, &file, &dir, found);
            }
            return;
        }
        match places() {
            (
                Some(Place::Source { source, line }),
                Some(Place::Source {
                    source: earlier, ..
                }),
            ) if source != earlier => {
                let part = Part::new(What::Declaration, &new.file, new.line).with_id(&new.id);
                found.parts.push(match line > new.line + 1 {
                    true => part.saying(&format!("from line {line}")),
                    false => part,
                });
                found.sources.extend([source, earlier]);
                return;
            }
            (Some(Place::Elsewhere { file, dir }), _) => self.module(new, &file, &dir, found),
            _ => {}
        }
        match (self.now.code_of(&new.file), self.before.code_of(&old.file)) {
            (Some(now), Some(before)) if now == before => {}
            (Some(_), Some(_)) => {
                let part = Part::new(What::File, &new.file, new.line);
                found.parts.push(part.with_id(&new.id));
            }
            _ => found.unknown.push(format!("{} cannot be read", new.file)),
        }
    }

    /// The files of a module that is declared somewhere else.
    fn module(&self, link: &Link, file: &str, dir: &str, found: &mut Implementation) {
        let changed = self.compared.review.comparison.changed_files.keys();
        let is_inside = |path: &&String| *path == file || path.starts_with(dir);
        for path in changed
            .filter(is_inside)
            .filter(|path| path.ends_with(".rs"))
        {
            if self.now.code_of(path) != self.before.code_of(path) {
                let part = Part::new(What::File, path, 1).with_id(&link.id);
                found.parts.push(part);
                found.files.insert(path.clone());
            }
        }
    }

    /// A tag that only one side has. Moving a tag in unchanged code is no change
    /// of the code.
    fn alone(&self, link: &Link, why: &str, found: &mut Implementation) {
        let code = |side: &Files| side.exists(&link.file).then(|| side.code_of(&link.file));
        if code(self.now) != code(self.before) {
            let part = Part::new(What::File, &link.file, link.line).with_id(&link.id);
            found.parts.push(part.saying(why));
        }
    }

    // [impl:joint-change/fr-005#1]
    pub fn test(&self, old: &Link, new: &Link, code: &Implementation) -> Test {
        let mut found = Test::default();
        let at = |part: Part| part.with_id(&new.id);
        let now = self.now.test_at(&new.file, new.line);
        let before = self.before.test_at(&old.file, old.line);
        match (&now, &before) {
            (Ok((now, _)), Ok((before, _))) => {
                if now != before {
                    let part = Part::new(What::Declaration, &new.file, new.line);
                    found.parts.push(at(part));
                }
            }
            (Err(reason), _) | (_, Err(reason)) => {
                let same = self.now.all_of(&new.file) == self.before.all_of(&old.file);
                // One change of a file that nobody understands is not two.
                let is_mixed = code.files.contains(&new.file) && !self.now.is_understood(&new.file);
                if !same && !is_mixed {
                    found
                        .parts
                        .push(at(Part::new(What::File, &new.file, new.line)));
                } else if !same || self.can_matter(new, code) {
                    let place = format!("{}:{}", new.file, new.line);
                    found
                        .unknown
                        .push(format!("the test at {place} is uncertain: {reason}"));
                }
            }
        }
        let start = now.map_or(new.line, |(_, line)| line);
        let inputs = self.now.of_test(&new.file, start);
        let start = before.map_or(old.line, |(_, line)| line);
        let earlier = self.before.of_test(&old.file, start);
        self.add_inputs(&inputs.list, &earlier.list, new, code, &mut found);
        let doubts = inputs.doubts.iter().chain(&earlier.doubts);
        let doubts: BTreeSet<String> = doubts.map(Doubt::text).collect();
        if found.parts.is_empty() && !doubts.is_empty() && self.can_matter(new, code) {
            found.unknown.extend(doubts);
        }
        if !found.parts.is_empty() {
            found.unknown.clear();
        }
        found
    }

    /// Whether a changed file can be what a test relies on without anybody
    /// knowing. Of code under test, only the place counts.
    fn can_matter(&self, test: &Link, code: &Implementation) -> bool {
        let mut files = self.compared.review.comparison.changed_files.keys();
        files.any(|file| {
            let is_known = *file == test.file
                || code.files.contains(file)
                || self.now.is_code(file)
                || self.before.is_code(file);
            !is_known && !DOCUMENTS.iter().any(|dir| file.starts_with(dir))
        })
    }

    /// What the test relies on and has another content, or is only on one side.
    fn add_inputs(
        &self,
        now: &[Input],
        before: &[Input],
        test: &Link,
        code: &Implementation,
        found: &mut Test,
    ) {
        // The place of a file says nothing, so one that only moved is the same.
        let content = |input: &Input| (input.name.clone(), input.source.clone());
        let is_in = |list: &[Input], input: &Input| {
            let mut others = list.iter().filter(|other| other.kind != Kind::Code);
            others.any(|other| content(other) == content(input))
        };
        // In one file with the code, a declaration can belong to either. It
        // cannot be both the changed code and the changed test.
        let is_ambiguous = |input: &Input| {
            let is_shared = |file: &String| code.files.contains(file) && *file == test.file;
            let source = input.source.as_deref().unwrap_or_default();
            input.file.as_ref().is_some_and(is_shared)
                && (code.sources.is_empty() || code.sources.contains(source))
        };
        let mut add = |input: &Input, other: &Files, how: &str| {
            // A tag that is new on one side makes the file code there.
            if let Some(file) = &input.file
                && other.is_code(file)
                && self.now.all_of(file) == self.before.all_of(file)
            {
                return;
            }
            if input.kind == Kind::Code || is_ambiguous(input) {
                return;
            }
            let (file, line) = match (&input.file, how) {
                (Some(file), GONE) if !self.now.exists(file) => (file.as_str(), 1),
                (Some(file), _) => (file.as_str(), input.line.max(1)),
                (None, _) => (test.file.as_str(), test.line),
            };
            let way = input.way();
            let part = Part::new(What::Input, file, line);
            let part = part.saying(&format!("{} {how}", input.describe()));
            found.parts.push(match way.len() > 1 {
                true => part.on(way),
                false => part,
            });
        };
        for input in now.iter().filter(|input| !is_in(before, input)) {
            let was_there = before.iter().any(|other| other.key() == input.key());
            let how = if was_there { "changed" } else { "is new" };
            add(input, self.before, how);
        }
        for input in before.iter().filter(|input| !is_in(now, input)) {
            if !now.iter().any(|other| other.key() == input.key()) {
                add(input, self.now, GONE);
            }
        }
    }
}

const GONE: &str = "is not used any more";
