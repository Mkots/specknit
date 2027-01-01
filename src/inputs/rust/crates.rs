//! The crates of a project, and the file of each module.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use super::super::files::{below, is_inside, name_of, parent};
use super::super::{Content, Files};
use super::source::{Path, on};

/// One target of Cargo.
pub(in crate::inputs) struct Crate {
    /// The file it starts with.
    root: String,
    /// Directory of the package.
    pub(super) home: String,
    /// How other crates call it, if they can.
    pub(super) library: Option<String>,
    pub(super) dependencies: BTreeSet<String>,
}

/// The files of a crate, by module, and those that are not there.
#[derive(Default)]
pub(in crate::inputs) struct Tree {
    pub(super) files: BTreeMap<Path, String>,
    pub(super) missing: BTreeMap<Path, String>,
    /// The modules that only tests have.
    pub(super) tests: BTreeSet<Path>,
    /// What has to be true for a module to be there at all.
    pub(super) conditions: BTreeMap<Path, Vec<String>>,
    index: OnceCell<Index>,
}

/// Where a crate has what is used without saying where it is.
#[derive(Default)]
pub(super) struct Index {
    /// `macro_rules!`, by name.
    pub(super) macros: Spots,
    /// Implementations, by the types and the trait that they are about.
    pub(super) impls: Spots,
}

/// A name, and where something for it is: the file, and the path in it.
type Spots = BTreeMap<String, BTreeSet<(String, Path)>>;

// [impl:review-inputs/fr-004-crates#2]
impl Files {
    /// The crate with a file, and the module that the file is. The one that
    /// starts with the test comes first.
    pub(super) fn crate_of(&self, file: &str, start: &str) -> Option<(usize, Path)> {
        let key = (file.to_string(), start.to_string());
        if let Some(found) = self.homes.borrow().get(&key) {
            return found.clone();
        }
        let found = self.find_crate(file, start);
        self.homes.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_crate(&self, file: &str, start: &str) -> Option<(usize, Path)> {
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

    pub(super) fn crates(&self) -> &[Crate] {
        self.crates.get_or_init(|| self.find_crates())
    }

    pub(super) fn index<'a>(&self, tree: &'a Tree) -> &'a Index {
        tree.index.get_or_init(|| {
            let mut index = Index::default();
            let files: BTreeSet<&String> = tree.files.values().collect();
            for file in files {
                let content = self.content(file);
                let Content::Rust(source) = &*content else {
                    continue;
                };
                for part in &source.items {
                    let spot = |name: &str| (file.clone(), on(&part.inside, name));
                    for name in part.names.iter().filter(|_| part.is_macro) {
                        let spots = index.macros.entry(name.clone()).or_default();
                        spots.insert(spot(name));
                    }
                    for name in &part.subjects {
                        for meaning in source.meanings(name) {
                            index.impls.entry(meaning).or_default().insert(spot(name));
                        }
                    }
                }
            }
            index
        })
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

    pub(super) fn tree(&self, at: usize) -> Rc<Tree> {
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

pub(in crate::inputs) type Trees = HashMap<usize, Rc<Tree>>;

/// The crate with a file and its module there, by the file and that of the test.
pub(in crate::inputs) type Homes = HashMap<(String, String), Option<(usize, Path)>>;
