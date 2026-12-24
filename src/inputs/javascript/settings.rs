//! What a runner loads because of its configuration.

use std::collections::{HashSet, VecDeque};

use tree_sitter::Node as Syntax;

use super::super::files::{ancestors, below, name_of, parent};
use super::module::constant;
use super::resolve::Target;
use super::{Content, Doubt, Files, Module, Node, Step, declare};
use crate::runners::js_tests::declarations::{descendants, first_line, named, parse};
use crate::runners::js_tests::language;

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
        options(&text, config, |name, value| {
            if !LOADED.contains(&name) {
                return;
            }
            let entries: Vec<Syntax> = match value.kind() {
                "array" => named(value).collect(),
                _ => vec![value],
            };
            for entry in entries {
                let path = path_in(&text, entry);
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
                    None if package || matches!(entry.kind(), "undefined" | "null") => {}
                    None => step.doubts.push(Doubt {
                        file: config.to_string(),
                        line: first_line(entry),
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
            for entry in named(value) {
                let (find, replacement) = match entry.kind() {
                    "pair" => (
                        entry.child_by_field_name("key"),
                        entry.child_by_field_name("value"),
                    ),
                    "object" => {
                        let field = |wanted: &str| {
                            let mut pairs = named(entry).filter(|pair| pair.kind() == "pair");
                            let pair = pairs.find(|pair| {
                                let key = pair.child_by_field_name("key");
                                key.is_some_and(|key| key_of(&text, key) == wanted)
                            });
                            pair.and_then(|pair| pair.child_by_field_name("value"))
                        };
                        (field("find"), field("replacement"))
                    }
                    _ => continue,
                };
                if let (Some(find), Some(replacement)) = (find, replacement) {
                    aliases.push((key_of(&text, find), path_in(&text, replacement)));
                }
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

fn key_of(text: &str, key: Syntax) -> String {
    constant(text, key).unwrap_or_else(|| text[key.byte_range()].to_string())
}

/// Every option in a configuration, at any depth.
fn options(text: &str, file: &str, mut see: impl FnMut(&str, Syntax)) {
    let Some(tree) = language(file.as_ref()).and_then(|language| parse(text, &language).ok())
    else {
        return;
    };
    for node in descendants(tree.root_node(), |_| true) {
        if node.kind() == "pair"
            && let Some(key) = node.child_by_field_name("key")
            && let Some(value) = node.child_by_field_name("value")
        {
            see(&key_of(text, key), value);
        }
    }
}

/// The path that an expression such as `resolve(__dirname, 'src')` or
/// `new URL('./src', import.meta.url)` stands for, from its constant parts.
fn path_in(text: &str, value: Syntax) -> Option<String> {
    let strings = descendants(value, |node| node.kind() != "string");
    let strings = strings.into_iter().filter_map(|node| constant(text, node));
    let parts: Vec<String> = strings.collect();
    let is_known = descendants(value, |_| true).iter().all(|node| {
        node.kind() != "identifier" || {
            let name = &text[node.byte_range()];
            [
                "path",
                "resolve",
                "join",
                "URL",
                "fileURLToPath",
                "url",
                "__dirname",
                "require",
            ]
            .contains(&name)
        }
    });
    (is_known && !parts.is_empty()).then(|| parts.join("/"))
}
