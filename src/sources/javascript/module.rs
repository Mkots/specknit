//! A file as declarations, statements and imports.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BindingPattern, BindingProperty,
    CallExpression, Class, Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportSpecifier, Expression, IdentifierName, IdentifierReference, ImportDeclaration,
    ImportDeclarationSpecifier, ImportExpression, ModuleExportName, Statement, StringLiteral,
    TSImportEqualsDeclaration, TSImportType, TSInterfaceDeclaration, TSModuleReference,
    TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation, TSTypeReference, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::ParserReturn;
use oxc_span::{GetSpan, Span};

use super::syntax::{Lines, Tokens, constant, constant_template, range};
use crate::sources::fingerprint;

/// Longer strings are texts, not paths.
const LONGEST_PATH: usize = 200;

/// Specifier, name in the other module or `None` for all of it, and line.
type Import = (String, Option<String>, usize);

pub struct Module {
    text: Rc<str>,
    pieces: Pieces,
    declarations: Vec<(Vec<String>, Lazy)>,
    statements: Lazy,
    whole: Lazy,
    /// By the name in this file.
    pub imports: BTreeMap<String, Import>,
    /// Imports without a name.
    pub effects: Vec<(String, usize)>,
    pub exports: BTreeMap<String, Export>,
    /// `export * from`
    pub stars: Vec<(String, usize)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Export {
    /// Something at the top level, which can be an import.
    Local(String),
    /// Of another module, or that module as a whole.
    From(String, Option<String>),
}

/// A piece of source and what is in it.
#[derive(Debug, Default)]
pub struct Part {
    /// Its fingerprint.
    pub source: String,
    pub first_line: usize,
    /// Every name of a value in it.
    pub names: BTreeSet<String>,
    pub loads: Vec<(Load, usize)>,
    pub has_snapshots: bool,
    is_empty: bool,
}

/// A part that is taken from the file when somebody asks for it. Whoever only
/// looks for the tests in a file needs none.
#[derive(Default)]
struct Lazy {
    places: Vec<Range<usize>>,
    part: OnceCell<Part>,
}

impl Lazy {
    fn at(places: Vec<Range<usize>>) -> Self {
        Self {
            places,
            part: OnceCell::new(),
        }
    }
}

/// Something that is loaded without an import statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    Module(String),
    /// The call, whose argument is no constant.
    Computed(String),
    /// `import.meta.glob`. Empty if a pattern is no constant.
    Glob(Vec<String>),
    /// `vi.mock('...')`
    Mock(String),
    /// A string that can be a path.
    Path(String),
}

impl Module {
    /// `tests` are the statements with tests, which are no part of it.
    pub fn new(text: &Rc<str>, parsed: &ParserReturn, tests: &[Range<usize>]) -> Self {
        let program = &parsed.program;
        let mut module = Self {
            text: text.clone(),
            pieces: Pieces::new(text, parsed),
            declarations: Vec::new(),
            statements: Lazy::default(),
            whole: Lazy::at(std::iter::once(0..text.len()).collect()),
            imports: BTreeMap::new(),
            effects: Vec::new(),
            exports: BTreeMap::new(),
            stars: Vec::new(),
        };
        // such as 'use client'
        let directives = program.directives.iter().map(|it| range(it.span));
        let mut statements: Vec<Range<usize>> = directives.collect();
        for statement in &program.body {
            if !tests.contains(&range(statement.span())) {
                module.add(statement, &mut statements);
            }
        }
        module.statements = Lazy::at(statements);
        module
    }

    fn part<'a>(&'a self, lazy: &'a Lazy) -> &'a Part {
        lazy.part.get_or_init(|| self.part_at(&lazy.places))
    }

    /// What is at these places of the file.
    pub fn part_at(&self, places: &[Range<usize>]) -> Part {
        self.pieces.part(&self.text, places)
    }

    pub fn tokens(&self, place: &Range<usize>) -> Vec<&str> {
        self.pieces.tokens.within(&self.text, place)
    }

