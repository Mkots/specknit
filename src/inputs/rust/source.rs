//! What a Rust file says: its items, the names in them, and its modules.

use std::collections::BTreeSet;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Attribute, ImplItem, Item, ItemMod, Meta, TraitItem, UseTree};

use super::super::files::fingerprint;
use super::super::places::{conditions, is_for_tests};
use crate::runners::rust_tests::{path_attribute, tokens};

/// Attributes that declare nothing. Any other can be a macro.
const KNOWN: [&str; 24] = [
    "allow",
    "cfg",
    "cold",
    "default",
    "deny",
    "deprecated",
    "doc",
    "expect",
    "forbid",
    "global_allocator",
    "ignore",
    "inline",
    "macro_export",
    "macro_use",
    "must_use",
    "non_exhaustive",
    "path",
    "repr",
    "rustfmt",
    "serde",
    "should_panic",
    "test",
    "track_caller",
    "warn",
];

/// Macros whose arguments are values, types and texts.
const PLAIN: [&str; 27] = [
    "assert",
    "assert_eq",
    "assert_ne",
    "concat",
    "dbg",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "env",
    "eprint",
    "eprintln",
    "format",
    "format_args",
    "include",
    "include_bytes",
    "include_str",
    "matches",
    "option_env",
    "panic",
    "print",
    "println",
    "todo",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

/// Derives that only implement the trait with their name.
const DERIVES: [&str; 11] = [
    "Clone",
    "Copy",
    "Debug",
    "Default",
    "Deserialize",
    "Eq",
    "Hash",
    "Ord",
    "PartialEq",
    "PartialOrd",
    "Serialize",
];

/// Module path from the root of a crate.
pub(super) type Path = Vec<String>;

#[derive(Debug)]
pub struct Source {
    /// Without modules that have a body: their items are here instead.
    pub(super) items: Vec<Part>,
    /// `mod x;` and `mod x { }`
    pub(super) modules: Vec<Module>,
    source: String,
    /// A macro can declare something in it that nobody sees.
    pub(super) is_open: bool,
}

#[derive(Debug)]
pub(super) struct Module {
    /// In the file, with its own name at the end.
    pub(super) path: Path,
    pub(super) explicit: Option<String>,
    pub(super) has_body: bool,
    /// `#[cfg(test)]`
    pub(super) is_for_tests: bool,
    /// `#[cfg(...)]` of any kind.
    pub(super) conditions: Vec<String>,
}

#[derive(Debug)]
pub(super) struct Part {
    /// Modules in the file around it.
    pub(super) inside: Path,
    /// What it declares.
    pub(super) names: BTreeSet<String>,
    pub(super) first_line: usize,
    pub(super) last_line: usize,
    pub(super) source: String,
    pub(super) said: Said,
    pub(super) includes: Vec<(Include, usize)>,
    /// `#[cfg(...)]` of the modules around it, and of a `use` itself. The source
    /// of other items has their own.
    pub(super) conditions: Vec<String>,
    pub(super) is_use: bool,
    /// A `use` without `pub`.
    pub(super) is_private: bool,
    /// It declares something that is no trait, function or macro.
    pub(super) is_type_or_value: bool,
    /// `type Name = ...`
    is_alias: bool,
    /// What can have implementations: the name of a type or a trait.
    pub(super) implemented: Option<String>,
    /// The functions of a trait, which are used without its name.
    pub(super) methods: Option<BTreeSet<String>>,
    /// Of an implementation: the types and the trait that it is about.
    pub(super) subjects: BTreeSet<String>,
    /// `macro_rules! name`
    pub(super) is_macro: bool,
}

/// The names in an item.
#[derive(Debug, Clone, Default)]
pub(super) struct Said {
    /// Every identifier that is not behind a `::`.
    pub(super) mentions: BTreeSet<String>,
    /// Those of them that can be a module of which something else is used than
    /// what `paths` has: before a `::{` or `::*`, or for a macro that can put
    /// a `::` after it.
    pub(super) opened: BTreeSet<String>,
    /// `a::b::c`, also with one part for a `use`.
    pub(super) paths: BTreeSet<Path>,
    /// What is behind a `::`.
    pub(super) tails: BTreeSet<String>,
    /// The macros that it calls, by their paths.
    pub(super) calls: BTreeSet<Path>,
}

impl Said {
    pub(super) fn only(name: &str) -> Self {
        Self {
            mentions: BTreeSet::from([name.to_string()]),
            ..Self::default()
        }
    }

    pub(super) fn add(&mut self, other: &Self) {
        self.mentions.extend(other.mentions.iter().cloned());
        self.opened.extend(other.opened.iter().cloned());
        self.paths.extend(other.paths.iter().cloned());
        self.tails.extend(other.tails.iter().cloned());
        self.calls.extend(other.calls.iter().cloned());
    }

    /// Whether one of some functions can be called in it.
    pub(super) fn calls_any(&self, functions: &BTreeSet<String>) -> bool {
        let is_said = |name| self.mentions.contains(name) || self.tails.contains(name);
        functions.iter().any(is_said)
    }
}

#[derive(Debug)]
pub(super) enum Include {
    /// From the file.
    Beside(String),
    /// From the directory of the package.
    Package(String),
    Computed,
}

// [impl:review-inputs/fr-004-items#2]
impl Source {
    pub fn new(file: &syn::File) -> Self {
        let mut source = Self {
            items: Vec::new(),
            modules: Vec::new(),
            source: source_of(file.to_token_stream()),
            is_open: false,
        };
        source.add(&file.items, &[], &[]);
        let mut modules = BTreeSet::new();
        // which of two modules with one name counts is up to a condition
        source.is_open |= !source.modules.iter().all(|it| modules.insert(&it.path));
        source
    }

    /// The fingerprint of the file.
    pub fn whole(&self) -> &str {
        &self.source
    }

    /// A name, and the types and traits that the file gives this name to.
    pub(super) fn meanings(&self, name: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut open = vec![name.to_string()];
        while let Some(name) = open.pop() {
            if found.insert(name.clone()) {
                open.extend(self.behind(&name));
            }
        }
        found
    }

    /// What a new name in the file directly stands for.
    fn behind(&self, name: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for part in &self.items {
            if part.is_use {
                let renamed = part.said.paths.iter().filter_map(|path| match &path[..] {
                    [.., original, last] if last.strip_prefix("as ") == Some(name) => {
                        Some(original)
                    }
                    _ => None,
                });
                found.extend(renamed.cloned());
            } else if part.is_alias && part.implemented.as_deref() == Some(name) {
                found.extend(part.said.mentions.iter().cloned());
                found.extend(part.said.tails.iter().cloned());
            }
        }
        found
    }

    /// `around` is what has to be true for the modules in the file around the
    /// items.
    fn add(&mut self, items: &[Item], inside: &[String], around: &[String]) {
        for item in items {
            self.is_open |= can_declare(item);
            let Item::Mod(module) = item else {
                self.items.push(Part::new(item, inside, around));
                continue;
            };
            let path = on(inside, &module.ident.to_string());
            if let Some((_, items)) = &module.content {
                let mut around = around.to_vec();
                conditions(&module.attrs, &mut around);
                self.add(items, &path, &around);
            }
            self.modules.push(Module::new(module, path));
        }
    }
}

impl Module {
    fn new(module: &ItemMod, path: Path) -> Self {
        let mut found = Vec::new();
        conditions(&module.attrs, &mut found);
        Self {
            conditions: found,
            path,
            explicit: module.attrs.iter().find_map(path_attribute),
            has_body: module.content.is_some(),
            is_for_tests: module.attrs.iter().any(is_for_tests),
        }
    }
}

impl Part {
    fn new(item: &Item, inside: &[String], around: &[String]) -> Self {
        let stream = item.to_token_stream();
        let mut part = Self {
            inside: inside.to_vec(),
            names: names(item),
            first_line: item.span().start().line,
            last_line: item.span().end().line,
            source: source_of(stream.clone()),
            said: Said::default(),
            includes: Vec::new(),
            conditions: around.to_vec(),
            is_use: false,
            is_private: false,
            is_type_or_value: matches!(
                item,
                Item::Const(_)
                    | Item::Enum(_)
                    | Item::Static(_)
                    | Item::Struct(_)
                    | Item::Type(_)
                    | Item::Union(_)
            ),
            is_alias: matches!(item, Item::Type(_)),
            implemented: match item {
                Item::Enum(item) => Some(item.ident.to_string()),
                Item::Struct(item) => Some(item.ident.to_string()),
                Item::Trait(item) => Some(item.ident.to_string()),
                Item::Type(item) => Some(item.ident.to_string()),
                Item::Union(item) => Some(item.ident.to_string()),
                _ => None,
            },
            methods: match item {
                Item::Trait(item) => Some(functions(item).collect()),
                _ => None,
            },
            subjects: match item {
                Item::Impl(item) => subjects(item),
                // can write an implementation
                Item::Macro(item) if item.ident.is_none() => identifiers(item.mac.tokens.clone()),
                _ => BTreeSet::new(),
            },
            is_macro: matches!(item, Item::Macro(item) if item.ident.is_some()),
        };
        if let Item::Use(item) = item {
            part.is_use = true;
            conditions(&item.attrs, &mut part.conditions);
            part.is_private = matches!(item.vis, syn::Visibility::Inherited);
            uses(&item.tree, &mut Vec::new(), &mut part.said.paths);
        } else {
            part.scan(stream, matches!(item, Item::Macro(_)));
        }
        part
    }

    /// `is_hidden` inside of a macro that can do anything with the names.
    fn scan(&mut self, stream: TokenStream, is_hidden: bool) {
        let trees: Vec<TokenTree> = stream.into_iter().collect();
        let is = |at: usize, c: char| matches!(trees.get(at), Some(TokenTree::Punct(p)) if p.as_char() == c);
        let mut at = 0;
        let mut is_next_hidden = is_hidden;
        while at < trees.len() {
            match &trees[at] {
                TokenTree::Group(group) => {
                    self.scan(group.stream(), is_next_hidden);
                    is_next_hidden = is_hidden;
                }
                TokenTree::Ident(first) => {
                    let mut path = vec![first.to_string()];
                    let mut end = at;
                    while is(end + 1, ':')
                        && is(end + 2, ':')
                        && let Some(TokenTree::Ident(next)) = trees.get(end + 3)
                    {
                        path.push(next.to_string());
                        end += 3;
                    }
                    let last = path.last().map(String::as_str).unwrap_or_default();
                    if matches!(last, "include_str" | "include_bytes" | "include")
                        && is(end + 1, '!')
                        && let Some(TokenTree::Group(group)) = trees.get(end + 2)
                    {
                        let line = first.span().start().line;
                        self.includes.push((Include::of(group.stream()), line));
                    }
                    let is_call =
                        is(end + 1, '!') && matches!(trees.get(end + 2), Some(TokenTree::Group(_)));
                    let is_plain = path.len() == 1 && PLAIN.contains(&last);
                    if is_call {
                        is_next_hidden = is_hidden || !is_plain;
                        self.said.calls.insert(path.clone());
                    }
                    self.said.mentions.insert(path[0].clone());
                    if path.len() > 1 {
                        self.said.tails.extend(path[1..].iter().cloned());
                        self.said.paths.insert(path);
                    } else {
                        let is_function = matches!(trees.get(end + 1), Some(TokenTree::Group(_)));
                        let is_open = is(end + 1, ':') && is(end + 2, ':');
                        if is_open || (is_hidden && !is_function) {
                            self.said.opened.extend(path);
                        }
                    }
                    at = end;
                }
                TokenTree::Literal(text) => {
                    self.said.mentions.extend(captured(&text.to_string()));
                }
                TokenTree::Punct(_) => {}
            }
            at += 1;
        }
    }

    /// Whether the name with its modules in the file means this.
    pub(super) fn is_named(&self, name: &str) -> bool {
        let (inside, name) = name.rsplit_once("::").unwrap_or(("", name));
        self.inside.join("::") == inside && self.names.contains(name)
    }

    /// The names under which it counts, in another file than that of the test,
    /// for an item that can see it. An implementation follows from its type or
    /// its trait.
    pub(super) fn taken_by(&self, said: &Said) -> Vec<String> {
        if self.is_use || !self.subjects.is_empty() {
            return Vec::new();
        }
        let is_called = |functions| said.calls_any(functions);
        let mut named = self.names.intersection(&said.mentions).peekable();
        let is_taken = named.peek().is_some() || self.methods.as_ref().is_some_and(is_called);
        match &self.implemented {
            // not under each of its variants or functions
            Some(name) if is_taken => vec![name.clone()],
            _ => named.cloned().collect(),
        }
    }
}

/// The names in a text like `"{name:width$}"`, if it is one for `format!`.
fn captured(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    if !text.contains('{') {
        return found;
    }
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    let mut add = |name: &str| {
        if name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            found.insert(name.to_string());
        }
    };
    for (at, _) in text.match_indices('{') {
        let rest = &text[at + 1..];
        add(&rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())]);
    }
    for (at, _) in text.match_indices('$') {
        add(text[..at]
            .rsplit(|c| !is_part(c))
            .next()
            .unwrap_or_default());
    }
    found
}

