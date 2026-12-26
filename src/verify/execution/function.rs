//! From a tag to the function that follows it.

use std::ops::RangeInclusive;

use crate::sources::{SourceFile, not_parsed, without_mark};
use proc_macro2::{Span, TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, ImplItemFn, ItemFn, ItemImpl, ItemTrait, Signature, TraitItemFn, Type};

/// A line, counted from 1, and a column in bytes, counted from 1, as LLVM
/// counts them.
pub type Position = (usize, usize);

/// A function or method, and where its code is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    /// With the type or trait of a method.
    pub name: String,
    /// It can run at compile time, which no profile shows.
    pub is_const: bool,
    /// From the opening to the closing brace.
    body: RangeInclusive<Position>,
    /// Functions inside the body, which run on their own.
    inner: Vec<RangeInclusive<Position>>,
}

impl Function {
    pub fn contains(&self, position: Position) -> bool {
        self.body.contains(&position) && !self.inner.iter().any(|inner| inner.contains(&position))
    }
}

// [impl:execution/fr-002#1]
/// The function that the tag on `line` immediately precedes, or the reason why
/// there is none.
pub fn at(file: &SourceFile, line: usize) -> Result<Function, String> {
    const NO_FUNCTION: &str = "the tag is not immediately before a function";
    let text = without_mark(file.text().map_err(ToString::to_string)?);
    let parsed = file.rust().map_err(not_parsed)?;
    let mut found = Functions::default();
    found.visit_file(&parsed.tree);
    let next = found.functions.iter().filter(|f| f.signature > line);
    let next = next.min_by_key(|f| f.signature).ok_or(NO_FUNCTION)?;

    // The comments of the tag are the only thing that is not a token.
    if line < next.start && has_code(text, line..=next.start - 1) {
        return Err(NO_FUNCTION.into());
    }
    let mut between = text.lines().skip(line).take(next.signature - line);
    if between.any(|line| line.trim().is_empty()) {
        return Err("an empty line separates the tag from the function".into());
    }
    let Some(body) = next.body else {
        return Err("the function has no body".into());
    };

    let position = |line: usize, column: usize| {
        let text = text.lines().nth(line - 1).unwrap_or_default();
        let before = text.chars().take(column).map(char::len_utf8);
        (line, before.sum::<usize>() + 1)
    };
    let range = |span: Span| {
        let (start, end) = (span.start(), span.end());
        // the end of a span is behind it
        position(start.line, start.column)..=position(end.line, end.column.saturating_sub(1))
    };
    let body = range(body);
    let inner = found.functions.iter().map(|function| range(function.span));
    let inner = inner.filter(|inner| body.contains(inner.start())).collect();
    Ok(Function {
        name: next.name.clone(),
        is_const: next.is_const,
        body,
        inner,
    })
}

/// Whether a token is on one of these lines. Comments are none, except for
/// those that document something.
fn has_code(text: &str, lines: RangeInclusive<usize>) -> bool {
    fn any(tokens: TokenStream, lines: &RangeInclusive<usize>) -> bool {
        let touches =
            |span: Span| span.start().line <= *lines.end() && span.end().line >= *lines.start();
        tokens.into_iter().any(|token| match token {
            TokenTree::Group(group) => {
                touches(group.span_open())
                    || touches(group.span_close())
                    || any(group.stream(), lines)
            }
            token => touches(token.span()),
        })
    }
    // the line of a shebang, which is no Rust
    let shebang = text.starts_with("#!") && !text[2..].trim_start().starts_with('[');
    let text = if shebang {
        format!("//{text}")
    } else {
        text.to_string()
    };
    text.parse().is_ok_and(|tokens| any(tokens, &lines))
}

struct Found {
    name: String,
    is_const: bool,
    /// First line, attributes and documentation included.
    start: usize,
    /// First line without them.
    signature: usize,
    span: Span,
    body: Option<Span>,
}

#[derive(Default)]
struct Functions {
    functions: Vec<Found>,
    /// The type or trait around a method.
    parent: Option<String>,
}

impl Functions {
    fn add(
        &mut self,
        span: Span,
        visibility: Option<Span>,
        signature: &Signature,
        body: Option<&Block>,
    ) {
        let name = signature.ident.to_string();
        self.functions.push(Found {
            name: match &self.parent {
                Some(parent) => format!("{parent}::{name}"),
                None => name,
            },
            is_const: signature.constness.is_some(),
            start: span.start().line,
            signature: visibility.unwrap_or_else(|| signature.span()).start().line,
            span,
            body: body.map(|body| body.brace_token.span.join()),
        });
    }

