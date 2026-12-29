//! What Rust leads to.
//!
//! In the file of the test it is single items, by the names that occur in the
//! test. Of other modules it is the whole file, because a method or a macro
//! need not be named where it is used.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{ImplItem, Item, ItemMod, TraitItem, UseTree};

use super::files::{below, fingerprint, is_inside, name_of, parent};
use super::places::{conditions, is_for_tests};
use super::{Content, Doubt, Files, Import, Input, Node, Step};
use crate::runners::rust_tests::{path_attribute, tokens};

/// Module path from the root of a crate.
type Path = Vec<String>;

#[derive(Debug)]
pub struct Source {
    /// Without modules that have a body: their items are here instead.
    items: Vec<Part>,
    /// `mod x;` and `mod x { }`
    modules: Vec<Module>,
    source: String,
}

#[derive(Debug)]
struct Module {
    /// In the file, with its own name at the end.
    path: Path,
    explicit: Option<String>,
    has_body: bool,
    /// `#[cfg(test)]`
    is_for_tests: bool,
    /// `#[cfg(...)]` of any kind.
    conditions: Vec<String>,
}

#[derive(Debug)]
struct Part {
    /// Modules in the file around it.
    inside: Path,
    /// What it declares.
    names: BTreeSet<String>,
    first_line: usize,
    last_line: usize,
    source: String,
    /// Every identifier in it.
    mentions: BTreeSet<String>,
    /// `a::b::c`, also with one part for a `use`.
    paths: BTreeSet<Path>,
    includes: Vec<(Include, usize)>,
    is_use: bool,
    /// It declares something that is no trait, function or macro.
    is_type_or_value: bool,
}

#[derive(Debug)]
enum Include {
    /// From the file.
    Beside(String),
    /// From the directory of the package.
    Package(String),
    Computed,
}

/// One target of Cargo.
pub(super) struct Crate {
    /// The file it starts with.
    root: String,
    /// Directory of the package.
    home: String,
    /// How other crates call it, if they can.
    library: Option<String>,
    dependencies: BTreeSet<String>,
}

/// The files of a crate, by module, and those that are not there.
#[derive(Default)]
pub(super) struct Tree {
    files: BTreeMap<Path, String>,
    missing: BTreeMap<Path, String>,
    /// The modules that only tests have.
    tests: BTreeSet<Path>,
    /// What has to be true for a module to be there at all.
    conditions: BTreeMap<Path, Vec<String>>,
}

impl Source {
    pub fn new(file: &syn::File) -> Self {
        let mut source = Self {
            items: Vec::new(),
            modules: Vec::new(),
            source: source_of(file.to_token_stream()),
        };
        source.add(&file.items, &[]);
        source
    }

    /// The fingerprint of the file.
    pub fn whole(&self) -> &str {
        &self.source
    }