/// Whether an item can declare names that are not in the source.
fn can_declare(item: &Item) -> bool {
    let attributes = match item {
        Item::Macro(item) if item.ident.is_none() => return true,
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        // syn does not know it
        _ => return true,
    };
    !attributes.iter().all(declares_nothing)
}

fn declares_nothing(attribute: &Attribute) -> bool {
    use syn::{Token, punctuated::Punctuated};

    let path = attribute.path();
    if path.is_ident("derive") {
        let derives = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        let is_known = |derive: &Meta| {
            let last = derive.path().segments.last();
            last.is_some_and(|last| DERIVES.iter().any(|name| last.ident == name))
        };
        return derives.is_ok_and(|derives| derives.iter().all(is_known));
    }
    let first = path.segments.first();
    first.is_some_and(|first| KNOWN.iter().any(|name| first.ident == name))
}

/// The names of the functions that a trait has.
fn functions(item: &syn::ItemTrait) -> impl Iterator<Item = String> {
    item.items.iter().filter_map(|item| match item {
        TraitItem::Fn(function) => Some(function.sig.ident.to_string()),
        _ => None,
    })
}

/// `impl From<A> for B` is about `From`, `A` and `B`.
fn subjects(item: &syn::ItemImpl) -> BTreeSet<String> {
    let mut names = identifiers(item.self_ty.to_token_stream());
    if let Some((path, _)) = &item.trait_
        && let Some(last) = path.segments.last()
    {
        names.extend(identifiers(last.to_token_stream()));
    }
    names
}

