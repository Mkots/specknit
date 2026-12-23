//! The packages of a pnpm workspace, as far as their manifests describe them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;
use serde::Deserialize;

use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    /// From the root of the project.
    pub dir: String,
    pub scripts: BTreeSet<String>,
    /// Names of other packages of the workspace.
    pub dependencies: BTreeSet<String>,
}

#[derive(Debug)]
pub struct Workspace {
    /// Sorted by directory, without the package in the root.
    pub packages: Vec<Package>,
    /// The scripts of the package in the root.
    pub root_scripts: BTreeSet<String>,
    /// Whether the root installs Turborepo and configures it.
    pub turborepo: bool,
}

/// The parts of a `package.json` that matter here.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Manifest {
    name: Option<String>,
    scripts: BTreeMap<String, String>,
    dependencies: BTreeMap<String, String>,
    dev_dependencies: BTreeMap<String, String>,
    optional_dependencies: BTreeMap<String, String>,
    peer_dependencies: BTreeMap<String, String>,
}

impl Manifest {
    fn load(root: &Path, dir: &str) -> Result<Option<Self>> {
        let path = root.join(dir).join("package.json");
        let Some(text) = files::read_text_optional(&path)? else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| Error::usage(format!("{}: {error}", path.display())))
    }

    /// Name and version of everything it depends on.
    fn dependencies(&self) -> impl Iterator<Item = (&String, &String)> {
        let dependencies = self.dependencies.iter().chain(&self.dev_dependencies);
        let others = self.optional_dependencies.iter();
        dependencies.chain(others).chain(&self.peer_dependencies)
    }
}

impl Workspace {
    // [impl:test-plan/fr-001#1]
    /// `None` if the root of the project has no `pnpm-workspace.yaml`.
    pub fn load(project: &Project) -> Result<Option<Self>> {
        let root = project.root();
        let file = root.join("pnpm-workspace.yaml");
        let Some(text) = files::read_text_optional(&file)? else {
            return Ok(None);
        };
        let patterns = patterns(&text)
            .map_err(|reason| Error::usage(format!("{}: {reason}", file.display())))?;
        let mut dirs = Vec::new();
        find_manifests(root, "", &mut dirs)?;
        let mut manifests = Vec::new();
        for dir in dirs.into_iter().filter(|dir| patterns.contain(dir)) {
            if let Some(manifest) = Manifest::load(root, &dir)? {
                // pnpm cannot select a package without a name either
                let name = manifest.name.clone().unwrap_or_else(|| format!("./{dir}"));
                manifests.push((name, dir, manifest));
            }
        }
        let names: BTreeSet<String> = manifests.iter().map(|(name, ..)| name.clone()).collect();
        let packages = manifests.iter().map(|(name, dir, manifest)| Package {
            name: name.clone(),
            dir: dir.clone(),
            scripts: manifest.scripts.keys().cloned().collect(),
            dependencies: manifest
                .dependencies()
                .map(|(name, version)| aliased(version).unwrap_or(name))
                .filter(|name| names.contains(*name))
                .map(ToString::to_string)
                .collect(),
        });
        let root_manifest = Manifest::load(root, "")?.unwrap_or_default();
        let has_turbo = root_manifest
            .dependencies()
            .any(|(name, _)| name == "turbo");
        let configured = ["turbo.json", "turbo.jsonc"].iter();
        let mut configured = configured.map(|name| root.join(name).is_file());
        Ok(Some(Self {
            packages: packages.collect(),
            root_scripts: root_manifest.scripts.into_keys().collect(),
            turborepo: has_turbo && configured.any(|exists| exists),
        }))
    }

    /// The package that a file belongs to. `None` if it is outside of all.
    pub fn package_of(&self, file: &str) -> Option<&Package> {
        let packages = self.packages.iter();
        let holding = packages.filter(|package| Path::new(file).starts_with(&package.dir));
        holding.max_by_key(|package| package.dir.len())
    }
}

/// The package behind `workspace:name@range`.
fn aliased(version: &str) -> Option<&str> {
    let (name, _) = version.strip_prefix("workspace:")?.rsplit_once('@')?;
    (!name.is_empty()).then_some(name)
}

/// Directories below `dir` with a `package.json`, sorted.
fn find_manifests(root: &Path, dir: &str, found: &mut Vec<String>) -> Result<()> {
    let path = root.join(dir);
    let entries = std::fs::read_dir(&path).map_err(Error::io("read", &path))?;
    let mut dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Error::io("read", &path))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().map_err(Error::io("read", &path))?;
        if kind.is_dir() && !matches!(name.as_str(), "node_modules" | ".git" | ".turbo") {
            dirs.push(name);
        } else if name == "package.json" && !dir.is_empty() {
            found.push(dir.to_string());
        }
    }
    dirs.sort();
    for name in dirs {
        let dir = if dir.is_empty() {
            name
        } else {
            format!("{dir}/{name}")
        };
        find_manifests(root, &dir, found)?;
    }
    if dir.is_empty() {
        found.sort();
    }
    Ok(())
}

