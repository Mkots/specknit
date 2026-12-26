//! JavaScript and TypeScript as oxc reads them, and the tokens of a file.

use std::cmp::Reverse;
use std::ops::Range;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, Directive, Expression, JSXClosingElement, JSXClosingFragment, JSXElement, JSXText,
    RegExpLiteral, Statement, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::config::TokensParserConfig;
use oxc_parser::{Parser, ParserReturn};
use oxc_span::{GetSpan, SourceType, Span};

/// Stands for the end of a statement, which need not be visible.
pub const END: &str = "<end>";

/// The syntax tree and the tokens of a file. One with an error is refused,
/// because something could be missing in what is left of it.
pub fn parse<'a>(
    allocator: &'a Allocator,
    text: &'a str,
    language: SourceType,
) -> Result<ParserReturn<'a>, String> {
    let parser = Parser::new(allocator, text, language);
    let parsed = parser.with_config(TokensParserConfig).parse();
    if parsed.fatal_error || parsed.diagnostics.has_errors() {
        let error = parsed.diagnostics.errors().next();
        let place = error.and_then(|error| error.labels.first());
        let line = place.map_or(1, |place| Lines::new(text).at(place.offset() as usize));
        return Err(format!("the file cannot be parsed (line {line})"));
    }
    Ok(parsed)
}

pub fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

/// Where the lines of a text start.
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn new(text: &str) -> Self {
        let ends = text.match_indices('\n').map(|(end, _)| end + 1);
        Self(std::iter::once(0).chain(ends).collect())
    }

    /// The number of the line with this byte, from 1.
    pub fn at(&self, byte: usize) -> usize {
        self.0.partition_point(|start| *start <= byte)
    }
}

/// The value of a string, or of a template without substitutions.
pub fn constant(value: &Expression) -> Option<String> {
    match value {
        Expression::StringLiteral(string) => string.value.as_str().map(str::to_string),
        Expression::TemplateLiteral(template) => constant_template(template),
        _ => None,
    }
}

pub fn constant_template(template: &TemplateLiteral) -> Option<String> {
    Some(template.single_quasi()?.as_str()?.to_string())
}

/// `() => {}` or `function () {}`
pub fn is_function(argument: &Argument) -> bool {
    matches!(
        argument,
        Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_)
    )
}

/// The tokens of a file, without comments.
///
/// Fingerprints in `reviews.json` are made of them. A change here makes these
/// reviews stale.
pub struct Tokens {
    tokens: Box<[Span]>,
    /// Statements, in the order in which they end.
    statements: Box<[Span]>,
}

/// The parser counts bytes in 32 bits, which also keeps this small.
fn span(place: &Range<usize>) -> Span {
    let at = |byte: usize| u32::try_from(byte).expect("the parser refuses a larger file");
    Span::new(at(place.start), at(place.end))
}

impl Tokens {
    pub fn new(text: &str, parsed: &ParserReturn) -> Self {
        let mut found = Pieces {
            text,
            ..Pieces::default()
        };
        found.visit_program(&parsed.program);
        found.pieces.sort_by_key(|(place, _)| place.start);
        let mut pieces = found.pieces.into_iter().peekable();
        let mut tokens: Vec<Span> = Vec::with_capacity(parsed.tokens.len());
        let mut done = 0;
        for token in &parsed.tokens {
            let token = range(token.span());
            if let Some((place, piece)) = pieces.next_if(|(place, _)| place.start <= token.start) {
                done = place.end;
                tokens.extend(piece.iter().map(span));
            }
            if token.start >= done && !token.is_empty() {
                tokens.push(span(&token));
            }
        }
        let mut statements = found.statements;
        statements.sort_by_key(|statement| (statement.end, Reverse(statement.start)));
        Self {
            tokens: tokens.into(),
            statements: statements.iter().map(span).collect(),
        }
    }

    /// The tokens at a place, and [`END`] after each statement in it. `text` is
    /// that of the file.
    pub fn within<'t>(&self, text: &'t str, place: &Range<usize>) -> Vec<&'t str> {
        let place = span(place);
        let first = self
            .tokens
            .partition_point(|token| token.start < place.start);
        let tokens = self.tokens[first..].iter();
        let tokens = tokens.take_while(|token| token.end <= place.end);
        let first = self
            .statements
            .partition_point(|statement| statement.end <= place.start);
        let statements = self.statements[first..].iter();
        let mut statements = statements
            .take_while(|statement| statement.end <= place.end)
            .filter(|statement| statement.start >= place.start)
            .peekable();
        let mut found = Vec::new();
        for token in tokens {
            while statements
                .next_if(|statement| statement.end <= token.start)
                .is_some()
            {
                found.push(END);
            }
            found.push(&text[range(*token)]);
        }
        found.extend(statements.map(|_| END));
        found
    }
}

