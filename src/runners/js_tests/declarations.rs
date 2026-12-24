//! First stage: the source of a file as a tree of declared tests.
//!
//! What cannot be read without running the code is in the tree as such, so
//! that the next stage can refuse it.

use std::collections::HashMap;
use std::ops::Range;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, ArrowFunctionExpression, CallExpression, ChainElement, Comment,
    Declaration, Directive, Expression, Function, FunctionBody, ImportDeclarationSpecifier,
    MethodDefinition, ObjectMethodProperty, Program, Statement, VariableDeclaration,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::scope::ScopeFlags;

use super::Dialect;
use super::syntax::{END, Lines, Tokens, constant, is_function, parse, range};
use crate::runners::Place;

/// A statement, reduced to the tests it declares.
pub struct Entry {
    pub first_line: usize,
    pub last_line: usize,
    /// Where the statement is in the text.
    pub bytes: Range<usize>,
    pub what: What,
}

/// A title is `None` if it is not a constant. A place is the point of the
/// call that a stack trace names.
pub enum What {
    Test {
        title: Option<String>,
        place: Place,
        /// Whether a table gives it any number of cases.
        generated: bool,
        /// Whether the function with its body is part of the call.
        has_body: bool,
    },
    Suite {
        title: Option<String>,
        place: Place,
        /// Line on which the callback starts.
        opened: usize,
        body: Vec<Entry>,
    },
    /// Such as `if`: its statements run at most once.
    Block(Vec<Entry>),
    /// Such as `for`, or the callback of `forEach`: its statements run any
    /// number of times.
    Loop(Vec<Entry>),
    /// Declarations in a function that anything can call, or a suite whose
    /// callback is somewhere else. The line is that of the first one.
    Unknown(usize),
    Other,
}

/// The declarations of a file, statement by statement.
pub fn read(text: &str, language: SourceType, dialect: &Dialect) -> Result<Vec<Entry>, String> {
    let allocator = Allocator::default();
    let program = parse(&allocator, text, language)?.program;
    let mut reader = Reader {
        text,
        lines: Lines::new(text),
        comments: &program.comments,
        dialect,
        aliases: HashMap::new(),
    };
    reader.find_aliases(&program);
    Ok(reader.entries(&program.directives, &program.body))
}

/// The tokens of the statement at `bytes`, without comments. The end of a
/// statement is a token too, because it need not be visible.
pub fn tokens(
    text: &str,
    language: SourceType,
    bytes: &Range<usize>,
) -> Result<Vec<String>, String> {
    let allocator = Allocator::default();
    let parsed = parse(&allocator, text, language)?;
    let mut tokens = Tokens::new(text, &parsed).within(bytes);
    // Without a semicolon, a statement is no more than the call in it.
    if !text[bytes.clone()].ends_with(';') {
        tokens.pop_if(|token| *token == END);
    }
    Ok(tokens.into_iter().map(str::to_string).collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Test,
    Suite,
}

struct Reader<'a> {
    text: &'a str,
    lines: Lines,
    comments: &'a [Comment],
    dialect: &'a Dialect,
    /// Other names of the functions, in this file.
    aliases: HashMap<String, Kind>,
}