    /// The declaration or statement on a line, or the next one if there are only
    /// comments between. Tests are none.
    pub fn at(&self, line: usize) -> Option<Part> {
        let declared = self.declarations.iter().map(|(_, part)| part);
        let all = declared.chain([&self.statements]);
        let mut places: Vec<&Range<usize>> = all.flat_map(|lazy| &lazy.places).collect();
        places.sort_by_key(|place| place.start);
        let lines = &self.pieces.lines;
        let place = places.into_iter().find(|place| {
            let last = place.end.saturating_sub(1).max(place.start);
            lines.at(last) >= line
        })?;
        if lines.at(place.start) > line {
            let lengths = self.text.split_inclusive('\n').take(line);
            let below = lengths.map(str::len).sum::<usize>().min(place.start);
            if !self.tokens(&(below..place.start)).is_empty() {
                return None;
            }
        }
        Some(self.part_at(std::slice::from_ref(place)))
    }

    pub fn whole(&self) -> &Part {
        self.part(&self.whole)
    }

    /// What runs when the file is loaded, besides declarations and tests.
    pub fn statements(&self) -> &Part {
        self.part(&self.statements)
    }

    /// Whether the name is one at the top level.
    pub fn has(&self, name: &str) -> bool {
        let mut declared = self.declarations.iter().flat_map(|(names, _)| names);
        self.imports.contains_key(name) || declared.any(|declared| declared == name)
    }

    pub fn declared<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Part> {
        let declarations = self.declarations.iter();
        let declarations = declarations.filter(move |(names, _)| names.iter().any(|n| n == name));
        declarations.map(|(_, part)| self.part(part))
    }

    /// Every import and every export of something from elsewhere.
    pub fn sources(&self) -> impl Iterator<Item = (&str, Option<&str>, usize)> {
        let imports = self.imports.values();
        let imports = imports.map(|(from, name, line)| (from.as_str(), name.as_deref(), *line));
        let exports = self.exports.values().filter_map(|export| match export {
            Export::From(from, name) => Some((from.as_str(), name.as_deref(), 1)),
            Export::Local(_) => None,
        });
        let others = self.effects.iter().chain(&self.stars);
        let others = others.map(|(from, line)| (from.as_str(), None, *line));
        imports.chain(exports).chain(others)
    }

    fn add(&mut self, statement: &Statement, statements: &mut Vec<Range<usize>>) {
        let place = with_decorators(statement);
        let line = self.pieces.lines.at(place.start);
        match statement {
            // these are gone at run time
            Statement::TSInterfaceDeclaration(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::EmptyStatement(_) => {}
            Statement::ImportDeclaration(import) => self.add_import(import, line),
            Statement::TSImportEqualsDeclaration(import) => match &import.module_reference {
                _ if import.import_kind.is_type() => {}
                // `import x = require('y')`
                TSModuleReference::ExternalModuleReference(module) => {
                    if let Some(from) = value(&module.expression) {
                        let name = import.id.name.to_string();
                        self.imports.insert(name, (from, None, line));
                    }
                }
                _ => statements.push(place),
            },
            Statement::ExportDeclaration(export) => {
                let names = declared_names(&export.declaration);
                if names.is_empty() || export.declaration.declare() {
                    return;
                }
                for name in &names {
                    let local = Export::Local(name.clone());
                    self.exports.insert(name.clone(), local);
                }
                self.declarations.push((names, Lazy::at(vec![place])));
            }
            Statement::ExportDefaultDeclaration(export) => self.add_default(export, place),
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                self.add_specifiers(&export.specifiers, None);
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                self.add_specifiers(&export.specifiers, value(&export.source));
            }
            Statement::ExportAllDeclaration(export) if !export.export_kind.is_type() => {
                let Some(from) = value(&export.source) else {
                    return;
                };
                match &export.exported {
                    Some(name) => {
                        let export = Export::From(from, None);
                        self.exports.insert(plain(name), export);
                    }
                    None => self.stars.push((from, line)),
                }
            }
            Statement::ExportNamedDeclaration(_)
            | Statement::ExportFromDeclaration(_)
            | Statement::ExportAllDeclaration(_) => {}
            _ => match statement.as_declaration() {
                Some(declaration) if declaration.declare() => {}
                Some(declaration) => {
                    let names = declared_names(declaration);
                    if names.is_empty() {
                        statements.push(place);
                    } else {
                        self.declarations.push((names, Lazy::at(vec![place])));
                    }
                }
                None => statements.push(place),
            },
        }
    }

