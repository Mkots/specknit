//! Rust tests: from a tag in a source file to the names of tests.
//!
//! cargo-nextest reports the test binary and the module path of a test, but
//! neither file nor line. So the module tree of every target is followed from
//! its root file, which gives the binary and module path of each file, and the
//! function or module at the tag completes the name.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};
use serde::Deserialize;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, ExprLit, Item, ItemMod, Lit, Meta};

use super::{Declaration, ExpectedTest, Names, Selection, Suite, TestSources, Unresolved, real};
use crate::error::{Error, Result};

pub const SEPARATOR: &str = "::";

pub struct RustTests {
    targets: Vec<Target>,
    /// Where Cargo writes.
    target_directory: PathBuf,
    /// Files that Cargo reads, whether or not the trace sees them.
    sources: Vec<PathBuf>,
    lock_file: PathBuf,
    /// The file that was asked for last, because its tags come one after the
    /// other. An error says why it cannot be parsed.
    last: RefCell<Option<(PathBuf, Parsed)>>,
}

type Parsed = Rc<std::result::Result<syn::File, String>>;

/// A test binary and what is compiled into it.
struct Target {
    /// nextest's name for the binary.
    binary: String,
    /// Module path of each file. `#[path]` can include a file twice.
    files: HashMap<PathBuf, Vec<String>>,
    tests: Vec<ExpectedTest>,
    /// Full names of the modules.
    modules: HashSet<String>,
    /// Modules whose tests are unknown, and why.
    unknown: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: PathBuf,
    target_directory: PathBuf,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<CargoTarget>,
}

#[derive(Deserialize)]
struct CargoTarget {
    name: String,
    kind: Vec<String>,
    src_path: PathBuf,
    test: bool,
}

impl RustTests {
    pub fn load(root: &Path) -> Result<Self> {
        let output = Command::new("cargo")
            .args(["metadata", "--no-deps", "--offline", "--format-version=1"])
            .current_dir(root)
            .output()
            .map_err(|error| Error::usage(format!("cannot run cargo: {error}")))?;
        if !output.status.success() {
            return Err(Error::usage(format!(
                "`verify` needs a Cargo project, and `cargo metadata` failed in {}:\n{}",
                root.display(),
                String::from_utf8_lossy(&output.stderr).trim_end()
            )));
        }
        let metadata: Metadata = serde_json::from_slice(&output.stdout)
            .map_err(|error| Error::usage(format!("cannot read `cargo metadata`: {error}")))?;

        let mut sources = vec![metadata.workspace_root.join("Cargo.toml")];
        let mut targets = Vec::new();
        for package in &metadata.packages {
            sources.push(package.manifest_path.clone());
            for target in package.targets.iter().filter(|target| target.test) {
                let mut found = Target {
                    binary: binary_id(&package.name, target),
                    files: HashMap::new(),
                    tests: Vec::new(),
                    modules: HashSet::new(),
                    unknown: Vec::new(),
                };
                let dir = target.src_path.parent().unwrap_or(root);
                found.add_file(&target.src_path, dir, "");
                for index in 0..found.tests.len() {
                    found.tests[index].names =
                        found.function(&found.tests[index].path.join(SEPARATOR));
                }
                sources.extend(found.files.keys().cloned());
                targets.push(found);
            }
        }
        Ok(RustTests {
            targets,
            target_directory: metadata.target_directory,
            sources,
            lock_file: metadata.workspace_root.join("Cargo.lock"),
            last: RefCell::default(),
        })
    }

    fn parsed(&self, file: &Path) -> Parsed {
        if let Some((path, parsed)) = &*self.last.borrow()
            && path == file
        {
            return parsed.clone();
        }
        let text = std::fs::read_to_string(file).map_err(|error| error.to_string());
        let parsed = text.and_then(|text| {
            syn::parse_file(&text).map_err(|error| {
                let line = error.span().start().line;
                format!("the file cannot be parsed: {error} (line {line})")
            })
        });
        let parsed = Rc::new(parsed);
        *self.last.borrow_mut() = Some((file.to_path_buf(), parsed.clone()));
        parsed
    }
}