impl Reader<'_> {
    fn kind_of(&self, name: &str) -> Option<Kind> {
        if let Some(kind) = self.aliases.get(name) {
            Some(*kind)
        } else if self.dialect.tests.contains(&name) {
            Some(Kind::Test)
        } else if self.dialect.suites.contains(&name) {
            Some(Kind::Suite)
        } else {
            None
        }
    }

    /// `import { test as setup }` and `const test = base.extend(...)`.
    fn find_aliases(&mut self, program: &Program) {
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => {
                    for specifier in import.specifiers.iter().flatten() {
                        if let ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier
                            && let Some(kind) = self.kind_of(&specifier.imported.name())
                        {
                            self.aliases.insert(specifier.local.name.to_string(), kind);
                        }
                    }
                }
                Statement::VariableDeclaration(variables) => self.find_extended(variables),
                Statement::ExportDeclaration(export) => {
                    if let Declaration::VariableDeclaration(variables) = &export.declaration {
                        self.find_extended(variables);
                    }
                }
                _ => {}
            }
        }
    }

    fn find_extended(&mut self, variables: &VariableDeclaration) {
        for variable in &variables.declarations {
            if let Some(name) = variable.id.get_identifier_name()
                && let Some(kind) = variable
                    .init
                    .as_ref()
                    .and_then(|value| self.extended(value))
            {
                self.aliases.insert(name.to_string(), kind);
            }
        }
    }

    /// The kind of `test.extend(...)`.
    fn extended(&self, value: &Expression) -> Option<Kind> {
        let Expression::CallExpression(call) = value else {
            return None;
        };
        let Expression::StaticMemberExpression(function) = &call.callee else {
            return None;
        };
        if function.property.name != "extend" {
            return None;
        }
        match &function.object {
            Expression::Identifier(name) => self.kind_of(&name.name),
            object => self.extended(object),
        }
    }

    fn at(&self, bytes: Range<usize>, what: What) -> Entry {
        Entry {
            first_line: self.lines.at(bytes.start),
            last_line: self.lines.at(bytes.end),
            bytes,
            what,
        }
    }

    /// The statements of a program or block.
    fn entries(&self, directives: &[Directive], statements: &[Statement]) -> Vec<Entry> {
        let directives = directives
            .iter()
            .map(|it| self.at(range(it.span), What::Other));
        let statements = statements.iter().map(|statement| self.entry(statement));
        directives.chain(statements).collect()
    }

    fn entry(&self, statement: &Statement) -> Entry {
        self.at(range(statement.span()), self.what(statement))
    }

    fn block(&self, span: Span, statements: &[Statement]) -> Entry {
        self.at(range(span), What::Block(self.entries(&[], statements)))
    }

    fn what(&self, statement: &Statement) -> What {
        match statement {
            Statement::ExpressionStatement(statement) => self.expression(&statement.expression),
            Statement::BlockStatement(block) => What::Block(self.entries(&[], &block.body)),
            Statement::IfStatement(branch) => {
                let start = self.find(branch.span.start, '(');
                let end = self.find(branch.test.span().end, ')') + 1;
                let test = self.undeclared(|finder| finder.visit_expression(&branch.test));
                let mut entries = vec![self.at(start..end, test), self.entry(&branch.consequent)];
                if let Some(other) = &branch.alternate {
                    let start = branch.consequent.span().end as usize;
                    let other = self.entry(other);
                    entries.push(self.at(start..other.bytes.end, What::Block(vec![other])));
                }
                What::Block(entries)
            }
            Statement::TryStatement(attempt) => {
                let mut entries = vec![self.block(attempt.block.span, &attempt.block.body)];
                if let Some(handler) = &attempt.handler {
                    let parameter = handler.param.iter();
                    let mut inner: Vec<Entry> = parameter
                        .map(|parameter| self.at(range(parameter.span), What::Other))
                        .collect();
                    inner.push(self.block(handler.body.span, &handler.body.body));
                    entries.push(self.at(range(handler.span), What::Block(inner)));
                }
                if let Some(last) = &attempt.finalizer {
                    let last = self.block(last.span, &last.body);
                    let start = entries.last().map_or(0, |entry| entry.bytes.end);
                    entries.push(self.at(start..last.bytes.end, What::Block(vec![last])));
                }
                What::Block(entries)
            }
            Statement::ForStatement(repeat) => self.repeated(&repeat.body),
            Statement::ForInStatement(repeat) => self.repeated(&repeat.body),
            Statement::ForOfStatement(repeat) => self.repeated(&repeat.body),
            Statement::WhileStatement(repeat) => self.repeated(&repeat.body),
            Statement::DoWhileStatement(repeat) => self.repeated(&repeat.body),
            _ => self.undeclared(|finder| finder.visit_statement(statement)),
        }
    }

    fn expression(&self, value: &Expression) -> What {
        if let Some(what) = self.declaration(value) {
            what
        } else if let Some(entries) = self.iteration(value) {
            looped(entries)
        } else {
            self.undeclared(|finder| finder.visit_expression(value))
        }
    }

    fn repeated(&self, body: &Statement) -> What {
        looped(match body {
            Statement::BlockStatement(block) => self.entries(&[], &block.body),
            _ => vec![self.entry(body)],
        })
    }

    /// The statements of a callback, and where its body starts.
    fn callback(&self, function: &Argument) -> Option<(u32, Vec<Entry>)> {
        let of = |body: &FunctionBody| {
            let entries = self.entries(&body.directives, &body.statements);
            (body.span.start, entries)
        };
        match function {
            Argument::FunctionExpression(function) => function.body.as_deref().map(of),
            Argument::ArrowFunctionExpression(function) => Some(match &function.body {
                ArrowFunctionBody::FunctionBody(body) => of(body),
                // the body of `() => test(...)` is an expression
                body => {
                    let value = body.as_expression()?;
                    let span = value.span();
                    (
                        span.start,
                        vec![self.at(range(span), self.expression(value))],
                    )
                }
            }),
            _ => None,
        }
    }

    /// The callback in `table.forEach((row) => { ... })`.
    fn iteration(&self, value: &Expression) -> Option<Vec<Entry>> {
        let call = match value {
            Expression::CallExpression(call) => call,
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => call,
                _ => return None,
            },
            _ => return None,
        };
        let Expression::StaticMemberExpression(function) = &call.callee else {
            return None;
        };
        if !["forEach", "map", "flatMap"].contains(&function.property.name.as_str()) {
            return None;
        }
        Some(self.callback(call.arguments.first()?)?.1)
    }

    /// What is left if something is no declaration itself: it can contain some.
    fn undeclared<'n>(&self, visit: impl FnOnce(&mut FindDeclaration<'_, 'n>)) -> What
    where
        Self: 'n,
    {
        let mut finder = FindDeclaration {
            reader: self,
            found: None,
        };
        visit(&mut finder);
        finder.found.map_or(What::Other, What::Unknown)
    }

    /// The test or suite that a call declares.
    fn declaration(&self, value: &Expression) -> Option<What> {
        match value {
            Expression::CallExpression(call) => self.declared_by(call),
            _ => None,
        }
    }

    fn declared_by(&self, call: &CallExpression) -> Option<What> {
        let callee = self.callee(&call.callee)?;
        // V8 names the last name of a chain, or the parenthesis after a call
        let place = self.place(match &call.callee {
            Expression::StaticMemberExpression(function) => function.property.span.start as usize,
            Expression::CallExpression(_) | Expression::TaggedTemplateExpression(_) => {
                let types = call.type_arguments.as_ref();
                let end = types.map_or(call.callee.span().end, |types| types.span.end);
                self.find(end, '(')
            }
            function => function.span().start as usize,
        });
        let (first, rest) = call.arguments.split_first()?;
        let untitled = callee.kind == Kind::Suite && self.dialect.untitled_suites;
        let title = match first.as_expression().and_then(constant) {
            Some(title) => Some(title),
            None if untitled && is_function(first) => Some(String::new()),
            // `test.skip(condition, 'reason')` is an annotation
            None if callee.modified && !rest.iter().any(is_function) => return None,
            None if rest.is_empty() => return None,
            None => None,
        };
        let title = title.filter(|_| !callee.generated);
        if callee.kind == Kind::Test {
            // also as in `test('title', wrapped(() => {}))`
            let mut inside = FindFunction(false);
            rest.iter().for_each(|node| inside.visit_argument(node));
            return Some(What::Test {
                title,
                place,
                generated: callee.generated,
                has_body: inside.0,
            });
        }
        let Some(function) = call.arguments.iter().find(|it| is_function(it)) else {
            return Some(if rest.is_empty() {
                // `describe.todo('title')`
                What::Suite {
                    title,
                    place,
                    opened: self.lines.at(call.span.end as usize),
                    body: Vec::new(),
                }
            } else {
                What::Unknown(self.lines.at(call.span.start as usize))
            });
        };
        let (start, body) = self.callback(function)?;
        Some(What::Suite {
            title,
            place,
            opened: self.lines.at(start as usize),
            body,
        })
    }

    /// Where `wanted` is after `start`, besides comments.
    fn find(&self, start: u32, wanted: char) -> usize {
        let start = start as usize;
        let is_comment = |at: usize| {
            let mut comments = self.comments.iter().map(|comment| range(comment.span));
            comments.any(|comment| comment.contains(&at))
        };
        let mut found = self.text[start..].match_indices(wanted);
        let found = found.find(|(at, _)| !is_comment(start + at));
        start + found.map_or(0, |(at, _)| at)
    }

    fn place(&self, start: usize) -> Place {
        let line = self.text[..start].rfind('\n').map_or(0, |end| end + 1);
        Place {
            line: self.lines.at(start),
            column: self.text[line..start].encode_utf16().count() + 1,
        }
    }

    /// Read a chain such as `test.describe.only` or `it.skipIf(x)`.
    fn callee(&self, function: &Expression) -> Option<Callee> {
        match function {
            Expression::Identifier(name) => Some(Callee {
                kind: self.kind_of(&name.name)?,
                modified: false,
                generated: false,
            }),
            Expression::StaticMemberExpression(member) => {
                let callee = self.callee(&member.object)?;
                let property = member.property.name.as_str();
                if self.dialect.suites.contains(&property) {
                    Some(Callee {
                        kind: Kind::Suite,
                        ..callee
                    })
                } else if self.dialect.modifiers.contains(&property) {
                    Some(Callee {
                        modified: true,
                        ..callee
                    })
                } else {
                    None
                }
            }
            Expression::CallExpression(call) => self.configured(&call.callee),
            Expression::TaggedTemplateExpression(call) => self.configured(&call.tag),
            _ => None,
        }
    }

    /// `test.each` in `test.each(table)('title', ...)`.
    fn configured(&self, function: &Expression) -> Option<Callee> {
        let Expression::StaticMemberExpression(member) = function else {
            return None;
        };
        let callee = self.callee(&member.object)?;
        let property = member.property.name.as_str();
        if self.dialect.generators.contains(&property) {
            Some(Callee {
                generated: true,
                ..callee
            })
        } else if self.dialect.conditions.contains(&property) || property == "extend" {
            Some(callee)
        } else {
            None
        }
    }
}

