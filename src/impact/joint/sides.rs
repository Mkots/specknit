//! What changed in the implementation of a requirement, and what in a test.

use std::collections::BTreeSet;

use super::report::{Part, What};
use crate::bindings::Relation;
use crate::error::Result;
use crate::inputs::{Doubt, Files, Import, Input, Inputs, Kind, Place};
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
    /// The files that only a binding makes part of it.
    bound: BTreeSet<String>,
    /// The fingerprints of the declarations that changed, on both sides.
    sources: BTreeSet<String>,
}

/// What a changed input belongs to.
enum Role {
    Code,
    Test,
    Either,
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
                found.bound.insert(bound.file.clone());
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
            if let (Some(Place::Elsewhere(files)), Some(Place::Elsewhere(earlier))) = places() {
                self.module(new, files, earlier, found);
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
            (Some(Place::Elsewhere(files)), Some(Place::Elsewhere(earlier))) => {
                self.module(new, files, earlier, found);
            }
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

    /// The files of a module that is declared somewhere else, on both sides.
    fn module(
        &self,
        link: &Link,
        now: Option<BTreeSet<String>>,
        before: Option<BTreeSet<String>>,
        found: &mut Implementation,
    ) {
        let (Some(now), Some(before)) = (now, before) else {
            let place = format!("{}:{}", link.file, link.line);
            let reason = "it is not known which files the module has";
            found.unknown.push(format!("{place}: {reason}"));
            return;
        };
        for path in now.union(&before).filter(|path| self.is_changed(path)) {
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
        let first = now.map_or(new.line, |(_, line)| line);
        let inputs = self.now.of_test_with_imports(&new.file, first);
        let start = before.map_or(old.line, |(_, line)| line);
        let earlier = self.before.of_test_with_imports(&old.file, start);
        self.add_imports(&inputs, &earlier, (old, new), &mut found);
        self.add_inputs(&inputs.list, &earlier.list, (new, first), code, &mut found);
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

    /// Names that stand for something else now.
    fn add_imports(
        &self,
        now: &Inputs,
        before: &Inputs,
        (old, new): (&Link, &Link),
        found: &mut Test,
    ) {
        let named = |all: &Inputs, file: &str, name: &str| -> Vec<Import> {
            let named = all.imports.iter();
            let named = named.filter(|import| import.file == file && import.name == name);
            named.cloned().collect()
        };
        let mut seen = BTreeSet::new();
        for import in &now.imports {
            if !seen.insert((&import.file, &import.name)) {
                continue;
            }
            let earlier = match import.file == new.file {
                true => &old.file,
                false => &import.file,
            };
            let is_moved = *earlier != import.file;
            let before = named(before, earlier, &import.name);
            let now = named(now, &import.file, &import.name);
            let is_same = |a: &Import, b: &Import| {
                // The base need not have the file that it leads to.
                let is_written = !is_moved && a.written == b.written;
                let has_moved = self.before.exists(&a.from) && !self.now.exists(&a.from);
                a.original == b.original && (a.from == b.from || is_written || has_moved)
            };
            let is_new = |b: &Import| !before.iter().any(|a| is_same(a, b));
            let is_gone = |a: &Import| !now.iter().any(|b| is_same(a, b));
            if before.is_empty() || !(now.iter().any(is_new) || before.iter().any(is_gone)) {
                continue;
            }
            let part = Part::new(What::Input, &import.file, import.line);
            let what = match import.name.strip_prefix("export ") {
                Some(name) => format!("the export `{name}` is something else"),
                None => format!("the import `{}` is something else", import.name),
            };
            found.parts.push(part.with_id(&new.id).saying(&what));
        }
    }

    /// What the test relies on and has another content, or is only on one side.
    fn add_inputs(
        &self,
        now: &[Input],
        before: &[Input],
        (test, start): (&Link, usize),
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
        let is_beside = self.now.is_for_tests(&test.file, start);
        let role = |input: &Input, side: &Files| {
            let Some(file) = input.file.as_ref() else {
                return Role::Test;
            };
            if input.kind == Kind::Code || code.bound.contains(file) {
                return Role::Code;
            }
            if *file != test.file {
                // A file of a tagged module has no tag of its own.
                return match code.files.contains(file) {
                    true => Role::Code,
                    false => Role::Test,
                };
            }
            if !code.files.contains(file) {
                return Role::Test;
            }
            let source = input.source.as_deref().unwrap_or_default();
            match side.is_for_tests(file, input.line) {
                true => Role::Test,
                false if is_beside || code.sources.contains(source) => Role::Code,
                false if code.sources.is_empty() => Role::Either,
                false => Role::Test,
            }
        };
        let mut add = |input: &Input, (side, other): (&Files, &Files), how: &str| {
            // The base has no pictures and nothing that Git ignores. Whether a
            // test begins to use a file is said by its source and its imports.
            if input
                .file
                .as_ref()
                .is_some_and(|file| !self.is_changed(file))
            {
                return;
            }
            // A tag that is new on one side makes the file code there.
            if let Some(file) = &input.file
                && other.is_code(file)
                && self.now.all_of(file) == self.before.all_of(file)
            {
                return;
            }
            match role(input, side) {
                Role::Code => return,
                Role::Either => {
                    let what = input.describe();
                    found
                        .unknown
                        .push(format!("{what} can belong to the code or to the test"));
                    return;
                }
                Role::Test => {}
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
            add(input, (self.now, self.before), how);
        }
        for input in before.iter().filter(|input| !is_in(now, input)) {
            if !now.iter().any(|other| other.key() == input.key()) {
                add(input, (self.before, self.now), GONE);
            }
        }
    }
}

const GONE: &str = "is not used any more";
