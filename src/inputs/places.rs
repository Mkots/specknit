//! What is at a tag, and what is in the rest of its file, as fingerprints that
//! two states of a project can be compared by.
//!
//! Comments and white space play no part where the language is understood. No
//! runner is asked, because the base of a comparison has none.

use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, ImplItemFn, Item, Meta, TraitItemFn};

use super::files::{below, name_of, parent};
use super::{Content, Files, fingerprint};
use crate::runners::js_tests::surroundings;
use crate::runners::rust_tests::{self, tokens};

/// A declaration at a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Its fingerprint, and where it starts.
    Source { source: String, line: usize },
    /// `mod x;`. The file of the module, and the directory with those in it.
    Elsewhere { file: String, dir: String },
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
                found.at(source.text().ok()?, line, file)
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
                let place = surroundings(&script.entries, line)?.test;
                let part = module.part_at(std::slice::from_ref(&place));
                Ok((part.source, part.first_line))
            }
            Content::Rust(_) => {
                let text = source.text().map_err(ToString::to_string)?;
                let rust = source.rust().map_err(ToString::to_string)?;
                let found = rust_tests::declaration(text, rust, line)?;
                let source = fingerprint(found.tokens.iter().map(String::as_str));
                Ok((source, found.first_line))
            }
            Content::Unknown { message, .. } => Err(message.clone()),
            Content::Data(_) => Err("tests in this language are not understood".to_string()),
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
fn is_for_tests(attribute: &Attribute) -> bool {
    if rust_tests::is_test(attribute) {
        return true;
    }
    let Meta::List(list) = &attribute.meta else {
        return false;
    };
    let mut names = Vec::new();
    tokens(list.tokens.clone(), &mut names);
    let has = |wanted: &str| names.iter().any(|name| name == wanted);
    attribute.path().is_ident("cfg") && has("test") && !has("not")
}

/// The items of a file, with those inside of others.
#[derive(Default)]
struct Declarations(Vec<Declared>);

struct Declared {
    first: usize,
    last: usize,
    stream: TokenStream,
    /// It has no items of its own that a tag could mean.
    is_single: bool,
    /// The name of a module without its content.
    module: Option<String>,
}

impl Declarations {
    fn add(&mut self, item: &(impl Spanned + ToTokens), is_single: bool, module: Option<String>) {
        let span = item.span();
        self.0.push(Declared {
            first: span.start().line,
            last: span.end().line,
            stream: item.to_token_stream(),
            is_single,
            module,
        });
    }

    /// The next one, if there are only comments between, or else the innermost
    /// one around the line.
    fn at(&self, text: &str, line: usize, file: &str) -> Option<Place> {
        let is_comment = |line: &str| {
            let line = line.trim_start();
            line.is_empty()
                || ["//", "/*", "*"]
                    .iter()
                    .any(|start| line.starts_with(start))
        };
        let next = self.0.iter().filter(|item| item.first > line);
        let next = next.min_by_key(|item| item.first).filter(|item| {
            let mut between = text.lines().skip(line - 1).take(item.first - line);
            between.all(is_comment)
        });
        let around = self.0.iter().filter(|item| {
            let is_around = item.first <= line && line <= item.last;
            is_around && item.is_single
        });
        let found = next.or_else(|| around.min_by_key(|item| item.last - item.first))?;
        if let Some(module) = &found.module {
            let dir = match name_of(file) {
                "lib.rs" | "main.rs" | "mod.rs" => parent(file).to_string(),
                _ => file.trim_end_matches(".rs").to_string(),
            };
            let dir = below(&dir, module.trim_start_matches("r#"));
            return Some(Place::Elsewhere {
                file: format!("{dir}.rs"),
                dir: format!("{dir}/"),
            });
        }
        let mut source = Vec::new();
        tokens(found.stream.clone(), &mut source);
        Some(Place::Source {
            source: fingerprint(source.iter().map(String::as_str)),
            line: found.first,
        })
    }
}

impl<'ast> Visit<'ast> for Declarations {
    fn visit_item(&mut self, item: &'ast Item) {
        let module = match item {
            Item::Mod(module) if module.content.is_none() => Some(module.ident.to_string()),
            _ => None,
        };
        let has_others = matches!(item, Item::Mod(_) | Item::Impl(_) | Item::Trait(_));
        self.add(item, !has_others || module.is_some(), module);
        visit::visit_item(self, item);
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