/// Where the fingerprints and the parser do not agree about tokens.
#[derive(Default)]
struct Pieces<'t> {
    text: &'t str,
    /// Places that do not overlap, and the tokens there.
    pieces: Vec<(Range<usize>, Vec<Range<usize>>)>,
    statements: Vec<Range<usize>>,
}

impl Pieces<'_> {
    fn add_whole(&mut self, place: Range<usize>) {
        self.pieces.push((place.clone(), vec![place]));
    }

    /// `</`
    fn add_closing(&mut self, tag: Span) {
        let tag = range(tag);
        if let Some(slash) = self.text[tag.clone()].find('/') {
            self.add_whole(tag.start..tag.start + slash + 1);
        }
    }
}

impl<'a> Visit<'a> for Pieces<'_> {
    fn visit_directive(&mut self, directive: &Directive<'a>) {
        self.statements.push(range(directive.span));
    }

    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if !matches!(statement, Statement::BlockStatement(_)) && !statement.is_declaration() {
            self.statements.push(range(statement.span()));
        }
        walk::walk_statement(self, statement);
    }

    /// White space counts in a template, and so does what is in it.
    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        self.add_whole(range(template.span));
    }

    /// `/`, the pattern, `/` and the flags
    fn visit_reg_exp_literal(&mut self, literal: &RegExpLiteral<'a>) {
        let place = range(literal.span);
        let Some(end) = self.text[place.clone()].rfind('/') else {
            return;
        };
        let end = place.start + end;
        let start = place.start + 1;
        let mut tokens = vec![place.start..start, start..end, end..end + 1];
        tokens.extend(Some(end + 1..place.end).filter(|flags| !flags.is_empty()));
        self.pieces.push((place, tokens));
    }

    /// White space around the elements of JSX is only layout.
    fn visit_jsx_text(&mut self, text: &JSXText<'a>) {
        let place = range(text.span);
        let source = &self.text[place.clone()];
        if source.contains('\n') && source.trim().is_empty() {
            self.pieces.push((place, Vec::new()));
        }
    }

    /// `/>`
    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        if element.closing_element.is_none() {
            let place = range(element.span);
            if let Some(slash) = self.text[place.clone()].rfind('/') {
                self.add_whole(place.start + slash..place.end);
            }
        }
        walk::walk_jsx_element(self, element);
    }

    fn visit_jsx_closing_element(&mut self, tag: &JSXClosingElement<'a>) {
        self.add_closing(tag.span);
    }

    fn visit_jsx_closing_fragment(&mut self, tag: &JSXClosingFragment) {
        self.add_closing(tag.span);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<String> {
        let allocator = Allocator::default();
        let parsed = parse(&allocator, text, SourceType::tsx()).unwrap();
        let tokens = Tokens::new(text, &parsed);
        let tokens = tokens.within(text, &(0..text.len()));
        tokens.into_iter().map(str::to_string).collect()
    }

    /// These lists come from specknit 0.2.0, which used tree-sitter.
    #[test]
    fn recorded_fingerprints_stay_valid() {
        for (text, expected) in [
            (
                "'use client'\nif (a) { b() } // c",
                "'use client'|<end>|if|(|a|)|{|b|(|)|<end>|}|<end>",
            ),
            ("const a = /b\\/c/gi;", "const|a|=|/|b\\/c|/|gi|;"),
            ("f(`a ${b} \n c`);", "f|(|`a ${b} \n c`|)|;|<end>"),
            (
                "const a = <b c=\"d\">\n  <e />\n  f\n</b>",
                "const|a|=|<|b|c|=|\"d\"|>|<|e|/>|\n  f\n|</|b|>",
            ),
            (
                "export const a = (b: C<D<1>>): b is E => { return b?.c }",
                "export|const|a|=|(|b|:|C|<|D|<|1|>|>|)|:|b|is|E|=>|{|return|b|?.|c|<end>|}|<end>",
            ),
        ] {
            assert_eq!(tokens(text).join("|"), expected, "{text}");
        }
    }

    #[test]
    fn a_file_with_an_error_names_its_line() {
        let parsed = |text| {
            let allocator = Allocator::default();
            parse(&allocator, text, SourceType::ts()).map(|_| ())
        };
        let reason = "the file cannot be parsed (line 2)".to_string();
        assert_eq!(parsed("a;\nconst = 1;\nb;"), Err(reason));
        assert_eq!(parsed(""), Ok(()));
    }
}
