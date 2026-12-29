//! What is at a tag, and what is in the rest of its file, as fingerprints that
//! two states of a project can be compared by.
//!
//! Comments and white space play no part where the language is understood. No
//! runner is asked, because the base of a comparison has none.

use std::collections::BTreeSet;

use quote::ToTokens;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, ImplItemFn, Item, ItemMod, Meta, Token, TraitItemFn};

use super::{Content, Files, fingerprint};
use crate::runners::js_tests::surroundings;
use crate::runners::rust_tests::{self, tokens};

/// A declaration at a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Its fingerprint, and where it starts.
    Source { source: String, line: usize },
    /// `mod x;`. The files of the module, or `None` if nobody can tell.
    Elsewhere(Option<BTreeSet<String>>),
}

impl Files {
    /// The code that a tag is about. `None` if the source does not say it.
    pub fn code_at(&self, file: &str, line: usize) -> Option<Place> {
        match &*self.content(file) {
            Content::JavaScript(module) => {
                let part = module.at(line)?;
                Some(Place::Source {
                    source: part.source,
                    line: part.first_line,
                })
            }
            Content::Rust(_) => {
                let source = self.source(file);
                let tree = &source.rust().ok()?.tree;
                let mut found = Declarations::default();
                found.visit_file(tree);
                match found.at(source.text().ok()?, line)? {
                    (_, Some(module)) => Some(Place::Elsewhere(self.module_files(file, module))),
                    (place, None) => Some(place),
                }
            }
            Content::Data(_) | Content::Unknown { .. } => None,
        }
    }

    /// Everything in a file but its tests. `None` if it cannot be read.
    pub fn code_of(&self, file: &str) -> Option<String> {
        let source = self.source(file);
        match &*self.content(file) {
            Content::JavaScript(module) => {
                let script = source.script().ok()?;
                let mut start = 0;
                let mut code = Vec::new();
                for entry in script.entries.iter().filter(|entry| entry.is_test()) {
                    code.extend(module.tokens(&(start..entry.bytes.start)));
                    start = entry.bytes.end;
                }
                let end = source.text().ok()?.len();
                code.extend(module.tokens(&(start..end)));
                Some(fingerprint(code.into_iter()))
            }
            Content::Rust(_) => {
                let mut code = Vec::new();
                add_code(&source.rust().ok()?.tree.items, &mut code);
                Some(fingerprint(code.iter().map(String::as_str)))
            }
            Content::Data(_) | Content::Unknown { .. } => self.raw(file),
        }
    }

    /// The whole file. `None` if it cannot be read.
    pub fn all_of(&self, file: &str) -> Option<String> {
        match &*self.content(file) {
            Content::JavaScript(module) => Some(module.whole().source.clone()),
            Content::Rust(source) => Some(source.whole().to_string()),
            Content::Data(_) | Content::Unknown { .. } => self.raw(file),
        }
    }

    /// Whether tests can be told apart from other code in the file.
    pub fn is_understood(&self, file: &str) -> bool {
        matches!(
            &*self.content(file),
            Content::JavaScript(_) | Content::Rust(_)
        )
    }

    // [impl:joint-change/fr-003#1]
    /// The test or suite at a tag, also one whose cases only a run can name, or
    /// the reason why its source is uncertain.
    pub fn test_at(&self, file: &str, line: usize) -> Result<(String, usize), String> {
        let source = self.source(file);
        match &*self.content(file) {
            Content::JavaScript(module) => {
                let script = source.script()?;
                let around = surroundings(&script.entries, line)?;
                let place = around.test;
                let part = module.part_at(std::slice::from_ref(&place));
                // `describe.skip(` switches it off as well.
                let heads = around.enclosing.iter();
                let heads: Vec<_> = heads.map(|suite| suite.head.clone()).collect();
                let source = match heads.is_empty() {
                    true => part.source,
                    false => {
                        let heads = module.part_at(&heads).source;
                        fingerprint([part.source.as_str(), heads.as_str()].into_iter())
                    }
                };
                Ok((source, part.first_line))
            }
            Content::Rust(_) => {
                let text = source.text().map_err(ToString::to_string)?;
                let rust = source.rust().map_err(ToString::to_string)?;
                let found = rust_tests::declaration(text, rust, line)?;
                let mut source = found.tokens;
                source.extend(self.conditions_of(file));
                conditions(&rust.tree.attrs, &mut source);
                enclosing(&rust.tree.items, found.first_line, &mut |module| {
                    conditions(&module.attrs, &mut source);
                });
                let source = fingerprint(source.iter().map(String::as_str));
                Ok((source, found.first_line))
            }
            Content::Unknown { message, .. } => Err(message.clone()),
            Content::Data(_) => Err("tests in this language are not understood".to_string()),
        }
    }
}

impl Files {
    /// Whether a line is in something that only tests have.
    pub fn is_for_tests(&self, file: &str, line: usize) -> bool {
        let source = self.source(file);
        let Content::Rust(_) = &*self.content(file) else {
            return false;
        };
        let Ok(rust) = source.rust() else {
            return false;
        };
        let mut found = false;
        enclosing(&rust.tree.items, line, &mut |module| {
            found |= module.attrs.iter().any(is_for_tests);
        });
        found
    }
}