    fn add_import(&mut self, import: &ImportDeclaration, line: usize) {
        if import.import_kind.is_type() {
            return;
        }
        let Some(from) = value(&import.source) else {
            return;
        };
        let Some(specifiers) = &import.specifiers else {
            self.effects.push((from, line));
            return;
        };
        for specifier in specifiers {
            let (local, name) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(it) if it.import_kind.is_type() => {
                    continue;
                }
                ImportDeclarationSpecifier::ImportSpecifier(it) => {
                    (&it.local, Some(plain(&it.imported)))
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(it) => {
                    (&it.local, Some("default".to_string()))
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(it) => (&it.local, None),
            };
            let import = (from.clone(), name, line);
            self.imports.insert(local.name.to_string(), import);
        }
    }

    fn add_default(&mut self, export: &ExportDefaultDeclaration, place: Range<usize>) {
        let name = match &export.declaration {
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => return,
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => function.id.as_ref(),
            ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
            _ => None,
        };
        // without a name, only the value counts
        let (name, place) = match name {
            Some(name) => (name.name.to_string(), place),
            None => ("default".to_string(), range(export.declaration.span())),
        };
        let local = Export::Local(name.clone());
        self.exports.insert("default".to_string(), local);
        self.declarations.push((vec![name], Lazy::at(vec![place])));
    }

    fn add_specifiers(&mut self, specifiers: &[ExportSpecifier], from: Option<String>) {
        for specifier in specifiers.iter().filter(|it| !it.export_kind.is_type()) {
            let name = plain(&specifier.local);
            let export = match &from {
                Some(from) => Export::From(from.clone(), Some(name)),
                None => Export::Local(name),
            };
            self.exports.insert(plain(&specifier.exported), export);
        }
    }
}

/// What is where in a file, so that parts can be taken from it.
struct Pieces {
    lines: Lines,
    tokens: Tokens,
    facts: Box<[(Span, Fact)]>,
}

/// Something that a [`Part`] has to know about its source.
enum Fact {
    /// The name is the source itself.
    Name,
    /// One that is written in another way, such as with an escape.
    Escaped(Box<str>),
    Snapshot,
    Load(Load),
}

impl Pieces {
    fn new(text: &str, parsed: &ParserReturn) -> Self {
        let mut scan = Scan {
            text,
            facts: Vec::new(),
        };
        scan.visit_program(&parsed.program);
        Self {
            lines: Lines::new(text),
            tokens: Tokens::new(text, parsed),
            facts: scan.facts.into(),
        }
    }

    /// What is at these places of the file, which has this text.
    fn part(&self, text: &str, places: &[Range<usize>]) -> Part {
        let first = places.first().map_or(0, |place| place.start);
        let mut part = Part {
            is_empty: true,
            first_line: self.lines.at(first),
            ..Part::default()
        };
        let mut tokens = Vec::new();
        for place in places {
            tokens.extend(self.tokens.within(text, place));
            let is_inside = |inner: &Span| {
                let inner = range(*inner);
                place.start <= inner.start && inner.end <= place.end
            };
            for (at, fact) in self.facts.iter().filter(|(at, _)| is_inside(at)) {
                match fact {
                    Fact::Name => {
                        part.names.insert(text[range(*at)].to_string());
                    }
                    Fact::Escaped(name) => {
                        part.names.insert(name.to_string());
                    }
                    Fact::Snapshot => part.has_snapshots = true,
                    Fact::Load(load) => part
                        .loads
                        .push((load.clone(), self.lines.at(at.start as usize))),
                }
            }
        }
        part.is_empty = tokens.is_empty();
        part.source = fingerprint(tokens.into_iter());
        part
    }
}

impl Part {
    pub fn is_empty(&self) -> bool {
        self.is_empty
    }
}

/// Collects the facts about everything that has a value at run time.
struct Scan<'t> {
    text: &'t str,
    facts: Vec<(Span, Fact)>,
}

