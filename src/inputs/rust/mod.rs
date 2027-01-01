//! What Rust leads to: single items, by the names that occur in the test and
//! in the items that it uses.
//!
//! Names are not enough where a macro or a glob can hide one. Such a module
//! counts as a whole, so that no change gets lost. The other things that are
//! used without being named are looked for in the whole crate: implementations
//! of a type or a trait, and macros.

mod crates;
mod source;

use std::collections::BTreeSet;

use syn::Item;
use syn::spanned::Spanned;

use super::files::parent;
use super::{Content, Doubt, Files, Import, Input, Node, Step};
pub(super) use crates::{Crate, Homes, Trees};
pub use source::Source;
use source::{Include, Part, Path, Said, on};

fn joined(inside: &[String], name: &str) -> String {
    on(inside, name).join("::")
}

/// A path of a `use`, and when it is there.
fn written(part: &Part, path: &[String]) -> String {
    [path.join("::"), part.conditions.concat()].concat()
}

/// The name that a path of a `use` gives, or `*`.
fn alias(path: &[String]) -> &str {
    match path {
        [.., module, last] if last == "self" => module,
        [.., last] => last.strip_prefix("as ").unwrap_or(last),
        [] => "",
    }
}

/// A path of a `use` without the new name.
fn target(path: &[String]) -> &[String] {
    match path {
        [target @ .., last] if last.starts_with("as ") => self::target(target),
        [target @ .., last] if last == "self" && !target.is_empty() => target,
        _ => path,
    }
}

/// From where a path is looked at.
#[derive(Clone, Copy)]
struct Here<'a> {
    file: &'a str,
    /// The file of the test.
    start: &'a str,
    /// The module in the file.
    scope: &'a [String],
}

impl<'a> Here<'a> {
    fn at(file: &'a str, start: &'a str, scope: &'a [String]) -> Self {
        Self { file, start, scope }
    }

    /// Whether this is in the module, or in one inside of it.
    fn is_in(&self, file: &str, module: &[String]) -> bool {
        file == self.file && self.scope.starts_with(module)
    }
}

/// Where a path leads.
enum Place {
    /// A file, the module in it, and what is left of the path.
    Module(String, Path, Path),
    Package(String),
    Missing(String),
    /// The standard library, a type, a variable.
    Nowhere,
}

// [impl:review-inputs/fr-004#2]
impl Files {
    pub(super) fn rust_test(&self, file: &str, line: usize) -> Step {
        let mut step = Step::default();
        let content = self.content(file);
        let Content::Rust(source) = &*content else {
            return step;
        };
        let parts = source.items.iter();
        let mut tests: Vec<&Part> = parts
            .filter(|part| part.first_line <= line && line <= part.last_line)
            .collect();
        if tests.is_empty() {
            // the tag is at a module: every test in it
            let file = self.source(file);
            let inside = file.rust().ok();
            let inside = inside.and_then(|rust| module_at(&rust.tree.items, line));
            let inside = inside.unwrap_or_default();
            let parts = source.items.iter();
            tests = parts
                .filter(|part| part.inside.starts_with(&inside))
                .collect();
        }
        for test in &tests {
            self.follow_rust(file, file, source, test, &mut step);
        }
        // Its own source is what the review is about.
        step.next.retain(|node| match node {
            Node::Name(other, name) if other == file => {
                !tests.iter().any(|test| test.is_named(name))
            }
            _ => true,
        });
        let nextest = ".config/nextest.toml".to_string();
        if self.exists(&nextest) {
            step.next.push(Node::Whole(nextest));
        }
        step
    }

    pub(super) fn rust_step(&self, node: &Node, source: &Source, start: &str) -> Step {
        let mut step = Step::default();
        let file = node.file();
        if let Node::Name(_, name) = node {
            if file != start && source.is_open {
                step.next.push(Node::Whole(file.to_string()));
                return step;
            }
            self.follow_name(file, start, source, name, &mut step);
            return step;
        }
        // The test is in this file, and its review is about the test itself.
        if file == start && !matches!(node, Node::Named(_)) {
            return step;
        }
        step.inputs.push(Input::file(file, source.whole()));
        for part in &source.items {
            let said = self.said(file, start, part, &mut step);
            self.follow_paths(file, start, part, &said, &mut step);
        }
        step
    }

