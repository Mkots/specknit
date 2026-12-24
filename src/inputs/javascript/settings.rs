//! What a runner loads because of its configuration.

use std::collections::{HashSet, VecDeque};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingIdentifier, Expression, IdentifierReference, ObjectExpression,
    ObjectProperty, ObjectPropertyKind, PropertyKey, StringLiteral, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;

use super::super::files::{ancestors, below, name_of, parent};
use super::resolve::Target;
use super::{Content, Doubt, Files, Module, Node, Step, declare};
use crate::runners::js_tests::language;
use crate::runners::js_tests::syntax::{Lines, constant, constant_template, parse, range};

const EXTENSIONS: [&str; 6] = ["ts", "mts", "cts", "js", "mjs", "cjs"];
/// Options whose value is a file that every test relies on.
const LOADED: [&str; 4] = [
    "setupFiles",
    "globalSetup",
    "globalTeardown",
    "snapshotSerializers",
];

/// Which runner a file with tests is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Runner {
    Vitest,
    Playwright,
}

// [impl:review-inputs/fr-010#1]
impl Files {
    /// The configuration for the tests in a file.
    pub(super) fn add_settings(&self, file: &str, module: &Module, step: &mut Step) {
        let runner = match self.is_for_playwright(file, module) {
            true => Runner::Playwright,
            false => Runner::Vitest,
        };
        for config in self.configs(parent(file), runner) {
            step.next.push(Node::Whole(config));
        }
    }

    /// What a file names, if it is a configuration.
    pub(super) fn add_options(&self, file: &str, step: &mut Step) {
        let is_for = |runner: &str| name_of(file).starts_with(runner);
        if is_for("vitest.") || is_for("vite.config.") || is_for("playwright.config.") {
            self.add_loaded(file, step);
        }
        if is_for("playwright.config.") {
            self.add_setup_projects(file, step);
        }
    }

