//! The modules of `src/lib.rs`: which of them are the interface, and which may
//! use which.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use syn::{Item, Visibility};

/// The headings in `src/lib.rs`, from the bottom to the top.
const LAYERS: [&str; 6] = [
    "Foundation",
    "Adapters",
    "Domain",
    "Engine",
    "Application",
    "Presentation",
];

fn source(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// The number of the layer of each module, by the last heading above it.
fn layers() -> BTreeMap<String, usize> {
    let mut current = None;
    let mut layers = BTreeMap::new();
    for line in source(&src().join("lib.rs")).lines() {
        let heading = line
            .strip_prefix("// ")
            .and_then(|line| line.split_once(':'));
        if let Some((name, _)) = heading
            && let Some(layer) = LAYERS.iter().position(|layer| *layer == name)
        {
            current = Some(layer);
        }
        let module = line.strip_prefix("pub ").unwrap_or(line);
        let module = module
            .strip_prefix("mod ")
            .and_then(|m| m.strip_suffix(';'));
        if let Some(module) = module.filter(|module| *module != "testing") {
            let layer = current.unwrap_or_else(|| panic!("{module} is in no layer"));
            layers.insert(module.to_string(), layer);
        }
    }
    layers
}

/// The modules after `crate::` in some code, also in macros and tests. Comments
/// are no code.
fn used(code: TokenStream, found: &mut BTreeSet<String>) {
    let tokens: Vec<TokenTree> = code.into_iter().collect();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(group) => used(group.stream(), found),
            TokenTree::Ident(name) if name == "crate" => match tokens.get(at + 3) {
                Some(TokenTree::Ident(module)) => {
                    found.insert(module.to_string());
                }
                // `use crate::{a, b::c}`
                Some(TokenTree::Group(group)) => {
                    let mut is_first = true;
                    for token in group.stream() {
                        match token {
                            TokenTree::Ident(module) if is_first => {
                                found.insert(module.to_string());
                                is_first = false;
                            }
                            TokenTree::Punct(mark) if mark.as_char() == ',' => is_first = true,
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn modules_in(code: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    used(code.parse().expect("it is Rust"), &mut found);
    found
}

/// Every use of a module of a higher layer.
fn upwards(module: &str, code: &str, layers: &BTreeMap<String, usize>) -> Vec<String> {
    let own = layers[module];
    let used = modules_in(code).into_iter();
    let higher = used.filter(|other| layers.get(other).is_some_and(|layer| *layer > own));
    higher
        .map(|other| {
            let (low, high) = (LAYERS[own], LAYERS[layers[&other]]);
            format!("{module} ({low}) uses {other} ({high})")
        })
        .collect()
}

fn files(path: PathBuf) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path];
    }
    let entries = std::fs::read_dir(&path).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths.flat_map(files).collect()
}

// [test:layers/fr-001#1]
#[test]
fn the_interface_is_what_it_says() {
    let library = syn::parse_file(&source(&src().join("lib.rs"))).unwrap();
    let public: Vec<String> = library
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(module) => match module.vis {
                Visibility::Public(_) => Some(module.ident.to_string()),
                _ => None,
            },
            other => panic!("only modules are expected here: {}", quote::quote!(#other)),
        })
        .collect();
    assert_eq!(public, ["error", "runners", "cli", "testing"]);

    // What the tests use has a name there, and no module is open as a whole.
    let testing = syn::parse_file(&source(&src().join("testing.rs"))).unwrap();
    let mut open = testing.items;
    while let Some(item) = open.pop() {
        match item {
            Item::Mod(module) => open.extend(module.content.unwrap().1),
            Item::Use(names) => {
                let text = quote::quote!(#names).to_string();
                assert!(!text.contains('*'), "{text}");
                let last = text.trim_end_matches([';', ' ']).rsplit("::").next();
                let last = last.unwrap().trim();
                assert!(!layers().contains_key(last), "{text}");
            }
            other => panic!("only names are expected here: {}", quote::quote!(#other)),
        }
    }
}

// [test:layers/fr-002#1]
mod the_direction {
    use super::*;

    #[test]
    fn goes_down() {
        let layers = layers();
        let present: BTreeSet<usize> = layers.values().copied().collect();
        assert_eq!(present.len(), LAYERS.len(), "{layers:?}");
        let mut found = Vec::new();
        for module in layers.keys() {
            let directory = src().join(module);
            let place = match directory.is_dir() {
                true => directory,
                false => src().join(format!("{module}.rs")),
            };
            for file in files(place) {
                for problem in upwards(module, &source(&file), &layers) {
                    found.push(format!("{}: {problem}", file.display()));
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn is_checked_in_all_code() {
        let layers = layers();
        for (code, expected) in [
            ("use crate::gate::Request;", 1),
            ("use crate::{error::Error, gate, cli::{run}};", 2),
            ("fn f() { crate::cli::run(); }", 1),
            ("fn f() { format!(\"{}\", crate::gate::NAME); }", 1),
            ("// crate::gate\nuse crate::error::Error;", 0),
            ("use crate::inputs::Files;", 0),
        ] {
            let found = upwards("trace", code, &layers);
            assert_eq!(found.len(), expected, "{code}: {found:?}");
        }
        assert_eq!(
            upwards("trace", "use crate::gate;", &layers),
            ["trace (Engine) uses gate (Application)"]
        );
    }
}
