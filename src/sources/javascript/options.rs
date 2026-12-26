//! What the configuration of a runner names, at any depth of its options.

use std::path::Path;

use oxc_ast::ast::{
    ArrayExpressionElement, BindingIdentifier, Expression, IdentifierReference, ObjectExpression,
    ObjectProperty, ObjectPropertyKind, Program, PropertyKey, StringLiteral, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;

use super::syntax::{Lines, constant, constant_template, range};

/// Options whose value is a file that every test relies on.
const LOADED: [&str; 4] = [
    "setupFiles",
    "globalSetup",
    "globalTeardown",
    "snapshotSerializers",
];

#[derive(Debug, Default)]
pub struct Options {
    /// The values of `LOADED`, one by one.
    pub loaded: Vec<Loaded>,
    /// Whether something waits for something else, as projects of Playwright.
    pub has_dependencies: bool,
    /// What an alias stands for, if that is constant.
    pub aliases: Vec<(String, Option<String>)>,
}

/// A file that a runner loads on its own.
#[derive(Debug)]
pub struct Loaded {
    /// Name of the option.
    pub name: &'static str,
    pub line: usize,
    /// `None` if it is not constant.
    pub path: Option<String>,
    /// `null` or `undefined`
    pub is_nothing: bool,
}

/// Whether a file with this name configures Vitest, Vite or Playwright.
pub fn is_configuration(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let starts = ["vitest.", "vite.config.", "playwright.config."];
    starts.iter().any(|start| name.starts_with(start))
}

impl Options {
    pub fn read(text: &str, program: &Program) -> Self {
        let mut reader = Reader {
            text,
            lines: Lines::new(text),
            found: Self::default(),
        };
        reader.visit_program(program);
        reader.found
    }
}

struct Reader<'t> {
    text: &'t str,
    lines: Lines,
    found: Options,
}

impl<'a> Visit<'a> for Reader<'_> {
    fn visit_object_property(&mut self, pair: &ObjectProperty<'a>) {
        if !pair.shorthand {
            let name = key_of(self.text, &pair.key);
            if let Some(name) = LOADED.iter().find(|loaded| **loaded == name) {
                self.add_loaded(name, &pair.value);
            }
            self.found.has_dependencies |= name == "dependencies";
            if name == "alias" {
                self.add_aliases(&pair.value);
            }
        }
        walk::walk_object_property(self, pair);
    }
}

impl Reader<'_> {
    fn add_loaded(&mut self, name: &'static str, value: &Expression) {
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
            self.found.loaded.push(Loaded {
                name,
                line: self.lines.at(span.start as usize),
                path: entry.and_then(path_in),
                is_nothing: entry.is_some_and(is_nothing),
            });
        }
    }

    fn add_aliases(&mut self, value: &Expression) {
        let text = self.text;
        let aliases = &mut self.found.aliases;
        match value {
            Expression::ObjectExpression(entries) => {
                let found = pairs(entries).map(|it| (key_of(text, &it.key), path_in(&it.value)));
                aliases.extend(found);
            }
            Expression::ArrayExpression(entries) => {
                for entry in &entries.elements {
                    let ArrayExpressionElement::ObjectExpression(entry) = entry else {
                        continue;
                    };
                    let field = |wanted: &str| {
                        let pair = pairs(entry).find(|pair| key_of(text, &pair.key) == wanted);
                        pair.map(|pair| &pair.value)
                    };
                    if let (Some(find), Some(replacement)) = (field("find"), field("replacement")) {
                        let source = || text[range(find.span())].to_string();
                        let find = constant(find).unwrap_or_else(source);
                        aliases.push((find, path_in(replacement)));
                    }
                }
            }
            _ => {}
        }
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
