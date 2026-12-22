//! The Rust adapter: from a tag in a source file to the names of tests.
//!
//! cargo-nextest reports the test binary and the module path of a test, but
//! neither file nor line. So the module tree of every target is followed from
//! its root file, which gives the binary and module path of each file, and the
//! function or module at the tag completes the name.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, ExprLit, Item, ItemMod, Lit, Meta};

use crate::error::{Error, Result};

/// Shown when there are no usable results.
pub const HINT: &str = "Run `cargo nextest run --no-fail-fast`, with these lines in .config/nextest.toml:\n  \
     [profile.default.junit]\n  path = \"junit.xml\"\n  report-skipped = \"all\"";

pub struct RustTests {
    targets: Vec<Target>,
    /// Where Cargo writes.
    pub target_directory: PathBuf,
    /// Files that Cargo reads, whether or not the trace sees them.
    pub sources: Vec<PathBuf>,
}

/// A test binary and what is compiled into it.
struct Target {
    /// nextest's name for the binary.
    binary: String,
    /// Module path of each file. `#[path]` can include a file twice.
    files: HashMap<PathBuf, Vec<String>>,
    tests: Vec<TestFunction>,
    /// Full names of the modules.
    modules: HashSet<String>,
    /// Module and path of files that `syn` cannot parse, whose tests are
    /// therefore unknown.
    unparsed: Vec<(String, PathBuf)>,
}

/// The tests one tag stands for, in one test binary.
pub struct Selection {
    pub binary: String,
    names: Names,
    /// Tests that the source defines there. Macros can add more.
    pub tests: Vec<TestFunction>,
}

#[derive(Debug, Clone)]
pub struct TestFunction {
    pub path: String,
    /// How many results it has at least: one for each `#[case]`.
    pub cases: usize,
    names: Names,
}

/// Which names in the results belong to a function or module.
#[derive(Debug, Clone)]
enum Names {
    /// A function that shares its name with a module, which owns the longer
    /// names.
    Only(String),
    /// A function. A parameterized one gives names like `sum::case_1`.
    AtOrBelow(String),
    /// A module.
    Below(String),
}

impl Names {
    fn contain(&self, test: &str) -> bool {
        match self {
            Names::Only(path) => test == path,
            Names::AtOrBelow(path) => is_at(test, path),
            Names::Below(path) => test != path && is_at(test, path),
        }
    }
}

impl Selection {
    pub fn contains(&self, test: &str) -> bool {
        self.names.contain(test)
    }
}

impl TestFunction {
    pub fn produces(&self, test: &str) -> bool {
        self.names.contain(test)
    }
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

        let mut sources = vec![
            metadata.workspace_root.join("Cargo.toml"),
            metadata.workspace_root.join("Cargo.lock"),
        ];
        let mut targets = Vec::new();
        for package in &metadata.packages {
            sources.push(package.manifest_path.clone());
            for target in package.targets.iter().filter(|target| target.test) {
                let mut found = Target {
                    binary: binary_id(&package.name, target),
                    files: HashMap::new(),
                    tests: Vec::new(),
                    modules: HashSet::new(),
                    unparsed: Vec::new(),
                };
                let dir = target.src_path.parent().unwrap_or(root);
                found.add_file(&target.src_path, dir, "");
                for index in 0..found.tests.len() {
                    found.tests[index].names = found.function(&found.tests[index].path);
                }
                sources.extend(found.files.keys().cloned());
                targets.push(found);
            }
        }
        Ok(RustTests {
            targets,
            target_directory: metadata.target_directory,
            sources,
        })
    }

    pub fn default_report(&self) -> PathBuf {
        self.target_directory.join("nextest/default/junit.xml")
    }

    // [impl:verify/fr-005#1]
    /// The tests behind a tag, or the reason why there are none.
    pub fn select(&self, file: &Path, line: usize) -> std::result::Result<Vec<Selection>, String> {
        if file.extension().is_none_or(|extension| extension != "rs") {
            return Err("only results of Rust tests are supported".to_string());
        }
        let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
        let parsed = syn::parse_file(&text).map_err(|error| {
            let line = error.span().start().line;
            format!("the file cannot be parsed: {error} (line {line})")
        })?;
        let (inner, is_module) = path_at(&parsed.items, line)
            .ok_or("the tag is not at a test function or a module of tests")?;
        let file = real(file);
        let mut selections = Vec::new();
        for target in &self.targets {
            for module in target.files.get(&file).into_iter().flatten() {
                let path = join(module, &inner);
                if let Some((_, file)) = target.unparsed.iter().find(|(m, _)| is_at(m, &path)) {
                    return Err(format!("{} cannot be parsed", file.display()));
                }
                let names = if is_module {
                    Names::Below(path)
                } else {
                    target.function(&path)
                };
                selections.push(Selection {
                    binary: target.binary.clone(),
                    tests: target.tests_in(&names),
                    names,
                });
            }
        }
        if selections.is_empty() {
            return Err("no test target of Cargo contains the file".to_string());
        }
        Ok(selections)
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
        // a missing file belongs to a module that is configured out
        let Ok(text) = std::fs::read_to_string(file) else {
            return;
        };
        let modules = self.files.entry(real(file)).or_default();
        // `#[path]` can make a cycle, which rustc rejects
        if modules.iter().any(|known| is_at(module, known)) {
            return;
        }
        modules.push(module.to_string());
        match syn::parse_file(&text) {
            Ok(parsed) => {
                let beside = file.parent().unwrap_or(dir);
                self.add_items(&parsed.items, beside, dir, module);
            }
            Err(_) => self.unparsed.push((module.to_string(), file.to_path_buf())),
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
                    self.tests.push(TestFunction {
                        cases: cases.max(1),
                        names: Names::AtOrBelow(path.clone()),
                        path,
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
            Names::Only(path.to_string())
        } else {
            Names::AtOrBelow(path.to_string())
        }
    }

    // [impl:verify/fr-004#1]
    fn tests_in(&self, names: &Names) -> Vec<TestFunction> {
        let tests = self.tests.iter().filter(|test| names.contain(&test.path));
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

/// Symbolic links resolved, so that Cargo's and flashtrace's paths compare.
fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// `#[test]`, `#[tokio::test]` and the like, `#[rstest]` and `#[test_case]`.
fn is_test(attribute: &Attribute) -> bool {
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

fn path_attribute(attribute: &Attribute) -> Option<String> {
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
    // the span starts at the first attribute or doc comment
    let item = items.iter().find(|item| item.span().end().line >= line)?;
    match item {
        Item::Fn(function) => Some((function.sig.ident.to_string(), false)),
        Item::Mod(module) => {
            let name = module.ident.to_string();
            match &module.content {
                Some((brace, items)) if line > brace.span.open().start().line => {
                    path_at(items, line).map(|(inner, is_module)| (join(&name, &inner), is_module))
                }
                _ => Some((name, true)),
            }
        }
        _ => None,
    }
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
    fn a_name_is_not_a_prefix_of_a_longer_word() {
        assert!(is_at("sum", "sum"));
        assert!(is_at("sum::case_1", "sum"));
        assert!(!is_at("summary", "sum"));
        assert!(!is_at("a::sum", "sum"));
    }
}