impl Include {
    /// The argument of the macro: a string, or `concat!` of the directory of
    /// the package and strings.
    fn of(argument: TokenStream) -> Self {
        use syn::parse::Parser;
        use syn::{Expr, ExprLit, Lit, Token, punctuated::Punctuated};

        let list = Punctuated::<Expr, Token![,]>::parse_terminated;
        let text = |expr: &Expr| match expr {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) => Some(text.value()),
            _ => None,
        };
        let parts = |stream: TokenStream| list.parse2(stream).unwrap_or_default();
        let arguments = parts(argument);
        let Some(first) = arguments.first() else {
            return Self::Computed;
        };
        if let Some(path) = text(first) {
            return Self::Beside(path);
        }
        let of_macro = |expr: &Expr, name: &str| match expr {
            Expr::Macro(call) if call.mac.path.is_ident(name) => {
                Some(parts(call.mac.tokens.clone()))
            }
            _ => None,
        };
        let Some(pieces) = of_macro(first, "concat") else {
            return Self::Computed;
        };
        let mut pieces = pieces.iter();
        let is_home = pieces.next().and_then(|first| of_macro(first, "env"));
        let is_home = is_home.and_then(|name| text(name.first()?));
        let rest: Option<String> = pieces.map(text).collect();
        match (is_home.as_deref(), rest) {
            (Some("CARGO_MANIFEST_DIR"), Some(rest)) => {
                Self::Package(rest.trim_start_matches('/').to_string())
            }
            _ => Self::Computed,
        }
    }
}