impl Scan<'_> {
    fn add(&mut self, span: Span, fact: Fact) {
        self.facts.push((span, fact));
    }

    /// The source of a name with a type or a mark is longer than the name.
    fn add_name(&mut self, span: Span, name: &str) {
        let fact = match self.text[range(span)] == *name {
            true => Fact::Name,
            false => Fact::Escaped(name.into()),
        };
        self.add(span, fact);
    }

    fn add_path(&mut self, span: Span, value: Option<String>) {
        if let Some(path) = value.filter(|text| is_path(text)) {
            self.add(span, Fact::Load(Load::Path(path)));
        }
    }

    fn add_module(&mut self, span: Span, specifier: Option<String>) {
        let load = specifier.map_or_else(
            || {
                let source = self.text[range(span)].split_whitespace();
                Load::Computed(source.collect::<Vec<_>>().join(" "))
            },
            Load::Module,
        );
        self.add(span, Fact::Load(load));
    }

    // [impl:review-inputs/fr-011#1]
    fn add_call(&mut self, call: &CallExpression) {
        let callee = &self.text[range(call.callee.span())];
        // Most calls are none of these, and need no closer look.
        if !["require", "import", "vi", "jest"]
            .iter()
            .any(|start| callee.starts_with(start))
        {
            return;
        }
        let callee = callee.split_whitespace();
        let Some(first) = call.arguments.first() else {
            if callee.collect::<String>() == "import.meta.glob" {
                self.add(call.span, Fact::Load(Load::Glob(Vec::new())));
            }
            return;
        };
        let first = first.as_expression();
        let value = first.and_then(constant);
        let load = match callee.collect::<String>().as_str() {
            "require" | "vi.importActual" | "vi.importMock" => {
                self.add_module(call.span, value);
                return;
            }
            "import.meta.glob" => {
                let patterns = match first {
                    Some(Expression::ArrayExpression(patterns)) => {
                        let patterns = patterns.elements.iter();
                        let patterns = patterns.map(ArrayExpressionElement::as_expression);
                        patterns.map(|pattern| pattern.and_then(constant)).collect()
                    }
                    _ => value.map(|pattern| vec![pattern]),
                };
                Load::Glob(patterns.unwrap_or_default())
            }
            "vi.mock" | "vi.doMock" | "jest.mock" => {
                // also as in `vi.mock(import('./x'))`
                let inner = first.and_then(|first| match first {
                    Expression::ImportExpression(import) => constant(&import.source),
                    Expression::CallExpression(call) => {
                        let first = call.arguments.first();
                        first.and_then(Argument::as_expression).and_then(constant)
                    }
                    _ => None,
                });
                match value.or(inner) {
                    Some(specifier) => Load::Mock(specifier),
                    None => return,
                }
            }
            _ => return,
        };
        self.add(call.span, Fact::Load(load));
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    // types and imports
    fn visit_ts_type_annotation(&mut self, _: &TSTypeAnnotation<'a>) {}
    fn visit_ts_type_reference(&mut self, _: &TSTypeReference<'a>) {}
    fn visit_ts_import_type(&mut self, _: &TSImportType<'a>) {}
    fn visit_ts_type_parameter_instantiation(&mut self, _: &TSTypeParameterInstantiation<'a>) {}
    fn visit_ts_type_parameter_declaration(&mut self, _: &TSTypeParameterDeclaration<'a>) {}
    fn visit_ts_interface_declaration(&mut self, _: &TSInterfaceDeclaration<'a>) {}
    fn visit_ts_type_alias_declaration(&mut self, _: &TSTypeAliasDeclaration<'a>) {}
    fn visit_import_declaration(&mut self, _: &ImportDeclaration<'a>) {}
    fn visit_ts_import_equals_declaration(&mut self, _: &TSImportEqualsDeclaration<'a>) {}

    /// A class names what it extends, but not itself or its interfaces.
    fn visit_class(&mut self, class: &Class<'a>) {
        self.visit_decorators(&class.decorators);
        if let Some(heritage) = &class.heritage {
            self.visit_class_heritage(heritage);
        }
        self.visit_class_body(&class.body);
    }

    fn visit_identifier_reference(&mut self, name: &IdentifierReference<'a>) {
        self.add_name(name.span, name.name.as_str());
    }

    fn visit_binding_identifier(&mut self, name: &BindingIdentifier<'a>) {
        self.add_name(name.span, name.name.as_str());
    }

    /// `{ a }` and `{ a = b }` say what they declare, not what they use.
    fn visit_binding_property(&mut self, property: &BindingProperty<'a>) {
        if !property.shorthand {
            walk::walk_binding_property(self, property);
        } else if let BindingPattern::AssignmentPattern(pattern) = &property.value {
            self.visit_expression(&pattern.right);
        }
    }

    fn visit_identifier_name(&mut self, name: &IdentifierName<'a>) {
        let snapshots = [
            "toMatchSnapshot",
            "toMatchFileSnapshot",
            "toMatchAriaSnapshot",
            "toHaveScreenshot",
        ];
        if snapshots.contains(&name.name.as_str()) {
            self.add(name.span, Fact::Snapshot);
        }
    }

    fn visit_string_literal(&mut self, string: &StringLiteral<'a>) {
        if string.value.as_str().is_some_and(is_path) {
            self.add_path(string.span, value(string));
        }
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        self.add_path(template.span, constant_template(template));
        walk::walk_template_literal(self, template);
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.add_module(import.span, constant(&import.source));
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.add_call(call);
        walk::walk_call_expression(self, call);
    }
}

fn value(string: &StringLiteral) -> Option<String> {
    string.value.as_str().map(str::to_string)
}

fn is_path(text: &str) -> bool {
    text.contains('/')
        && text.len() <= LONGEST_PATH
        && !text.contains("://")
        && !text.contains(['\n', '\0'])
}

/// A name, which can be written as a string.
fn plain(name: &ModuleExportName) -> String {
    name.name().to_string()
}

/// The place of a statement. The decorators of a class can be before `export`,
/// which the parser leaves out.
fn with_decorators(statement: &Statement) -> Range<usize> {
    let mut place = range(statement.span());
    let class = match statement {
        Statement::ClassDeclaration(class) => class,
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::ClassDeclaration(class) => class,
            _ => return place,
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => class,
            _ => return place,
        },
        _ => return place,
    };
    if let Some(first) = class.decorators.first() {
        place.start = place.start.min(first.span.start as usize);
    }
    place
}

/// The names that a statement declares.
fn declared_names(declaration: &Declaration) -> Vec<String> {
    let name = match declaration {
        Declaration::VariableDeclaration(variables) => {
            let variables = variables.declarations.iter();
            let names = variables.flat_map(|variable| variable.id.get_binding_identifiers());
            return names.map(|name| name.name.to_string()).collect();
        }
        Declaration::FunctionDeclaration(function) => function.id.as_ref(),
        Declaration::ClassDeclaration(class) => class.id.as_ref(),
        Declaration::TSEnumDeclaration(names) => Some(&names.id),
        Declaration::TSNamespaceDeclaration(namespace) => Some(&namespace.id),
        _ => None,
    };
    name.iter().map(|name| name.name.to_string()).collect()
}
