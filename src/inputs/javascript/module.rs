//! A file as declarations, statements and imports.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BindingPattern, BindingProperty,
    CallExpression, Class, Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportSpecifier, Expression, IdentifierName, IdentifierReference, ImportDeclaration,
    ImportDeclarationSpecifier, ImportExpression, ModuleExportName, Program, Statement,
    StringLiteral, TSImportEqualsDeclaration, TSImportType, TSInterfaceDeclaration,
    TSModuleReference, TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation, TSTypeReference, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, SourceType, Span};

use super::super::files::fingerprint;
use crate::runners::js_tests::surroundings;
use crate::runners::js_tests::syntax::{Lines, Tokens, constant, constant_template, parse, range};

/// Longer strings are texts, not paths.
const LONGEST_PATH: usize = 200;

/// Specifier, name in the other module or `None` for all of it, and line.
type Import = (String, Option<String>, usize);

#[derive(Debug, Default)]
pub struct Module {
    declarations: Vec<(Vec<String>, Part)>,
    /// What runs when the file is loaded, besides declarations and tests.
    pub statements: Part,
    pub whole: Part,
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
    pub fn parse(text: &str, language: SourceType) -> Result<Self, String> {
        let allocator = Allocator::default();
        let parsed = parse(&allocator, text, language)?;
        let program = &parsed.program;
        let source = Source::new(text, Tokens::new(text, &parsed), program);
        let tests = surroundings(text, language, None)?.tests;
        let mut module = Self {
            whole: source.part(std::slice::from_ref(&(0..text.len()))),
            ..Self::default()
        };
        // such as 'use client'
        let directives = program.directives.iter().map(|it| range(it.span));
        let mut statements: Vec<Range<usize>> = directives.collect();
        for statement in &program.body {
            if !tests.contains(&range(statement.span())) {
                module.add(&source, statement, &mut statements);
            }
        }
        module.statements = source.part(&statements);
        Ok(module)
    }

    /// Whether the name is one at the top level.
    pub fn has(&self, name: &str) -> bool {
        self.imports.contains_key(name) || self.declared(name).next().is_some()
    }

    pub fn declared<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Part> {
        let declarations = self.declarations.iter();
        let declarations = declarations.filter(move |(names, _)| names.iter().any(|n| n == name));
        declarations.map(|(_, part)| part)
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

    fn add(&mut self, source: &Source, statement: &Statement, statements: &mut Vec<Range<usize>>) {
        let place = with_decorators(statement);
        let line = source.lines.at(place.start);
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
                self.declarations.push((names, source.part(&[place])));
            }
            Statement::ExportDefaultDeclaration(export) => self.add_default(source, export, place),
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
                        self.declarations.push((names, source.part(&[place])));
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

    fn add_default(
        &mut self,
        source: &Source,
        export: &ExportDefaultDeclaration,
        place: Range<usize>,
    ) {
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
        self.declarations.push((vec![name], source.part(&[place])));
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

/// A file, from which parts can be taken.
pub struct Source<'t> {
    lines: Lines,
    tokens: Tokens<'t>,
    facts: Vec<(Range<usize>, Fact)>,
}

/// Something that a [`Part`] has to know about its source.
enum Fact {
    Name(String),
    Snapshot,
    Load(Load),
}

impl<'t> Source<'t> {
    pub fn parse(text: &'t str, language: SourceType) -> Result<Self, String> {
        let allocator = Allocator::default();
        let parsed = parse(&allocator, text, language)?;
        Ok(Self::new(text, Tokens::new(text, &parsed), &parsed.program))
    }

    fn new(text: &'t str, tokens: Tokens<'t>, program: &Program) -> Self {
        let mut scan = Scan {
            text,
            facts: Vec::new(),
        };
        scan.visit_program(program);
        Self {
            lines: Lines::new(text),
            tokens,
            facts: scan.facts,
        }
    }

    /// What is at these places.
    pub fn part(&self, places: &[Range<usize>]) -> Part {
        let first = places.first().map_or(0, |place| place.start);
        let mut part = Part {
            is_empty: true,
            first_line: self.lines.at(first),
            ..Part::default()
        };
        let mut tokens = Vec::new();
        for place in places {
            tokens.extend(self.tokens.within(place));
            let is_inside =
                |inner: &Range<usize>| place.start <= inner.start && inner.end <= place.end;
            for (at, fact) in self.facts.iter().filter(|(at, _)| is_inside(at)) {
                match fact {
                    Fact::Name(name) => {
                        part.names.insert(name.clone());
                    }
                    Fact::Snapshot => part.has_snapshots = true,
                    Fact::Load(load) => part.loads.push((load.clone(), self.lines.at(at.start))),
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
    facts: Vec<(Range<usize>, Fact)>,
}

impl Scan<'_> {
    fn add(&mut self, span: Span, fact: Fact) {
        self.facts.push((range(span), fact));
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
        let callee = self.text[range(call.callee.span())].split_whitespace();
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
        self.add(name.span, Fact::Name(name.name.to_string()));
    }

    fn visit_binding_identifier(&mut self, name: &BindingIdentifier<'a>) {
        self.add(name.span, Fact::Name(name.name.to_string()));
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
        self.add_path(string.span, value(string));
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