#[derive(Debug, Default)]
struct Patterns {
    included: Vec<Regex>,
    excluded: Vec<Regex>,
}

impl Patterns {
    fn contain(&self, dir: &str) -> bool {
        let matches = |patterns: &[Regex]| patterns.iter().any(|pattern| pattern.is_match(dir));
        matches(&self.included) && !matches(&self.excluded)
    }
}

/// The list `packages` of `pnpm-workspace.yaml`. Only the two ways to write a
/// list of strings are understood; anything else is an error, not a guess.
fn patterns(text: &str) -> std::result::Result<Patterns, String> {
    let mut patterns = Patterns::default();
    let mut add = |entry: &str| {
        let entry = entry.trim();
        let quoted = |quote: char| {
            let inner = entry.strip_prefix(quote)?;
            let (inner, rest) = inner.split_once(quote)?;
            let rest = rest.trim_start();
            (rest.is_empty() || rest.starts_with('#')).then_some(inner)
        };
        let plain = entry.split(" #").next().unwrap_or(entry).trim_end();
        let value = quoted('"').or_else(|| quoted('\'')).unwrap_or(plain);
        if value.is_empty()
            || value.starts_with(['"', '\'', '&', '*', '[', '{', '|', '>'])
                && value != "*"
                && !value.starts_with("*/")
                && !value.starts_with("**")
        {
            return Err(format!("cannot read the entry {entry} of `packages`"));
        }
        match value.strip_prefix('!') {
            Some(value) => patterns.excluded.push(glob(value)),
            None => patterns.included.push(glob(value)),
        }
        Ok(())
    };
    let mut lines = text.lines();
    let is_filler = |line: &str| line.trim().is_empty() || line.trim_start().starts_with('#');
    let Some(rest) = lines.find_map(|line| line.strip_prefix("packages:")) else {
        return Ok(patterns);
    };
    let rest = rest.trim();
    if let Some(list) = rest.strip_prefix('[') {
        let list = list.split_once(']').map(|(list, _)| list);
        let list =
            list.ok_or("write the list `packages` on one line or with a dash for each entry")?;
        for entry in list.split(',').filter(|entry| !entry.trim().is_empty()) {
            add(entry)?;
        }
    } else if rest.is_empty() || rest.starts_with('#') {
        for line in lines.filter(|line| !is_filler(line)) {
            match line.trim_start().strip_prefix("- ") {
                Some(entry) => add(entry)?,
                None if line.starts_with([' ', '\t']) => {
                    return Err(format!("cannot read `{}` in `packages`", line.trim()));
                }
                None => break,
            }
        }
    } else {
        return Err("`packages` is not a list".to_string());
    }
    Ok(patterns)
}

/// `*` is a part of a name, and `**` any number of directories.
fn glob(pattern: &str) -> Regex {
    let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
    let mut regex = String::from("^");
    for (index, part) in pattern.split('/').enumerate() {
        if part == "**" {
            regex.push_str(if index == 0 { "(?:.+)?" } else { "(?:/.+)?" });
            continue;
        }
        if index > 0 {
            // after a leading `**` there may be nothing in front
            regex.push_str(if regex == "^(?:.+)?" { "(?:^|/)" } else { "/" });
        }
        regex.push_str(
            &regex::escape(part)
                .replace(r"\*", "[^/]*")
                .replace(r"\?", "[^/]"),
        );
    }
    regex.push('$');
    Regex::new(&regex).expect("the pattern is escaped")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn assert_packages(text: &str, matching: &[&str], others: &[&str]) {
        let patterns = patterns(text).unwrap();
        for dir in matching {
            assert!(patterns.contain(dir), "{dir} for {text}");
        }
        for dir in others {
            assert!(!patterns.contain(dir), "{dir} for {text}");
        }
    }

    #[test]
    fn lists_of_patterns_are_read() {
        let text = "# all\nother: 1\npackages:\n  # apps\n  - apps/*\n  - \"packages/**\" # deep\n\
                    \n  - '!**/test'\n  - ./e2e/\ncatalog:\n  - x\n";
        assert_packages(
            text,
            &["apps/web", "packages/a", "packages/a/b", "e2e"],
            &["apps", "apps/web/x", "x", "packages/a/test", "test"],
        );
        assert_packages("packages: ['a', \"b/*\"]\n", &["a", "b/c"], &["b", "c"]);
        assert_packages("packages:\n- '**'\n", &["a", "a/b"], &[]);
        assert_packages("packages:\n- '*'\n", &["a"], &["a/b"]);
        assert_packages("catalog:\n", &[], &["a"]);
    }

    #[test]
    fn what_is_not_understood_is_an_error() {
        for text in [
            "packages: *list\n",
            "packages: [a,\n",
            "packages:\n  a: b\n",
            "packages:\n- &x a\n",
        ] {
            assert!(patterns(text).is_err(), "{text}");
        }
    }

    #[test]
    fn an_alias_names_the_real_package() {
        assert_eq!(aliased("workspace:@a/b@*"), Some("@a/b"));
        assert_eq!(aliased("workspace:*"), None);
        assert_eq!(aliased("^1.0.0"), None);
    }
}