impl TestSources for RustTests {
    // [impl:verify/fr-005#1]
    /// The tests behind a tag, or the reason why there are none.
    fn select(&self, file: &Path, line: usize) -> std::result::Result<Vec<Selection>, Unresolved> {
        if file.extension().is_none_or(|extension| extension != "rs") {
            let reason = "only results of Rust tests are supported";
            return Err(Unresolved::Elsewhere(reason.to_string()));
        }
        let here = |reason: String| Unresolved::Here(reason);
        let parsed = self.parsed(file);
        let parsed = parsed.as_ref().as_ref();
        let parsed = parsed.map_err(|reason| here(reason.clone()))?;
        let (inner, is_module) = path_at(&parsed.items, line)
            .ok_or_else(|| here("the tag is not at a test function or a module of tests".into()))?;
        let file = real(file);
        let mut selections = Vec::new();
        for target in &self.targets {
            for module in target.files.get(&file).into_iter().flatten() {
                let path = join(module, &inner);
                if let Some((_, reason)) = target.unknown.iter().find(|(m, _)| is_at(m, &path)) {
                    return Err(here(reason.clone()));
                }
                let names = if is_module {
                    Names::Below(split(&path))
                } else {
                    target.function(&path)
                };
                selections.push(Selection {
                    suite: Suite::Name(target.binary.clone()),
                    tests: target.tests_in(&names),
                    names,
                    open: false,
                });
            }
        }
        if selections.is_empty() {
            let reason = "no test target of Cargo contains the file";
            return Err(Unresolved::Elsewhere(reason.to_string()));
        }
        Ok(selections)
    }

    fn declaration(
        &self,
        file: &Path,
        line: usize,
    ) -> std::result::Result<Declaration, Unresolved> {
        self.select(file, line)?;
        let text = std::fs::read_to_string(file).map_err(|error| error.to_string());
        text.and_then(|text| declaration(&text, line))
            .map_err(Unresolved::Here)
    }

    fn inputs(&self) -> &[PathBuf] {
        &self.sources
    }

    fn optional_inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.lock_file)
    }

    fn output_directory(&self) -> Option<&Path> {
        Some(&self.target_directory)
    }

    fn default_report(&self) -> Option<PathBuf> {
        Some(self.target_directory.join("nextest/default/junit.xml"))
    }
}

/// nextest's naming scheme for test binaries.
fn binary_id(package: &str, target: &CargoTarget) -> String {
    let kind = target.kind.first().map_or("lib", String::as_str);
    match kind {
        "test" => format!("{package}::{}", target.name),
        "bin" | "example" | "bench" => format!("{package}::{kind}/{}", target.name),
        // lib, rlib, cdylib, proc-macro, ...: a package has only one library
        _ => package.to_string(),
    }
}

impl Target {
    /// Record `file` as the module `module` and follow its `mod` lines.
    /// `dir` is where the files of its child modules are.
    fn add_file(&mut self, file: &Path, dir: &Path, module: &str) {
        let text = std::fs::read_to_string(file);
        // a missing file belongs to a module that is configured out
        if let Err(error) = &text
            && matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
        {
            return;
        }
        let modules = self.files.entry(real(file)).or_default();
        // `#[path]` can make a cycle, which rustc rejects
        if modules.iter().any(|known| is_at(module, known)) {
            return;
        }
        modules.push(module.to_string());
        let mut unknown = |reason| {
            let reason = format!("{} {reason}", file.display());
            self.unknown.push((module.to_string(), reason));
        };
        match text.map(|text| syn::parse_file(&text)) {
            Ok(Ok(parsed)) => {
                let beside = file.parent().unwrap_or(dir);
                self.add_items(&parsed.items, beside, dir, module);
            }
            Ok(Err(_)) => unknown("cannot be parsed".to_string()),
            Err(error) => unknown(format!("cannot be read: {error}")),
        }
    }

    /// `beside` is what `#[path]` is relative to.
    fn add_items(&mut self, items: &[Item], beside: &Path, dir: &Path, module: &str) {
        for item in items {
            match item {
                Item::Fn(function) if function.attrs.iter().any(is_test) => {
                    let name = function.sig.ident.to_string();
                    let path = join(module, &name);
                    let cases = function.attrs.iter().filter(|a| is_case(a)).count();
                    self.tests.push(ExpectedTest {
                        cases: cases.max(1),
                        names: Names::AtOrBelow(split(&path)),
                        path: split(&path),
                    });
                }
                Item::Mod(child) => self.add_module(child, beside, dir, module),
                _ => {}
            }
        }
    }