fn looped(entries: Vec<Entry>) -> What {
    let is_other = |entry: &Entry| matches!(entry.what, What::Other);
    if entries.iter().all(is_other) {
        What::Other
    } else {
        What::Loop(entries)
    }
}

struct Callee {
    kind: Kind,
    /// Has a modifier such as `skip`.
    modified: bool,
    /// Declares one test for each row of a table.
    generated: bool,
}

/// Looks for the line of the first declaration.
struct FindDeclaration<'r, 'n> {
    reader: &'r Reader<'n>,
    found: Option<usize>,
}

impl<'a> Visit<'a> for FindDeclaration<'_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.found.is_some() {
            return;
        }
        if self.reader.declared_by(call).is_some() {
            self.found = Some(self.reader.lines.at(call.span.start as usize));
        } else {
            walk::walk_call_expression(self, call);
        }
    }
}

/// Looks for a function that is a value, not a method.
struct FindFunction(bool);

impl<'a> Visit<'a> for FindFunction {
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {
        self.0 = true;
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {
        self.0 = true;
    }

    fn visit_object_method_property(&mut self, method: &ObjectMethodProperty<'a>) {
        walk::walk_function(self, &method.value, ScopeFlags::Function);
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        walk::walk_function(self, &method.value, ScopeFlags::Function);
    }
}
