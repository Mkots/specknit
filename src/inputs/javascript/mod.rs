//! What JavaScript and TypeScript lead to.
//!
//! `module` reads the declarations and imports of a file, `resolve` finds the
//! file behind an import, and `settings` what the runner loads on its own.

mod module;
mod resolve;
mod settings;

use std::collections::BTreeSet;

pub(super) use module::Module;
use module::{Export, Load, Part};
use resolve::Target;

use super::files::{name_of, parent};
use super::{Content, Doubt, Files, Input, Kind, Node, Step};
use crate::runners::js_tests;

const SUITES: [&str; 4] = ["describe", "suite", "test", "it"];

/// How to say what the source does not.
fn declare(file: &str) -> String {
    format!("name its files in [[scenarios.inputs]] of specknit.toml, with `of = [\"{file}\"]`")
}

// [impl:review-inputs/fr-003#1]
impl Files {
    pub(super) fn javascript_test(&self, file: &str, line: usize) -> Step {
        let mut step = Step::default();
        let content = self.content(file);
        let Content::JavaScript(module) = &*content else {
            return step;
        };
        let text = self.text(file).unwrap_or_default();
        let language = js_tests::language(file.as_ref());
        let around = language.ok_or_else(String::new);
        let around = around.and_then(|language| {
            let around = js_tests::surroundings(&text, &language, Some(line))?;
            let test = Part::of(&text, &language, std::slice::from_ref(&around.test))?;
            let mut suites = Vec::new();
            let mut path: Vec<String> = Vec::new();
            for suite in around.enclosing {
                path.push(suite.title);
                let head = std::slice::from_ref(&suite.head);
                let head = Part::of(&text, &language, head)?;
                let mut places = suite.others;
                // a table of cases or the values of a loop, but not `describe(`
                if head
                    .names
                    .iter()
                    .any(|name| !SUITES.contains(&name.as_str()))
                {
                    places.insert(0, suite.head);
                }
                suites.push((path.join(" > "), Part::of(&text, &language, &places)?));
            }
            Ok((test, suites))
        });
        let (test, suites) = match around {
            Ok(around) => around,
            Err(message) => {
                step.doubts.push(Doubt {
                    file: file.to_string(),
                    line,
                    message,
                });
                return step;
            }
        };
        self.follow(file, module, &test, &mut step);
        for (title, part) in suites.iter().filter(|(_, part)| !part.is_empty()) {
            step.inputs.push(Input::part(
                Kind::Statements,
                file,
                &format!("around the tests in \"{title}\""),
                part.source.clone(),
                part.first_line,
            ));
            self.follow(file, module, part, &mut step);
        }
        step.next.push(Node::Load(file.to_string()));
        if test.has_snapshots {
            self.add_snapshots(file, &mut step);
        }
        self.add_settings(file, module, &mut step);
        step
    }

    /// What a runner has for a file with tests: snapshots and settings.
    pub(super) fn add_for_runner(&self, file: &str, module: &Module, step: &mut Step) {
        self.add_snapshots(file, step);
        self.add_settings(file, module, step);
    }

    pub(super) fn javascript_step(&self, node: &Node, module: &Module) -> Step {
        let mut step = Step::default();
        let file = node.file();
        match node {
            Node::Name(_, name) => self.name(file, module, name, &mut step),
            Node::Export(_, name) => {
                step.next.push(Node::Load(file.to_string()));
                let mut seen = BTreeSet::new();
                match self.export(file, name, &mut seen) {
                    Some(found) => step.next.push(found),
                    // such as `module.exports`
                    None => step.next.push(Node::Whole(file.to_string())),
                }
            }
            Node::Load(_) => {
                let part = &module.statements;
                if !part.is_empty() {
                    step.inputs.push(Input::part(
                        Kind::Statements,
                        file,
                        "statements of the file",
                        part.source.clone(),
                        part.first_line,
                    ));
                }
                self.follow(file, module, part, &mut step);
                for (specifier, line) in &module.effects {
                    self.import(file, *line, specifier, None, &mut step);
                }
            }
            Node::Whole(_) | Node::Named(_) => {
                step.inputs.push(Input::file(file, &module.whole.source));
                self.add_loads(file, &module.whole, &mut step);
                self.add_options(file, &mut step);
                for (specifier, name, line) in module.sources() {
                    self.import(file, line, specifier, name, &mut step);
                }
            }
        }
        step
    }

    /// A name at the top level of a file.
    fn name(&self, file: &str, module: &Module, name: &str, step: &mut Step) {
        if module.declared(name).next().is_some() {
            let parts = module
                .declared(name)
                .map(|part| (part.source.as_str(), part.first_line));
            step.inputs.push(Input::declaration(file, name, parts));
        }
        for part in module.declared(name) {
            self.follow(file, module, part, step);
        }
        if let Some((specifier, imported, line)) = module.imports.get(name) {
            self.import(file, *line, specifier, imported.as_deref(), step);
        }
    }

