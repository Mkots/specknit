//! What JavaScript and TypeScript lead to.
//!
//! `resolve` finds the file behind an import, and `settings` what the runner
//! loads on its own.

mod resolve;
pub(super) mod settings;

use std::collections::BTreeSet;
use std::ops::Range;

use resolve::Target;

use super::files::{name_of, parent};
use super::{Content, Doubt, Files, Import, Input, Kind, Node, Step};
use crate::runners::js_tests::surroundings;
use crate::sources::javascript::language;
use crate::sources::javascript::module::{Export, Load, Module, Part};

const SUITES: [&str; 4] = ["describe", "suite", "test", "it"];

/// How to say what the source does not.
fn declare(file: &str) -> String {
    format!("name its files in [[scenarios.inputs]] of specknit.toml, with `of = [\"{file}\"]`")
}

// [impl:review-inputs/fr-003#1]
impl Files {
    pub(super) fn javascript_test(&self, file: &str, line: usize) -> Step {
        let mut step = Step::default();
        let source = self.source(file);
        let Ok(script) = source.script() else {
            return step;
        };
        let module = &script.module;
        let part = |places: &[Range<usize>]| module.part_at(places);
        let around = surroundings(&script.entries, line).map(|around| {
            let test = part(std::slice::from_ref(&around.test));
            let mut suites = Vec::new();
            let mut path: Vec<String> = Vec::new();
            for suite in around.enclosing {
                path.push(suite.title);
                let head = part(std::slice::from_ref(&suite.head));
                let mut places = suite.others;
                // a table of cases or the values of a loop, but not `describe(`
                if head
                    .names
                    .iter()
                    .any(|name| !SUITES.contains(&name.as_str()))
                {
                    places.insert(0, suite.head);
                }
                suites.push((path.join(" > "), part(&places)));
            }
            (test, suites)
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
                // `export { a as b }` can change like an import.
                match module.exports.get(name) {
                    Some(Export::From(specifier, original)) => {
                        self.note(&mut step, || {
                            let name = format!("export {name}");
                            self.origin(file, 1, &name, specifier, original.clone())
                        });
                    }
                    Some(Export::Local(local)) => self.note(&mut step, || Import {
                        file: file.to_string(),
                        name: format!("export {name}"),
                        from: file.to_string(),
                        original: Some(local.clone()),
                        written: String::new(),
                        line: 1,
                    }),
                    None => {}
                }
                let mut seen = BTreeSet::new();
                match self.export(file, name, &mut seen) {
                    Some(found) => step.next.push(found),
                    // such as `module.exports`
                    None => step.next.push(Node::Whole(file.to_string())),
                }
            }
            Node::Load(_) => {
                let part = module.statements();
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
                step.inputs.push(Input::file(file, &module.whole().source));
                self.add_loads(file, module.whole(), &mut step);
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
            self.note(step, || {
                self.origin(file, *line, name, specifier, imported.clone())
            });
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

    /// Whether what `file` would import as `name` exists, as far as the source
    /// says it. `None` for what is no source of the project.
    pub(crate) fn offers(&self, file: &str, specifier: &str, name: &str) -> Option<bool> {
        match self.resolve(file, specifier) {
            Target::File(target) if language(target.as_ref()).is_some() => {
                Some(self.export(&target, name, &mut BTreeSet::new()).is_some())
            }
            Target::File(_) => Some(true),
            Target::Unknown(_) => Some(false),
            Target::Package(_) | Target::Builtin => None,
        }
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

    /// Where a name comes from, with the file instead of how it is written.
    fn origin(
        &self,
        file: &str,
        line: usize,
        name: &str,
        specifier: &str,
        original: Option<String>,
    ) -> Import {
        let from = match self.resolve(file, specifier) {
            Target::File(target) => target,
            _ => specifier.to_string(),
        };
        Import {
            file: file.to_string(),
            name: name.to_string(),
            from,
            original,
            written: specifier.to_string(),
            line,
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
                Some(name) if language(target.as_ref()).is_some() => {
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