    /// Visit what is in `parent`, or in no type for `None`.
    fn within(&mut self, parent: Option<String>, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.parent, parent);
        visit(self);
        self.parent = outer;
    }
}

fn visible(visibility: &syn::Visibility) -> Option<Span> {
    (!matches!(visibility, syn::Visibility::Inherited)).then(|| visibility.span())
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.add(
            item.span(),
            visible(&item.vis),
            &item.sig,
            Some(&item.block),
        );
        self.within(None, |this| visit::visit_item_fn(this, item));
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.add(
            item.span(),
            visible(&item.vis),
            &item.sig,
            Some(&item.block),
        );
        self.within(None, |this| visit::visit_impl_item_fn(this, item));
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        self.add(item.span(), None, &item.sig, item.default.as_ref());
        self.within(None, |this| visit::visit_trait_item_fn(this, item));
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        let name = match &*item.self_ty {
            Type::Path(path) => path.path.segments.last(),
            _ => None,
        };
        let name = name.map(|segment| segment.ident.to_string());
        self.within(name, |this| visit::visit_item_impl(this, item));
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        let name = item.ident.to_string();
        self.within(Some(name), |this| visit::visit_item_trait(this, item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str, line: usize) -> Result<String, String> {
        at(text, line).map(|function| function.name)
    }

    fn at(text: &str, line: usize) -> Result<Function, String> {
        let file = SourceFile::new("a.rs".as_ref(), Ok(text.into()));
        super::at(&file, line)
    }

    // [test:execution/fr-002#1]
    mod a_tag {
        use super::*;

        #[test]
        fn belongs_to_the_function_right_after_it() {
            let source = "\
struct A;
// 2
// 3
/// Doc.
#[inline]
// 6
pub(crate) fn first() {}
impl A {
    // 9
    async fn method(&self) {}
}
trait B {
    // 13
    fn default() {}
    // 15
    fn required();
}
mod inner {
    // 19
    pub const fn third() {}
}
/* 22 */
unsafe extern \"C\" fn fourth() {}
";
            for (line, expected) in [
                (2, "first"),
                (3, "first"),
                (4, "first"),
                (6, "first"),
                (9, "A::method"),
                (13, "B::default"),
                (19, "third"),
                (22, "fourth"),
            ] {
                assert_eq!(name(source, line).as_deref(), Ok(expected), "line {line}");
            }
            assert!(at(source, 19).unwrap().is_const);
            assert!(name(source, 15).unwrap_err().contains("no body"));
        }

        #[test]
        fn is_never_linked_by_guessing() {
            for (source, line, reason) in [
                ("// 1\nconst A: u8 = 1;\nfn f() {}\n", 1, "not immediately"),
                ("// 1\nstruct A;\nfn f() {}\n", 1, "not immediately"),
                ("// 1\nimpl A {\n    fn f() {}\n}\n", 1, "not immediately"),
                ("// 1\nm!(fn f() {});\n", 1, "not immediately"),
                (
                    "macro_rules! m { () => {\n// 2\nfn f() {}\n} }\n",
                    2,
                    "not immediately",
                ),
                (
                    "fn f() {\n    // 2\n    let a = 1;\n}\nfn g() {}\n",
                    2,
                    "not immediately",
                ),
                ("use a::b; // 1\nfn f() {}\n", 1, "not immediately"),
                ("//! 1\nfn f() {}\n", 1, "not immediately"),
                ("fn f() {}\n// 2\n", 2, "not immediately"),
                ("// 1\n\nfn f() {}\n", 1, "empty line"),
                ("// 1\nfn f( {}\n", 1, "cannot be parsed"),
            ] {
                let found = name(source, line).unwrap_err();
                assert!(found.contains(reason), "{source}: {found}");
            }
            assert_eq!(
                name("#!/usr/bin/env run\n// 2\nfn f() {}\n", 2).as_deref(),
                Ok("f")
            );
        }
    }

    #[test]
    fn only_the_body_belongs_to_a_function() {
        let source = "// 1\nfn é(a: u8) { a;\n    fn inner() {\n    }\n    b }\n";
        let function = at(source, 1).unwrap();
        // é is two bytes long
        for (position, expected) in [
            ((2, 1), false),
            ((2, 13), false),
            ((2, 14), true),
            ((2, 16), true),
            ((3, 5), false),
            ((4, 5), false),
            ((4, 6), true),
            ((5, 5), true),
            ((5, 7), true),
            ((5, 8), false),
        ] {
            assert_eq!(function.contains(position), expected, "{position:?}");
        }
    }
}