/// The modules with a body around a line, from the outside.
fn enclosing(items: &[Item], line: usize, found: &mut impl FnMut(&ItemMod)) {
    for item in items {
        let span = item.span();
        if let Item::Mod(module) = item
            && let Some((_, inner)) = &module.content
            && (span.start().line..=span.end().line).contains(&line)
        {
            found(module);
            enclosing(inner, line, found);
        }
    }
}

/// Attributes that can switch off everything below them.
pub(super) fn conditions(attributes: &[Attribute], found: &mut Vec<String>) {
    for attribute in attributes {
        if ["cfg", "cfg_attr"]
            .iter()
            .any(|name| attribute.path().is_ident(name))
        {
            tokens(attribute.to_token_stream(), found);
        }
    }
}

/// The code of these items without tests.
fn add_code(items: &[Item], code: &mut Vec<String>) {
    for item in items {
        let attributes = attributes(item);
        if attributes.iter().any(is_for_tests) {
            continue;
        }
        match item {
            Item::Mod(module) if module.content.is_some() => {
                let (_, inner) = module.content.as_ref().expect("it was asked for");
                for attribute in &module.attrs {
                    tokens(attribute.to_token_stream(), code);
                }
                tokens(module.vis.to_token_stream(), code);
                code.extend(["mod".to_string(), module.ident.to_string(), "{".into()]);
                add_code(inner, code);
                code.push("}".to_string());
            }
            _ => tokens(item.to_token_stream(), code),
        }
    }
}

fn attributes(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

/// `#[test]` and the like, and `#[cfg(test)]`.
pub(super) fn is_for_tests(attribute: &Attribute) -> bool {
    if rust_tests::is_test(attribute) {
        return true;
    }
    let is_condition = attribute.path().is_ident("cfg");
    is_condition && attribute.parse_args().is_ok_and(|it| needs_test(&it))
}

/// Whether a condition can only be true for tests. With `any(test, unix)`, the
/// code is there without them as well.
fn needs_test(condition: &Meta) -> bool {
    let Meta::List(list) = condition else {
        return condition.path().is_ident("test");
    };
    let parts = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
    let Ok(parts) = parts else {
        return false;
    };
    if list.path.is_ident("all") {
        return parts.iter().any(needs_test);
    }
    list.path.is_ident("any") && !parts.is_empty() && parts.iter().all(needs_test)
}

/// The items of a file, with those inside of others.
#[derive(Default)]
struct Declarations {
    items: Vec<Declared>,
    /// The modules around the current one.
    inside: Vec<String>,
}

struct Declared {
    first: usize,
    last: usize,
    source: Vec<String>,
    /// It has no items of its own that a tag could mean.
    is_single: bool,
    /// The path in the file of a module without its content.
    module: Option<Vec<String>>,
}

impl Declarations {
    fn add(
        &mut self,
        item: &(impl Spanned + ToTokens),
        is_single: bool,
        module: Option<Vec<String>>,
    ) {
        let span = item.span();
        let mut source = Vec::new();
        tokens(item.to_token_stream(), &mut source);
        self.items.push(Declared {
            first: span.start().line,
            last: span.end().line,
            source,
            is_single,
            module,
        });
    }

    /// The next one, if there are only comments between, or else the innermost
    /// one around the line.
    fn at(&self, text: &str, line: usize) -> Option<(Place, Option<&[String]>)> {
        let is_comment = |line: &str| {
            let line = line.trim_start();
            line.is_empty()
                || ["//", "/*", "*"]
                    .iter()
                    .any(|start| line.starts_with(start))
        };
        let next = self.items.iter().filter(|item| item.first > line);
        let next = next.min_by_key(|item| item.first).filter(|item| {
            let mut between = text.lines().skip(line - 1).take(item.first - line);
            between.all(is_comment)
        });
        let around = self.items.iter().filter(|item| {
            let is_around = item.first <= line && line <= item.last;
            is_around && item.is_single
        });
        let found = next.or_else(|| around.min_by_key(|item| item.last - item.first))?;
        let place = Place::Source {
            source: fingerprint(found.source.iter().map(String::as_str)),
            line: found.first,
        };
        Some((place, found.module.as_deref()))
    }
}

impl<'ast> Visit<'ast> for Declarations {
    fn visit_item(&mut self, item: &'ast Item) {
        let Item::Mod(module) = item else {
            let has_others = matches!(item, Item::Impl(_) | Item::Trait(_));
            self.add(item, !has_others, None);
            visit::visit_item(self, item);
            return;
        };
        self.inside.push(module.ident.to_string());
        let path = module.content.is_none().then(|| self.inside.clone());
        self.add(item, path.is_some(), path);
        if module.content.is_some() {
            // The tests in a module are no code.
            let mut source = Vec::new();
            add_code(std::slice::from_ref(item), &mut source);
            self.items.last_mut().expect("it was added").source = source;
        }
        visit::visit_item(self, item);
        self.inside.pop();
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.add(item, true, None);
        visit::visit_impl_item_fn(self, item);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        self.add(item, true, None);
        visit::visit_trait_item_fn(self, item);
    }
}