    fn add(&mut self, items: &[Item], inside: &[String]) {
        for item in items {
            let Item::Mod(module) = item else {
                self.items.push(Part::new(item, inside));
                continue;
            };
            let path = on(inside, &module.ident.to_string());
            if let Some((_, items)) = &module.content {
                self.add(items, &path);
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
    fn new(item: &Item, inside: &[String]) -> Self {
        let stream = item.to_token_stream();
        let mut part = Self {
            inside: inside.to_vec(),
            names: names(item),
            first_line: item.span().start().line,
            last_line: item.span().end().line,
            source: source_of(stream.clone()),
            mentions: BTreeSet::new(),
            paths: BTreeSet::new(),
            includes: Vec::new(),
            is_use: false,
            is_type_or_value: matches!(
                item,
                Item::Const(_)
                    | Item::Enum(_)
                    | Item::Static(_)
                    | Item::Struct(_)
                    | Item::Type(_)
                    | Item::Union(_)
            ),
        };
        if let Item::Use(item) = item {
            part.is_use = true;
            uses(&item.tree, &mut Vec::new(), &mut part.paths);
        } else {
            part.scan(stream);
        }
        part
    }

    fn scan(&mut self, stream: TokenStream) {
        let trees: Vec<TokenTree> = stream.into_iter().collect();
        let is = |at: usize, c: char| matches!(trees.get(at), Some(TokenTree::Punct(p)) if p.as_char() == c);
        let mut at = 0;
        while at < trees.len() {
            match &trees[at] {
                TokenTree::Group(group) => self.scan(group.stream()),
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
                    self.mentions.insert(path[0].clone());
                    if path.len() > 1 {
                        self.paths.insert(path);
                    }
                    at = end;
                }
                _ => {}
            }
            at += 1;
        }
    }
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

fn source_of(stream: TokenStream) -> String {
    let mut found = Vec::new();
    tokens(stream, &mut found);
    fingerprint(found.iter().map(String::as_str))
}

fn on(path: &[String], name: &str) -> Path {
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
            let methods = item.items.iter().filter_map(|item| match item {
                TraitItem::Fn(function) => Some(&function.sig.ident),
                _ => None,
            });
            let names = methods.chain([&item.ident]);
            return names.map(ToString::to_string).collect();
        }
        Item::TraitAlias(item) => &item.ident,
        Item::Type(item) => &item.ident,
        Item::Union(item) => &item.ident,
        Item::Impl(item) => {
            let mut names = identifiers(item.self_ty.to_token_stream());
            if let Some((path, _)) = &item.trait_ {
                names.extend(path.segments.last().map(|last| last.ident.to_string()));
            }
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

/// Where a path leads.
enum Place {
    /// A file, the module in it, and what is left of the path.
    Module(String, Path, Path),
    Package(String),
    Missing(String),
    /// The standard library, a type, a variable.
    Nowhere,
}

// [impl:review-inputs/fr-004#1]
impl Files {
    pub(super) fn rust_test(&self, file: &str, line: usize) -> Step {
        let mut step = Step::default();
        let content = self.content(file);
        let Content::Rust(source) = &*content else {
            return step;
        };
        let parts = source.items.iter();
        let mut tests: Vec<&Part> = parts
            .filter(|part| part.first_line <= line && line <= part.last_line)
            .collect();
        if tests.is_empty() {
            // the tag is at a module: every test in it
            let file = self.source(file);
            let inside = file.rust().ok();
            let inside = inside.and_then(|rust| module_at(&rust.tree.items, line));
            let inside = inside.unwrap_or_default();
            let parts = source.items.iter();
            tests = parts
                .filter(|part| part.inside.starts_with(&inside))
                .collect();
        }
        for test in &tests {
            self.follow_rust(file, file, source, test, &mut step);
        }
        // Its own source is what the review is about.
        step.next.retain(|node| match node {
            Node::Name(_, name) => !tests.iter().any(|test| test.is_named(name)),
            _ => true,
        });
        let nextest = ".config/nextest.toml".to_string();
        if self.exists(&nextest) {
            step.next.push(Node::Whole(nextest));
        }
        step
    }

    pub(super) fn rust_step(&self, node: &Node, source: &Source, start: &str) -> Step {
        let mut step = Step::default();
        let file = node.file();
        if let Node::Name(_, name) = node {
            let parts = source.items.iter().filter(|part| !part.is_use);
            let parts: Vec<&Part> = parts.filter(|part| part.is_named(name)).collect();
            if !parts.is_empty() {
                let sources = parts
                    .iter()
                    .map(|part| (part.source.as_str(), part.first_line));
                step.inputs.push(Input::declaration(file, name, sources));
            }
            for part in parts {
                self.follow_rust(file, start, source, part, &mut step);
            }
            return step;
        }
        // The test is in this file, and its review is about the test itself.
        if file == start && !matches!(node, Node::Named(_)) {
            return step;
        }
        step.inputs.push(Input::file(file, &source.source));
        for part in &source.items {
            self.follow_paths(file, start, part, &mut step);
        }
        step
    }

    /// Everything that a part of the file with the test names.
    fn follow_rust(&self, file: &str, start: &str, source: &Source, part: &Part, step: &mut Step) {
        // What is outside of its modules in a file with code is that code.
        let least = usize::from(self.is_code(file));
        let scopes = (least..=part.inside.len()).rev();
        let scopes: Vec<&[String]> = scopes.map(|length| &part.inside[..length]).collect();
        for scope in &scopes {
            let parts = source.items.iter().filter(|other| other.inside == **scope);
            for other in parts {
                if other.is_use {
                    let paths = other.paths.iter().filter(|path| {
                        let name = path.last().map(String::as_str).unwrap_or_default();
                        let name = name.strip_prefix("as ").unwrap_or(name);
                        let name = match name {
                            "self" => path.iter().rev().nth(1).map_or("", String::as_str),
                            name => name,
                        };
                        // a trait can be used without its name
                        name == "*"
                            || name == "_"
                            || part.mentions.contains(name)
                            || (name.starts_with(char::is_uppercase)
                                && self.may_be_trait(file, start, scope, path))
                    });
                    for path in paths {
                        self.note(step, || {
                            self.used(file, start, scope, path, other.first_line)
                        });
                        self.follow_path(file, start, scope, path, step);
                    }
                    continue;
                }
                let names = other.names.intersection(&part.mentions);
                let nodes = names.map(|name| on(scope, name).join("::"));
                step.next
                    .extend(nodes.map(|name| Node::Name(file.to_string(), name)));
            }
        }
        self.follow_paths(file, start, part, step);
    }

    /// What a path of a `use` gives a name to.
    fn used(
        &self,
        file: &str,
        start: &str,
        scope: &[String],
        path: &[String],
        line: usize,
    ) -> Import {
        let last = path.last().map(String::as_str).unwrap_or_default();
        let (from, original) = match self.place(file, start, scope, path) {
            Place::Module(found, inside, rest) => (found, [inside, rest].concat()),
            _ => (path.join("::"), Vec::new()),
        };
        Import {
            file: file.to_string(),
            name: on(scope, last.strip_prefix("as ").unwrap_or(last)).join("::"),
            from,
            original: Some(original.join("::")),
            written: path.join("::"),
            line,
        }
    }

    /// What the modules around a file demand, where they declare it.
    pub(super) fn conditions_of(&self, file: &str) -> Vec<String> {
        let Some((at, path)) = self.crate_of(file, file) else {
            return Vec::new();
        };
        let tree = self.tree(at);
        let around = (1..=path.len()).filter_map(|length| tree.conditions.get(&path[..length]));
        around.flatten().cloned().collect()
    }

    /// The files of a module that is declared in a file, without those that only
    /// tests have. `None` if nobody can tell.
    pub(super) fn module_files(&self, file: &str, module: &[String]) -> Option<BTreeSet<String>> {
        let (at, base) = self.crate_of(file, file)?;
        let tree = self.tree(at);
        let path = [base.as_slice(), module].concat();
        if !tree.files.contains_key(&path) || tree.missing.keys().any(|m| m.starts_with(&path)) {
            return None;
        }
        let is_code = |found: &&Path| {
            let is_test = |test: &Path| test.len() > path.len() && found.starts_with(test);
            found.starts_with(&path) && !tree.tests.iter().any(is_test)
        };
        let paths = tree.files.keys().filter(is_code);
        Some(paths.map(|path| tree.files[path].clone()).collect())
    }

    /// Whether an import that is not named can matter, through a method of it.
    fn may_be_trait(&self, file: &str, start: &str, scope: &[String], path: &[String]) -> bool {
        let Place::Module(found, inside, rest) = self.place(file, start, scope, path) else {
            return true;
        };
        let content = self.content(&found);
        let (Content::Rust(source), Some(name)) = (&*content, rest.first()) else {
            return true;
        };
        let mut parts = source.items.iter().filter(|part| part.inside == inside);
        !parts.any(|part| part.is_type_or_value && part.names.contains(name))
    }

    fn follow_paths(&self, file: &str, start: &str, part: &Part, step: &mut Step) {
        for path in &part.paths {
            self.follow_path(file, start, &part.inside, path, step);
        }
        for (include, line) in &part.includes {
            let path = match include {
                Include::Beside(path) => self.join(parent(file), path),
                Include::Package(path) => {
                    let home = self.crate_of(file, start);
                    home.and_then(|(at, _)| self.join(&self.crates()[at].home, path))
                }
                Include::Computed => None,
            };
            match path.filter(|path| self.exists(path)) {
                Some(path) => step.next.push(Node::Whole(path)),
                None => step.doubts.push(Doubt {
                    file: file.to_string(),
                    line: *line,
                    message: format!(
                        "it is not known which file is included; name it in [[scenarios.inputs]] of specknit.toml, with `of = [\"{file}\"]`"
                    ),
                }),
            }
        }
    }

    fn follow_path(
        &self,
        file: &str,
        start: &str,
        scope: &[String],
        path: &[String],
        step: &mut Step,
    ) {
        match self.place(file, start, scope, path) {
            Place::Module(found, _, _) if found != file => step.next.push(Node::Whole(found)),
            // another module in the same file
            Place::Module(_, inside, rest) if file == start => {
                let name = rest.first().map(String::as_str).unwrap_or_default();
                let known = inside.len() >= usize::from(self.is_code(file));
                if known && !matches!(name, "" | "*" | "self") {
                    let name = on(&inside, name).join("::");
                    step.next.push(Node::Name(file.to_string(), name));
                }
            }
            Place::Package(name) => step.inputs.push(Input::package(&name)),
            Place::Missing(name) => step.doubts.push(Doubt {
                file: file.to_string(),
                line: 1,
                message: format!("the file of the module {name} does not exist"),
            }),
            Place::Module(..) | Place::Nowhere => {}
        }
    }

    fn place(&self, file: &str, start: &str, scope: &[String], path: &[String]) -> Place {
        let Some((at, module)) = self.crate_of(file, start) else {
            return Place::Nowhere;
        };
        let here = &self.crates()[at];
        let mut tree = self.tree(at);
        let mut current: Path = module.iter().chain(scope).cloned().collect();
        let mut rest = path;
        let mut is_known = false;
        while let Some((first, others)) = rest.split_first() {
            match first.as_str() {
                "crate" if !is_known => current.clear(),
                "self" => {}
                "super" => {
                    current.pop();
                }
                _ => break,
            }
            is_known = true;
            rest = others;
        }
        if !is_known {
            let Some(first) = rest.first() else {
                return Place::Nowhere;
            };
            let child = on(&current, first);
            if !tree.files.contains_key(&child) && !tree.missing.contains_key(&child) {
                let mut crates = self.crates().iter();
                let library = crates.position(|other| {
                    other.library.as_deref() == Some(first)
                        && (other.home == here.home || here.dependencies.contains(first))
                });
                match library {
                    Some(other) => {
                        tree = self.tree(other);
                        current.clear();
                        rest = &rest[1..];
                    }
                    None if here.dependencies.contains(first) => {
                        return Place::Package(first.clone());
                    }
                    None => return Place::Nowhere,
                }
            }
        }
        while let Some((first, others)) = rest.split_first() {
            let child = on(&current, first);
            if let Some(name) = tree.missing.get(&child) {
                return Place::Missing(name.clone());
            }
            if !tree.files.contains_key(&child) {
                break;
            }
            current = child;
            rest = others;
        }
        let Some(found) = tree.files.get(&current) else {
            return Place::Nowhere;
        };
        // the part of the module path that is in the file
        let mut outer = current.len();
        while outer > 0 && tree.files.get(&current[..outer - 1]) == Some(found) {
            outer -= 1;
        }
        Place::Module(found.clone(), current.split_off(outer), rest.to_vec())
    }

    /// The crate with a file, and the module that the file is. The one that
    /// starts with the test comes first.
    fn crate_of(&self, file: &str, start: &str) -> Option<(usize, Path)> {
        let crates = self.crates();
        let mut order: Vec<usize> = (0..crates.len()).collect();
        order.sort_by_key(|at| {
            let root = &crates[*at].root;
            (root != start, root != file, crates[*at].library.is_none())
        });
        order.into_iter().find_map(|at| {
            let tree = self.tree(at);
            // the shortest path is that of the file, not of a module in it
            let mut modules = tree.files.iter().filter(|(_, other)| *other == file);
            let first = modules.next()?.0;
            let shortest = modules.fold(first, |a, (b, _)| if b.len() < a.len() { b } else { a });
            Some((at, shortest.clone()))
        })
    }

    fn crates(&self) -> &[Crate] {
        self.crates.get_or_init(|| self.find_crates())
    }

    fn find_crates(&self) -> Vec<Crate> {
        let mut crates = Vec::new();
        let manifests = self.listed().iter();
        for file in manifests.filter(|file| name_of(file) == "Cargo.toml") {
            let manifest = self.text(file);
            let Some(manifest) = manifest.and_then(|text| text.parse::<toml::Table>().ok()) else {
                continue;
            };
            let Some(name) = manifest
                .get("package")
                .and_then(|p| p.get("name")?.as_str())
            else {
                continue;
            };
            let home = parent(file).to_string();
            let dependencies = dependencies(&manifest);
            let library = manifest.get("lib");
            let field = |field: &str| Some(library?.get(field)?.as_str()?.to_string());
            let library = field("name").unwrap_or_else(|| name.replace('-', "_"));
            let root = field("path").unwrap_or_else(|| "src/lib.rs".to_string());
            // A path that leaves the project stays as it is, and is a doubt.
            let place = |path: &str| {
                let inside = self.join(&home, path);
                inside.unwrap_or_else(|| below(&home, path))
            };
            let library_root = place(&root);
            let mut roots = BTreeSet::from([below(&home, "src/main.rs"), library_root.clone()]);
            for kind in ["bin", "test", "bench", "example"] {
                let targets = manifest.get(kind).and_then(toml::Value::as_array);
                let paths = targets.into_iter().flatten();
                let paths = paths.filter_map(|target| target.get("path")?.as_str());
                roots.extend(paths.map(place));
            }
            for dir in ["src/bin", "tests", "benches", "examples"] {
                let start = below(&home, dir) + "/";
                let inside = self.listed().iter();
                let inside = inside.filter_map(|file| Some((file, file.strip_prefix(&start)?)));
                let is_root = |path: &str| match path.split_once('/') {
                    None => path.ends_with(".rs"),
                    Some((_, name)) => name == "main.rs",
                };
                let found = inside.filter(|(_, path)| is_root(path));
                roots.extend(found.map(|(file, _)| file.clone()));
            }
            roots.retain(|root| self.exists(root) || !is_inside(root));
            crates.extend(roots.into_iter().map(|root| Crate {
                library: (root == library_root).then(|| library.clone()),
                home: home.clone(),
                dependencies: dependencies.clone(),
                root,
            }));
        }
        crates
    }

    fn tree(&self, at: usize) -> Rc<Tree> {
        if let Some(tree) = self.trees.borrow().get(&at) {
            return tree.clone();
        }
        let root = &self.crates()[at].root;
        let mut tree = Tree::default();
        self.grow(&mut tree, root, parent(root), &[]);
        let tree = Rc::new(tree);
        self.trees.borrow_mut().insert(at, tree.clone());
        tree
    }

    /// Add a file and the modules in it. `dir` is where the files of its child
    /// modules are.
    fn grow(&self, tree: &mut Tree, file: &str, dir: &str, module: &[String]) {
        const DEEPEST: usize = 64;
        tree.files.insert(module.to_vec(), file.to_string());
        let content = self.content(file);
        let Content::Rust(source) = &*content else {
            return;
        };
        if module.len() > DEEPEST {
            return;
        }
        for child in &source.modules {
            let path: Path = module.iter().chain(&child.path).cloned().collect();
            if !child.conditions.is_empty() {
                tree.conditions
                    .insert(path.clone(), child.conditions.clone());
            }
            if child.is_for_tests {
                tree.tests.insert(path.clone());
            }
            if child.has_body {
                tree.files.insert(path, file.to_string());
                continue;
            }
            let (name, around) = child.path.split_last().expect("a module has a name");
            let name = name.trim_start_matches("r#");
            let candidates = match &child.explicit {
                // such a file is treated like a mod.rs
                Some(explicit) => {
                    let beside = below(parent(file), &around.join("/"));
                    let found = self.join(&beside, explicit).unwrap_or_default();
                    let dir = parent(&found).to_string();
                    vec![(found, dir)]
                }
                None => {
                    let dir = around
                        .iter()
                        .fold(dir.to_string(), |dir, name| below(&dir, name));
                    let children = below(&dir, name);
                    vec![
                        (below(&dir, &format!("{name}.rs")), children.clone()),
                        (below(&children, "mod.rs"), children),
                    ]
                }
            };
            match candidates.iter().find(|(file, _)| self.exists(file)) {
                Some((file, dir)) => self.grow(tree, file, dir, &path),
                None => {
                    tree.missing.insert(path.clone(), path.join("::"));
                }
            }
        }
    }
}

impl Part {
    /// Whether the name with its modules in the file means this.
    fn is_named(&self, name: &str) -> bool {
        let (inside, name) = name.rsplit_once("::").unwrap_or(("", name));
        self.inside.join("::") == inside && self.names.contains(name)
    }
}

/// The names of the crates that code in the package can use.
fn dependencies(manifest: &toml::Table) -> BTreeSet<String> {
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    let tables = kinds.iter().filter_map(|kind| manifest.get(*kind));
    let targets = manifest.get("target").and_then(toml::Value::as_table);
    let targets = targets.into_iter().flat_map(|targets| targets.values());
    let targets = targets.flat_map(|target| kinds.iter().filter_map(|kind| target.get(*kind)));
    let names = tables.chain(targets).filter_map(toml::Value::as_table);
    names
        .flat_map(|table| table.keys())
        .map(|name| name.replace('-', "_"))
        .collect()
}

/// The module with a body that starts at the line or is the next one after it.
fn module_at(items: &[Item], line: usize) -> Option<Path> {
    let item = items.iter().find(|item| item.span().end().line >= line)?;
    let Item::Mod(module) = item else {
        return None;
    };
    let name = vec![module.ident.to_string()];
    match &module.content {
        Some((brace, items)) if line > brace.span.open().start().line => {
            Some([name, module_at(items, line)?].concat())
        }
        _ => Some(name),
    }
}

pub(super) type Trees = HashMap<usize, Rc<Tree>>;