    /// Whether `test` comes from Playwright, also through fixtures. The nearest
    /// runner counts.
    fn is_for_playwright(&self, file: &str, module: &Module) -> bool {
        let sources = |file: &str, module: &Module| -> Vec<Target> {
            let sources = module.sources();
            let targets = sources.map(|(specifier, _, _)| self.resolve(file, specifier));
            targets.collect()
        };
        let mut seen: HashSet<String> = HashSet::from([file.to_string()]);
        let mut open = VecDeque::from(sources(file, module));
        while let Some(target) = open.pop_front() {
            match target {
                Target::Package(name) if name == "@playwright/test" => return true,
                Target::Package(name) if name == "vitest" => return false,
                Target::File(target) if !self.is_code(&target) && seen.insert(target.clone()) => {
                    if let Content::JavaScript(module) = &*self.content(&target) {
                        open.extend(sources(&target, module));
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// The nearest configuration, and one above it that lists projects.
    fn configs(&self, dir: &str, runner: Runner) -> Vec<String> {
        let names: &[&str] = match runner {
            // Vitest reads that of Vite only without one of its own
            Runner::Vitest => &["vitest.config", "vite.config"],
            Runner::Playwright => &["playwright.config"],
        };
        let mut found: Vec<String> = Vec::new();
        for dir in ancestors(dir) {
            let mut files = names
                .iter()
                .flat_map(|name| EXTENSIONS.map(|end| below(dir, &format!("{name}.{end}"))));
            let Some(config) = files.find(|file| self.exists(file)) else {
                continue;
            };
            let has_projects = || {
                let text = self.text(&config).unwrap_or_default();
                text.contains("projects") || text.contains("workspace")
            };
            if found.is_empty() || (runner == Runner::Vitest && has_projects()) {
                found.push(config);
            }
        }
        if runner == Runner::Vitest {
            let workspaces = ancestors(dir).flat_map(|dir| {
                EXTENSIONS.map(|end| below(dir, &format!("vitest.workspace.{end}")))
            });
            found.extend(workspaces.filter(|file| self.exists(file)));
        }
        found
    }

    fn add_loaded(&self, config: &str, step: &mut Step) {
        let Some(text) = self.text(config) else {
            return;
        };
        let dir = parent(config);
        let lines = Lines::new(&text);
        options(&text, config, |name, value| {
            if !LOADED.contains(&name) {
                return;
            }
            let entries: Vec<_> = match value {
                Expression::ArrayExpression(entries) => {
                    let entries = entries.elements.iter();
                    let entries = entries.filter(|entry| !entry.is_elision());
                    let entries = entries.map(|it| (it.span(), it.as_expression()));
                    entries.collect()
                }
                _ => vec![(value.span(), Some(value))],
            };
            for (span, entry) in entries {
                let path = entry.and_then(path_in);
                let target = path.as_ref().and_then(|path| {
                    let base = self.join(dir, path)?;
                    self.find(&base)
                        .or_else(|| match self.resolve(config, path) {
                            Target::File(file) => Some(file),
                            _ => None,
                        })
                });
                let package = path
                    .as_ref()
                    .is_some_and(|path| matches!(self.resolve(config, path), Target::Package(_)));
                match target {
                    Some(target) => step.next.push(Node::Whole(target)),
                    None if package || entry.is_some_and(is_nothing) => {}
                    None => step.doubts.push(Doubt {
                        file: config.to_string(),
                        line: lines.at(span.start as usize),
                        message: format!(
                            "`{name}` does not say which file is loaded; {}",
                            declare(config)
                        ),
                    }),
                }
            }
        });
    }

    /// Playwright runs projects before others that depend on them. Which files
    /// they have is up to patterns, so the usual name decides.
    fn add_setup_projects(&self, config: &str, step: &mut Step) {
        let text = self.text(config).unwrap_or_default();
        let mut depends = false;
        options(&text, config, |name, _| depends |= name == "dependencies");
        if !depends {
            return;
        }
        let dir = parent(config);
        let listed = self.listed().iter();
        let setups = listed.filter(|file| {
            let inside = dir.is_empty() || file.starts_with(&format!("{dir}/"));
            inside && (name_of(file).contains(".setup.") || name_of(file).contains(".teardown."))
        });
        step.next
            .extend(setups.map(|file| Node::Whole(file.clone())));
    }

    /// The file behind an alias in the configuration of Vite.
    pub(super) fn alias(&self, dir: &str, specifier: &str) -> Option<String> {
        let mut configs = self.configs(dir, Runner::Vitest);
        configs.truncate(1);
        let config = configs.pop()?;
        let text = self.text(&config)?;
        let home = parent(&config);
        let mut aliases: Vec<(String, Option<String>)> = Vec::new();
        options(&text, &config, |name, value| {
            if name != "alias" {
                return;
            }
            let mut add = |find: String, replacement: &Expression| {
                aliases.push((find, path_in(replacement)));
            };
            match value {
                Expression::ObjectExpression(entries) => {
                    for entry in pairs(entries) {
                        add(key_of(&text, &entry.key), &entry.value);
                    }
                }
                Expression::ArrayExpression(entries) => {
                    for entry in &entries.elements {
                        let ArrayExpressionElement::ObjectExpression(entry) = entry else {
                            continue;
                        };
                        let field = |wanted: &str| {
                            let pair = pairs(entry).find(|pair| key_of(&text, &pair.key) == wanted);
                            pair.map(|pair| &pair.value)
                        };
                        if let (Some(find), Some(replacement)) =
                            (field("find"), field("replacement"))
                        {
                            let source = || text[range(find.span())].to_string();
                            add(constant(find).unwrap_or_else(source), replacement);
                        }
                    }
                }
                _ => {}
            }
        });
        aliases.into_iter().find_map(|(find, replacement)| {
            let rest = specifier.strip_prefix(&find)?;
            if !(rest.is_empty() || rest.starts_with('/') || find.ends_with('/')) {
                return None;
            }
            let start = self.join(home, &replacement?)?;
            let path = format!(
                "{}/{}",
                start.trim_end_matches('/'),
                rest.trim_start_matches('/')
            );
            self.find(path.trim_matches('/'))
        })
    }
}

/// The properties of an object that have a name and a value.
fn pairs<'o, 'a>(object: &'o ObjectExpression<'a>) -> impl Iterator<Item = &'o ObjectProperty<'a>> {
    object
        .properties
        .iter()
        .filter_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(pair) if !pair.shorthand => Some(&**pair),
            _ => None,
        })
}

fn key_of(text: &str, key: &PropertyKey) -> String {
    let string = match key {
        PropertyKey::StaticStringLiteral(string) => string.value.as_str(),
        _ => None,
    };
    string.unwrap_or(&text[range(key.span())]).to_string()
}

fn is_nothing(value: &Expression) -> bool {
    match value {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(name) => name.name == "undefined",
        _ => false,
    }
}

/// Every option in a configuration, at any depth.
fn options(text: &str, file: &str, see: impl FnMut(&str, &Expression)) {
    let allocator = Allocator::default();
    let parsed = language(file.as_ref()).and_then(|it| parse(&allocator, text, it).ok());
    if let Some(parsed) = parsed {
        Options { text, see }.visit_program(&parsed.program);
    }
}

struct Options<'t, F> {
    text: &'t str,
    see: F,
}

impl<'a, F: FnMut(&str, &Expression)> Visit<'a> for Options<'_, F> {
    fn visit_object_property(&mut self, pair: &ObjectProperty<'a>) {
        if !pair.shorthand {
            (self.see)(&key_of(self.text, &pair.key), &pair.value);
        }
        walk::walk_object_property(self, pair);
    }
}

/// The path that an expression such as `resolve(__dirname, 'src')` or
/// `new URL('./src', import.meta.url)` stands for, from its constant parts.
fn path_in(value: &Expression) -> Option<String> {
    let mut found = PathParts::default();
    found.visit_expression(value);
    (!found.has_unknown && !found.parts.is_empty()).then(|| found.parts.join("/"))
}

#[derive(Default)]
struct PathParts {
    parts: Vec<String>,
    /// Whether there is a name that can stand for anything.
    has_unknown: bool,
}

impl<'a> Visit<'a> for PathParts {
    fn visit_string_literal(&mut self, string: &StringLiteral<'a>) {
        self.parts.extend(string.value.as_str().map(str::to_string));
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        self.parts.extend(constant_template(template));
        walk::walk_template_literal(self, template);
    }

    fn visit_binding_identifier(&mut self, _: &BindingIdentifier<'a>) {
        self.has_unknown = true;
    }

    fn visit_identifier_reference(&mut self, name: &IdentifierReference<'a>) {
        let known = [
            "path",
            "resolve",
            "join",
            "URL",
            "fileURLToPath",
            "url",
            "__dirname",
            "require",
        ];
        self.has_unknown |= !known.contains(&name.name.as_str());
    }
}