    fn add_module(&mut self, child: &ItemMod, beside: &Path, dir: &Path, module: &str) {
        let name = child.ident.to_string();
        let path = join(module, &name);
        self.modules.insert(path.clone());
        let file_name = name.trim_start_matches("r#");
        let explicit = child.attrs.iter().find_map(path_attribute);
        if let Some((_, items)) = &child.content {
            let dir = match explicit {
                Some(explicit) => beside.join(explicit),
                None => dir.join(file_name),
            };
            self.add_items(items, &dir, &dir, &path);
        } else if let Some(explicit) = explicit {
            // such a file is treated like a mod.rs
            let file = beside.join(explicit);
            let dir = file.parent().unwrap_or(beside).to_path_buf();
            self.add_file(&file, &dir, &path);
        } else {
            let children = dir.join(file_name);
            let flat = dir.join(format!("{file_name}.rs"));
            let file = if flat.is_file() {
                flat
            } else {
                children.join("mod.rs")
            };
            self.add_file(&file, &children, &path);
        }
    }

    /// Names of the function at `path`, once all modules are known.
    fn function(&self, path: &str) -> Names {
        if self.modules.contains(path) {
            Names::Only(split(path))
        } else {
            Names::AtOrBelow(split(path))
        }
    }

    // [impl:verify/fr-004#1]
    fn tests_in(&self, names: &Names) -> Vec<ExpectedTest> {
        let tests = self
            .tests
            .iter()
            .filter(|test| names.contain_path(&test.path));
        tests.cloned().collect()
    }
}

/// `sum::case_1` is at `sum`, and so is `sum` itself; `summary` is not. The
/// empty path is the crate.
fn is_at(test: &str, path: &str) -> bool {
    path.is_empty()
        || test
            .strip_prefix(path)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
}

fn join(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.to_string()
    } else {
        format!("{module}::{name}")
    }
}

/// The parts of a module path. The empty path is the crate.
pub fn split(path: &str) -> Vec<String> {
    let parts = path.split(SEPARATOR).filter(|part| !part.is_empty());
    parts.map(str::to_string).collect()
}

/// `#[test]`, `#[tokio::test]` and the like, `#[rstest]` and `#[test_case]`.
pub fn is_test(attribute: &Attribute) -> bool {
    let last = attribute.path().segments.last();
    last.is_some_and(|name| {
        ["test", "rstest", "test_case"]
            .iter()
            .any(|t| name.ident == t)
    })
}

/// `#[case(1)]` and `#[case::name(1)]` of rstest, and `#[test_case(1)]`.
fn is_case(attribute: &Attribute) -> bool {
    let segments = &attribute.path().segments;
    segments.first().is_some_and(|name| name.ident == "case")
        || segments
            .last()
            .is_some_and(|name| name.ident == "test_case")
}

pub fn path_attribute(attribute: &Attribute) -> Option<String> {
    let Meta::NameValue(meta) = &attribute.meta else {
        return None;
    };
    match &meta.value {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text),
            ..
        }) if meta.path.is_ident("path") => Some(text.value()),
        _ => None,
    }
}

// [impl:verify/fr-003#1]
/// The function or module that contains `line` or is the next item after it,
/// and whether it is a module.
fn path_at(items: &[Item], line: usize) -> Option<(String, bool)> {
    item_at(items, line).map(|(path, item)| (path, matches!(item, Item::Mod(_))))
}

fn item_at(items: &[Item], line: usize) -> Option<(String, &Item)> {
    // the span starts at the first attribute or doc comment
    let item = items.iter().find(|item| item.span().end().line >= line)?;
    match item {
        Item::Fn(function) => Some((function.sig.ident.to_string(), item)),
        Item::Mod(module) => {
            let name = module.ident.to_string();
            match &module.content {
                Some((brace, items)) if line > brace.span.open().start().line => {
                    item_at(items, line).map(|(inner, item)| (join(&name, &inner), item))
                }
                _ => Some((name, item)),
            }
        }
        _ => None,
    }
}

/// The function or module at `line`, or the reason why its source is not known.
fn declaration(text: &str, line: usize) -> std::result::Result<Declaration, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Not `syn::parse_file`: it cuts a first line with `#!` off, and the
    // positions would not fit the text.
    let stream: TokenStream = text.parse().map_err(|error| format!("{error}"))?;
    let parsed: syn::File = syn::parse2(stream).map_err(|error| error.to_string())?;
    let nothing = "the tag is not at a test function or a module of tests";
    let (path, item) = item_at(&parsed.items, line).ok_or(nothing)?;
    if let Some(module) = elsewhere(item) {
        return Err(format!("the module {module} is in another file"));
    }
    let span = item.span();
    let source = &text[span.byte_range()];
    let stream: TokenStream = source.parse().map_err(|error| format!("{error}"))?;
    let mut found = Vec::new();
    tokens(stream, &mut found);
    Ok(Declaration {
        path: split(&path),
        first_line: span.start().line,
        text: source.to_string(),
        tokens: found,
    })
}