    /// What a module has under a name: its items, and what it only passes on.
    fn follow_name<'a>(
        &self,
        file: &str,
        start: &str,
        source: &'a Source,
        name: &str,
        step: &mut Step,
    ) {
        let (inside, last) = name.rsplit_once("::").unwrap_or(("", name));
        let parts = source.items.iter().filter(|part| {
            let is_about = || part.subjects.is_empty() || part.subjects.contains(last);
            !part.is_use && part.is_named(name) && (file == start || is_about())
        });
        let mut parts: Vec<&'a Part> = parts.collect();
        if file != start {
            // a variant, or a function of a trait
            let other = |part: &&'a Part| -> Option<&'a str> {
                let known = part.implemented.as_deref();
                known.filter(|known| *known != last)
            };
            let known: BTreeSet<&str> = parts.iter().filter_map(other).collect();
            let outer = name.strip_suffix(last).unwrap_or_default();
            let nodes = known.iter().map(|known| outer.to_string() + known);
            let nodes = nodes.map(|known| Node::Name(file.to_string(), known));
            step.next.extend(nodes);
            parts.retain(|part| other(part).is_none());
            if parts.is_empty() && !known.is_empty() {
                return;
            }
        }
        let mut sources: Vec<(String, usize)> = Vec::new();
        for part in &parts {
            sources.push((part.source.clone(), part.first_line));
            if file != start {
                let conditions = part.conditions.iter().cloned();
                sources.extend(conditions.map(|text| (text, part.first_line)));
            }
            let imported = self.follow_rust(file, start, source, part, step);
            // The same source means something else with another import.
            if file != start {
                sources.extend(imported.into_iter().map(|path| (path, part.first_line)));
            }
            if let Some(name) = &part.implemented {
                self.follow_implementations(file, start, name, step);
            }
        }
        if file != start {
            let uses = source.items.iter().filter(|part| part.is_use);
            let uses = uses.filter(|part| part.inside.join("::") == inside);
            let passed = uses.flat_map(|part| part.said.paths.iter().map(move |path| (part, path)));
            let (globs, named): (Vec<_>, Vec<_>) =
                passed.partition(|(_, path)| path.last().is_some_and(|last| last == "*"));
            let named = named.into_iter().filter(|(_, path)| alias(path) == last);
            let mut passed: Vec<_> = named.collect();
            if parts.is_empty() && passed.is_empty() {
                // Nobody can tell which one has it.
                passed = globs;
            }
            for (part, path) in passed {
                let here = Here::at(file, start, &part.inside);
                let is_there = if alias(path) == "*" {
                    let said = Said::only(last);
                    let mut seen = BTreeSet::new();
                    self.follow_glob(here, path, &said, &mut seen, step)
                } else {
                    self.follow_path(here, path, step);
                    true
                };
                if is_there {
                    sources.push((written(part, path), part.first_line));
                }
            }
        }
        if let Some((_, line)) = sources.first().filter(|_| file != start) {
            // a module can be there or not, and with it all that it has
            let line = *line;
            let around = self.conditions_of(file).into_iter();
            sources.extend(around.map(|text| (text, line)));
        }
        if !sources.is_empty() {
            let sources = sources.iter().map(|(text, line)| (text.as_str(), *line));
            step.inputs.push(Input::declaration(file, name, sources));
        } else if file != start && !self.follow_macro(file, start, last, step) {
            step.next.push(Node::Whole(file.to_string()));
        }
    }

    /// The implementations of a type or a trait, wherever the crate has them.
    fn follow_implementations(&self, file: &str, start: &str, name: &str, step: &mut Step) {
        let Some((at, _)) = self.crate_of(file, start) else {
            return;
        };
        let tree = self.tree(at);
        let spots = self.index(&tree).impls.get(name).into_iter().flatten();
        // In the file of the test, its names say what counts. Code under test
        // counts by its place, and only if something leads there.
        let spots = spots.filter(|(other, _)| other != start && !self.is_code(other));
        let nodes = spots.map(|(other, path)| Node::Name(other.clone(), path.join("::")));
        step.next.extend(nodes);
    }

    /// The macros with a name in the crate of a file. `false` if it has none.
    fn follow_macro(&self, file: &str, start: &str, name: &str, step: &mut Step) -> bool {
        let found = self.macros(file, start, name);
        let nodes = found.iter();
        let nodes = nodes.map(|(other, path)| Node::Name(other.clone(), path.join("::")));
        step.next.extend(nodes);
        !found.is_empty()
    }

    fn macros(&self, file: &str, start: &str, name: &str) -> BTreeSet<(String, Path)> {
        let Some((at, _)) = self.crate_of(file, start) else {
            return BTreeSet::new();
        };
        let tree = self.tree(at);
        let found = self.index(&tree).macros.get(name);
        found.cloned().unwrap_or_default()
    }

    /// The names in an item, with those that the macros of the project put there.
    fn said(&self, file: &str, start: &str, part: &Part, step: &mut Step) -> Said {
        let mut said = part.said.clone();
        let mut seen = BTreeSet::new();
        let mut open: Vec<Path> = said.calls.iter().cloned().collect();
        while let Some(call) = open.pop() {
            let Some(name) = call.last().cloned() else {
                continue;
            };
            // without a path it can come from a module around this one, or from a `use`
            let mut homes = BTreeSet::from([file.to_string()]);
            if let Place::Module(found, ..) = self.place(Here::at(file, start, &part.inside), &call)
            {
                homes.insert(found);
            }
            let content = self.content(file);
            if let Content::Rust(source) = &*content {
                let uses = source.items.iter().filter(|other| other.is_use);
                for other in uses.filter(|other| part.inside.starts_with(&other.inside)) {
                    let paths = other.said.paths.iter();
                    for path in paths.filter(|path| [name.as_str(), "*"].contains(&alias(path))) {
                        let place = self.place(Here::at(file, start, &other.inside), path);
                        if let Place::Module(found, ..) = place {
                            homes.insert(found);
                        }
                    }
                }
            }
            let spots = homes
                .iter()
                .flat_map(|home| self.macros(home, start, &name));
            for (home, path) in spots.collect::<BTreeSet<_>>() {
                if !seen.insert((home.clone(), name.clone())) {
                    continue;
                }
                let node = path.join("::");
                if !self.is_tested(&home, &path[..path.len() - 1], start) {
                    step.next.push(Node::Name(home.clone(), node.clone()));
                }
                if home != start && self.is_code(&home) {
                    continue;
                }
                let content = self.content(&home);
                if let Content::Rust(source) = &*content {
                    for found in source.items.iter().filter(|it| it.is_named(&node)) {
                        open.extend(found.said.calls.iter().cloned());
                        said.add(&found.said);
                    }
                }
            }
        }
        said
    }

    /// Everything that an item names, and the paths of the `use` that it needs
    /// for that.
    fn follow_rust(
        &self,
        file: &str,
        start: &str,
        source: &Source,
        part: &Part,
        step: &mut Step,
    ) -> BTreeSet<String> {
        let mut imported = BTreeSet::new();
        let said = self.said(file, start, part, step);
        // What is outside of its modules in a file with code is that code.
        let least = usize::from(self.is_code(file));
        let scopes = (least..=part.inside.len()).rev();
        let scopes: Vec<&[String]> = scopes.map(|length| &part.inside[..length]).collect();
        for scope in scopes {
            let here = Here::at(file, start, scope);
            let parts = source.items.iter().filter(|other| other.inside == *scope);
            for other in parts {
                if other.is_use {
                    for path in &other.said.paths {
                        let name = alias(path);
                        let is_named = name == "*" || name == "_" || said.mentions.contains(name);
                        // a trait can be used without its name
                        let is_needed = is_named
                            || (name.starts_with(char::is_uppercase)
                                && self.may_be_trait(here, path, &said));
                        if !is_needed {
                            continue;
                        }
                        if is_named {
                            imported.insert(written(other, path));
                        }
                        if file == start {
                            self.note(step, || self.used(here, path, other.first_line));
                        }
                        self.follow_use(here, path, &said, step);
                    }
                    continue;
                }
                let names: Vec<String> = if file == start {
                    let names = other.names.intersection(&said.mentions);
                    names.cloned().collect()
                } else {
                    other.taken_by(&said)
                };
                let nodes = names
                    .iter()
                    .map(|name| Node::Name(file.to_string(), joined(scope, name)));
                step.next.extend(nodes);
            }
        }
        self.follow_paths(file, start, part, &said, step);
        imported
    }

    /// Where a `use` leads. Of a module, only what is taken from it counts.
    fn follow_use(&self, here: Here, path: &[String], said: &Said, step: &mut Step) {
        let name = alias(path);
        let target = target(path);
        if name == "*" {
            let mut seen = BTreeSet::new();
            self.follow_glob(here, path, said, &mut seen, step);
            return;
        }
        let is_module = matches!(
            self.place(here, target),
            Place::Module(_, _, rest) if rest.is_empty()
        );
        if !is_module || said.opened.contains(name) {
            self.follow_path(here, path, step);
            return;
        }
        for other in said.paths.iter().filter(|other| other[0] == name) {
            let whole = [target, &other[1..]].concat();
            self.follow_path(here, &whole, step);
        }
    }

    /// What is taken from a module by a `use` of everything in it. All of it
    /// counts if a macro can hide something there. `false` if the module has
    /// nothing under the names.
    fn follow_glob(
        &self,
        here: Here,
        path: &[String],
        said: &Said,
        seen: &mut BTreeSet<(String, Path)>,
        step: &mut Step,
    ) -> bool {
        let Place::Module(found, inside, rest) = self.place(here, path) else {
            self.follow_path(here, path, step);
            return true;
        };
        // The modules around this one are looked at anyway.
        if here.is_in(&found, &inside) || !seen.insert((found.clone(), inside.clone())) {
            return false;
        }
        let content = self.content(&found);
        let source = match &*content {
            Content::Rust(source) if rest.len() == 1 => source,
            _ => {
                self.follow_path(here, path, step);
                return true;
            }
        };
        if found != here.start && (source.is_open || self.is_code(&found)) {
            step.next.push(Node::Whole(found));
            return true;
        }
        if self.is_tested(&found, &inside, here.start) {
            return false;
        }
        // What a module only uses itself is there for those inside of it.
        let is_outside = !matches!(path[0].as_str(), "crate" | "super" | "self");
        let there = Here::at(&found, here.start, &inside);
        let before = step.next.len();
        let mut is_found = false;
        for part in source.items.iter().filter(|part| part.inside == inside) {
            if part.is_use {
                if is_outside && part.is_private {
                    continue;
                }
                for path in &part.said.paths {
                    let name = alias(path);
                    if name == "*" {
                        is_found |= self.follow_glob(there, path, said, seen, step);
                    } else if said.mentions.contains(name)
                        || (name.starts_with(char::is_uppercase)
                            && self.may_be_trait(there, path, said))
                    {
                        step.next
                            .push(Node::Name(found.clone(), joined(&inside, name)));
                    }
                }
                continue;
            }
            let names = part.taken_by(said).into_iter();
            let nodes = names.map(|name| Node::Name(found.clone(), joined(&inside, &name)));
            step.next.extend(nodes);
        }
        // `child::item`, where the glob gives the name of the child
        let module = &path[..path.len() - 1];
        let opened = said.opened.iter().map(std::slice::from_ref);
        for other in said.paths.iter().map(Vec::as_slice).chain(opened) {
            let whole = [module, other].concat();
            if let Place::Module(other, below, _) = self.place(here, &whole)
                && (&other, &below) != (&found, &inside)
            {
                self.follow_path(here, &whole, step);
            }
        }
        is_found || step.next.len() > before
    }

    /// What a path of a `use` gives a name to.
    fn used(&self, here: Here, path: &[String], line: usize) -> Import {
        let last = path.last().map(String::as_str).unwrap_or_default();
        let (from, original) = match self.place(here, path) {
            Place::Module(found, inside, rest) => (found, [inside, rest].concat()),
            _ => (path.join("::"), Vec::new()),
        };
        Import {
            file: here.file.to_string(),
            name: joined(here.scope, last.strip_prefix("as ").unwrap_or(last)),
            from,
            original: Some(original.join("::")),
            written: path.join("::"),
            line,
        }
    }

    /// What the modules around a file demand, where they declare it.
    pub(super) fn conditions_of(&self, file: &str) -> Vec<String> {
        let Some((at, path)) = self.crate_of(file, file) else {
            return Vec::new();
        };
        let tree = self.tree(at);
        let around = (1..=path.len()).filter_map(|length| tree.conditions.get(&path[..length]));
        around.flatten().cloned().collect()
    }

    /// The files of a module that is declared in a file, without those that only
    /// tests have. `None` if nobody can tell.
    pub(super) fn module_files(&self, file: &str, module: &[String]) -> Option<BTreeSet<String>> {
        let (at, base) = self.crate_of(file, file)?;
        let tree = self.tree(at);
        let path = [base.as_slice(), module].concat();
        if !tree.files.contains_key(&path) || tree.missing.keys().any(|m| m.starts_with(&path)) {
            return None;
        }
        let is_code = |found: &&Path| {
            let is_test = |test: &Path| test.len() > path.len() && found.starts_with(test);
            found.starts_with(&path) && !tree.tests.iter().any(is_test)
        };
        let paths = tree.files.keys().filter(is_code);
        Some(paths.map(|path| tree.files[path].clone()).collect())
    }

    /// Whether an import that is not named can matter, through a method of it.
    fn may_be_trait(&self, here: Here, path: &[String], said: &Said) -> bool {
        let Place::Module(found, inside, rest) = self.place(here, path) else {
            return true;
        };
        let content = self.content(&found);
        let (Content::Rust(source), Some(name)) = (&*content, rest.first()) else {
            return true;
        };
        let mut parts = source.items.iter().filter(|part| part.inside == inside);
        !parts.any(|part| {
            let is_unused = |functions| !source.is_open && !said.calls_any(functions);
            part.names.contains(name)
                && (part.is_type_or_value || part.methods.as_ref().is_some_and(is_unused))
        })
    }

    fn follow_paths(&self, file: &str, start: &str, part: &Part, said: &Said, step: &mut Step) {
        for path in &said.paths {
            self.follow_path(Here::at(file, start, &part.inside), path, step);
        }
        for (include, line) in &part.includes {
            let path = match include {
                Include::Beside(path) => self.join(parent(file), path),
                Include::Package(path) => {
                    let home = self.crate_of(file, start);
                    home.and_then(|(at, _)| self.join(&self.crates()[at].home, path))
                }
                Include::Computed => None,
            };
            match path.filter(|path| self.exists(path)) {
                Some(path) => step.next.push(Node::Whole(path)),
                None => step.doubts.push(Doubt {
                    file: file.to_string(),
                    line: *line,
                    message: format!(
                        "it is not known which file is included; name it in [[scenarios.inputs]] of specknit.toml, with `of = [\"{file}\"]`"
                    ),
                }),
            }
        }
    }

    fn follow_path(&self, here: Here, path: &[String], step: &mut Step) {
        match self.place(here, target(path)) {
            Place::Module(found, inside, rest) => {
                let name = rest.first().map(String::as_str).unwrap_or_default();
                if matches!(name, "" | "*") {
                    // The items of the modules around this one are found by their names.
                    if found != here.start && !here.is_in(&found, &inside) {
                        step.next.push(Node::Whole(found));
                    }
                } else if !self.is_tested(&found, &inside, here.start) {
                    step.next.push(Node::Name(found, joined(&inside, name)));
                }
            }
            Place::Package(name) => step.inputs.push(Input::package(&name)),
            Place::Missing(name) => step.doubts.push(Doubt {
                file: here.file.to_string(),
                line: 1,
                message: format!("the file of the module {name} does not exist"),
            }),
            Place::Nowhere => {}
        }
    }

    /// Whether this is the code around the unit tests in the file of the test.
    fn is_tested(&self, file: &str, inside: &[String], start: &str) -> bool {
        file == start && inside.is_empty() && self.is_code(file)
    }

    fn place(&self, here: Here, path: &[String]) -> Place {
        let Some((at, module)) = self.crate_of(here.file, here.start) else {
            return Place::Nowhere;
        };
        let home = &self.crates()[at];
        let mut tree = self.tree(at);
        let mut current: Path = module.iter().chain(here.scope).cloned().collect();
        let mut rest = path;
        let mut is_known = false;
        while let Some((first, others)) = rest.split_first() {
            match first.as_str() {
                "crate" if !is_known => current.clear(),
                "self" => {}
                "super" => {
                    current.pop();
                }
                _ => break,
            }
            is_known = true;
            rest = others;
        }
        if !is_known {
            let Some(first) = rest.first() else {
                return Place::Nowhere;
            };
            let child = on(&current, first);
            if !tree.files.contains_key(&child) && !tree.missing.contains_key(&child) {
                let mut crates = self.crates().iter();
                let library = crates.position(|other| {
                    other.library.as_deref() == Some(first)
                        && (other.home == home.home || home.dependencies.contains(first))
                });
                match library {
                    Some(other) => {
                        tree = self.tree(other);
                        current.clear();
                        rest = &rest[1..];
                    }
                    None if home.dependencies.contains(first) => {
                        return Place::Package(first.clone());
                    }
                    None => return Place::Nowhere,
                }
            }
        }
        while let Some((first, others)) = rest.split_first() {
            let child = on(&current, first);
            if let Some(name) = tree.missing.get(&child) {
                return Place::Missing(name.clone());
            }
            if !tree.files.contains_key(&child) {
                break;
            }
            current = child;
            rest = others;
        }
        let Some(found) = tree.files.get(&current) else {
            return Place::Nowhere;
        };
        // the part of the module path that is in the file
        let mut outer = current.len();
        while outer > 0 && tree.files.get(&current[..outer - 1]) == Some(found) {
            outer -= 1;
        }
        Place::Module(found.clone(), current.split_off(outer), rest.to_vec())
    }
}

/// The module with a body that starts at the line or is the next one after it.
fn module_at(items: &[Item], line: usize) -> Option<Path> {
    let item = items.iter().find(|item| item.span().end().line >= line)?;
    let Item::Mod(module) = item else {
        return None;
    };
    let name = vec![module.ident.to_string()];
    match &module.content {
        Some((brace, items)) if line > brace.span.open().start().line => {
            Some([name, module_at(items, line)?].concat())
        }
        _ => Some(name),
    }
}