    /// Where a module gets what it exports as `name`. `None` if it does not
    /// say that it has it.
    fn export(&self, file: &str, name: &str, seen: &mut BTreeSet<String>) -> Option<Node> {
        if !seen.insert(file.to_string()) {
            return None;
        }
        let content = self.content(file);
        let Content::JavaScript(module) = &*content else {
            return None;
        };
        // Code under test is where the walk ends, whatever is in it.
        if seen.len() > 1 && self.is_code(file) {
            let has = module.exports.contains_key(name);
            return has.then(|| Node::Whole(file.to_string()));
        }
        match module.exports.get(name) {
            Some(Export::Local(local)) => {
                return Some(Node::Name(file.to_string(), local.clone()));
            }
            Some(Export::From(specifier, imported)) => {
                return match (self.resolve(file, specifier), imported) {
                    (Target::File(target), Some(imported)) => {
                        Some(Node::Export(target, imported.clone()))
                    }
                    (Target::File(target), None) => Some(Node::Whole(target)),
                    _ => Some(Node::Name(file.to_string(), name.to_string())),
                };
            }
            None if name == "default" => return None,
            None => {}
        }
        module.stars.iter().find_map(|(specifier, _)| {
            let Target::File(target) = self.resolve(file, specifier) else {
                return None;
            };
            self.export(&target, name, seen)
                .map(|_| Node::Export(target, name.to_string()))
        })
    }

    /// Everything that a part of a file names.
    fn follow(&self, file: &str, module: &Module, part: &Part, step: &mut Step) {
        let known = part.names.iter().filter(|name| module.has(name));
        step.next
            .extend(known.map(|name| Node::Name(file.to_string(), name.clone())));
        self.add_loads(file, part, step);
    }

    /// What a part of a file loads without an import statement.
    fn add_loads(&self, file: &str, part: &Part, step: &mut Step) {
        let mut doubt = |line: usize, message: String| {
            step.doubts.push(Doubt {
                file: file.to_string(),
                line,
                message,
            });
        };
        let mut next = Vec::new();
        for (load, line) in &part.loads {
            match load {
                Load::Module(specifier) => {
                    let mut inner = Step::default();
                    self.import(file, *line, specifier, None, &mut inner);
                    next.push(inner);
                }
                Load::Computed(source) => doubt(
                    *line,
                    format!("only a run knows what `{source}` loads; {}", declare(file)),
                ),
                Load::Glob(patterns) => match self.glob(file, patterns) {
                    Some(files) => next.push(Step {
                        next: files.into_iter().map(Node::Whole).collect(),
                        ..Step::default()
                    }),
                    None => doubt(
                        *line,
                        format!(
                            "the patterns of `import.meta.glob` are not understood; {}",
                            declare(file)
                        ),
                    ),
                },
                Load::Mock(specifier) => next.push(Step {
                    next: self.mock_of(file, specifier).map(Node::Whole).collect(),
                    ..Step::default()
                }),
                Load::Path(path) => next.push(Step {
                    next: self
                        .data_at(file, path)
                        .map(Node::Whole)
                        .into_iter()
                        .collect(),
                    ..Step::default()
                }),
            }
        }
        for mut inner in next {
            step.inputs.append(&mut inner.inputs);
            step.next.append(&mut inner.next);
            step.doubts.append(&mut inner.doubts);
        }
    }

    /// An import of `name`, or of everything.
    fn import(
        &self,
        file: &str,
        line: usize,
        specifier: &str,
        name: Option<&str>,
        step: &mut Step,
    ) {
        match self.resolve(file, specifier) {
            Target::File(target) => step.next.push(match name {
                Some(name) if js_tests::language(target.as_ref()).is_some() => {
                    Node::Export(target, name.to_string())
                }
                _ => Node::Whole(target),
            }),
            Target::Package(name) => step.inputs.push(Input::package(&name)),
            Target::Builtin => {}
            Target::Unknown(reason) => step.doubts.push(Doubt {
                file: file.to_string(),
                line,
                message: format!(
                    "the import \"{specifier}\" {reason}; repair it, or {}",
                    declare(file)
                ),
            }),
        }
    }

    /// A path in a string, if there is such a file. One that Git ignores is
    /// what a run leaves behind and no input.
    fn data_at(&self, file: &str, path: &str) -> Option<String> {
        let dir = parent(file);
        let package = self.package_dir(dir);
        [dir, package, ""]
            .into_iter()
            .filter_map(|dir| self.join(dir, path))
            .find(|path| self.listed().binary_search(path).is_ok() && path != file)
    }

    /// What the runner compares with, if the test asks for it.
    fn add_snapshots(&self, file: &str, step: &mut Step) {
        let (dir, name) = (parent(file), name_of(file));
        let of_vitest = super::files::below(dir, &format!("__snapshots__/{name}.snap"));
        let of_playwright = format!("{file}-snapshots/");
        let listed = self.listed().iter();
        let found = listed.filter(|path| **path == of_vitest || path.starts_with(&of_playwright));
        step.next
            .extend(found.map(|path| Node::Whole(path.clone())));
    }
}