/// A module at or below `item` whose content is not there.
fn elsewhere(item: &Item) -> Option<String> {
    let Item::Mod(module) = item else {
        return None;
    };
    match &module.content {
        Some((_, items)) => items.iter().find_map(elsewhere),
        None => Some(module.ident.to_string()),
    }
}

/// The tokens in order. Comments are none, and a doc comment, which is an
/// attribute, is left out.
pub fn tokens(stream: TokenStream, found: &mut Vec<String>) {
    let mut trees = stream.into_iter().peekable();
    while let Some(tree) = trees.next() {
        match tree {
            TokenTree::Punct(hash)
                if hash.as_char() == '#' && trees.next_if(is_documentation).is_some() => {}
            TokenTree::Punct(punct) => {
                // `&&` is not `& &`
                let joint = punct.spacing() == Spacing::Joint
                    && matches!(trees.peek(), Some(TokenTree::Punct(_)));
                found.push(format!(
                    "{}{}",
                    punct.as_char(),
                    if joint { "+" } else { "" }
                ));
            }
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                found.push(open.to_string());
                tokens(group.stream(), found);
                found.push(close.to_string());
            }
            tree => found.push(tree.to_string()),
        }
    }
}

/// Whether this is what follows the `#` of a doc comment.
fn is_documentation(tree: &TokenTree) -> bool {
    let TokenTree::Group(group) = tree else {
        return false;
    };
    let first = group.stream().into_iter().next();
    group.delimiter() == Delimiter::Bracket
        && matches!(first, Some(TokenTree::Ident(name)) if name == "doc")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(source: &str, line: usize) -> Option<(String, bool)> {
        path_at(&syn::parse_file(source).unwrap().items, line)
    }

    #[test]
    fn a_tag_belongs_to_the_function_or_module_around_or_after_it() {
        let source = "\
// 1
/// Doc.
#[test]
// 4
fn first() {
    // 6
}
// 8
mod inner {
    // 10
    #[test]
    fn second() {}
    // 13
}
// 15
use a::b;
// 17
mod outside;
// 19
";
        let expected = [
            (1, Some(("first", false))),
            (4, Some(("first", false))),
            (6, Some(("first", false))),
            (8, Some(("inner", true))),
            (10, Some(("inner::second", false))),
            (13, None),
            (15, None),
            (17, Some(("outside", true))),
            (19, None),
        ];
        for (line, path) in expected {
            let path = path.map(|(path, is_module)| (path.to_string(), is_module));
            assert_eq!(at(source, line), path, "line {line}");
        }
    }

    #[test]
    fn the_tokens_of_a_declaration_are_its_meaning() {
        let tokens = |source: &str| declaration(source, 1).unwrap().tokens;
        let source = "#[test]\nfn pays() { assert!(a && b, \"a b\"); }";
        for same in [
            "// 1\n/// Doc.\n#[test]\nfn pays() {\n    // 5\n    assert!(a && b, \"a b\");\n}\nfn other() {}",
            "\u{feff}#[test] /* x */ fn pays() { assert!( a&&b , \"a b\" ) ; }",
        ] {
            assert_eq!(tokens(same), tokens(source), "{same}");
        }
        for other in [
            "#[test]\nfn pays() { assert!(a & &b, \"a b\"); }",
            "#[test]\nfn pays() { assert!(a && b, \"a  b\"); }",
            "#[test]\n#[ignore]\nfn pays() { assert!(a && b, \"a b\"); }",
        ] {
            assert_ne!(tokens(other), tokens(source), "{other}");
        }
    }

    #[test]
    fn a_declaration_is_cut_out_of_its_file() {
        let source =
            "use é::ü;\nmod inner {\n    // 3\n    #[test]\n    fn a() { \"ö\"; }\n    mod b;\n}\n";
        let found = declaration(source, 3).unwrap();
        assert_eq!(found.path, ["inner", "a"]);
        assert_eq!(found.first_line, 4);
        assert_eq!(found.text, "#[test]\n    fn a() { \"ö\"; }");
        let reason = declaration(source, 2).unwrap_err();
        assert_eq!(reason, "the module b is in another file");
    }

    #[test]
    fn a_name_is_not_a_prefix_of_a_longer_word() {
        assert!(is_at("sum", "sum"));
        assert!(is_at("sum::case_1", "sum"));
        assert!(!is_at("summary", "sum"));
        assert!(!is_at("a::sum", "sum"));
    }
}