pub(super) fn source_of(stream: TokenStream) -> String {
    let mut found = Vec::new();
    tokens(stream, &mut found);
    fingerprint(found.iter().map(String::as_str))
}

pub(super) fn on(path: &[String], name: &str) -> Path {
    path.iter().cloned().chain([name.to_string()]).collect()
}

/// The names under which an item can be meant. An implementation belongs to
/// its type and its trait.
fn names(item: &Item) -> BTreeSet<String> {
    let name = match item {
        Item::Const(item) => &item.ident,
        Item::Enum(item) => {
            let variants = item.variants.iter().map(|variant| &variant.ident);
            let names = variants.chain([&item.ident]);
            return names.map(ToString::to_string).collect();
        }
        Item::ExternCrate(item) => &item.ident,
        Item::Fn(item) => &item.sig.ident,
        Item::Macro(item) => match &item.ident {
            Some(name) => name,
            // such as `thread_local!`, which can declare anything
            None => return identifiers(item.mac.tokens.clone()),
        },
        Item::Static(item) => &item.ident,
        Item::Struct(item) => &item.ident,
        // a method that the trait has itself is used without the name of the trait
        Item::Trait(item) => {
            return functions(item).chain([item.ident.to_string()]).collect();
        }
        Item::TraitAlias(item) => &item.ident,
        Item::Type(item) => &item.ident,
        Item::Union(item) => &item.ident,
        Item::Impl(item) => {
            let mut names = subjects(item);
            // a method of a trait can be used on a type of another crate
            names.extend(item.items.iter().filter_map(|item| match item {
                ImplItem::Fn(function) => Some(function.sig.ident.to_string()),
                _ => None,
            }));
            return names;
        }
        _ => return BTreeSet::new(),
    };
    BTreeSet::from([name.to_string()])
}

fn identifiers(stream: TokenStream) -> BTreeSet<String> {
    let trees = stream.into_iter();
    trees
        .flat_map(|tree| match tree {
            TokenTree::Ident(name) => BTreeSet::from([name.to_string()]),
            TokenTree::Group(group) => identifiers(group.stream()),
            _ => BTreeSet::new(),
        })
        .collect()
}

/// Every path that a `use` has. The name that it gives is the last part, and
/// `*` for all.
fn uses(tree: &UseTree, before: &mut Path, found: &mut BTreeSet<Path>) {
    match tree {
        UseTree::Path(path) => {
            before.push(path.ident.to_string());
            uses(&path.tree, before, found);
            before.pop();
        }
        UseTree::Name(name) => {
            found.insert(on(before, &name.ident.to_string()));
        }
        // under both names, so that the new one is found
        UseTree::Rename(rename) => {
            let path = on(before, &rename.ident.to_string());
            found.insert(on(&path, &format!("as {}", rename.rename)));
        }
        UseTree::Glob(_) => {
            found.insert(on(before, "*"));
        }
        UseTree::Group(group) => {
            for tree in &group.items {
                uses(tree, before, found);
            }
        }
    }
}
