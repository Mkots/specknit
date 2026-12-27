//! The packages of a pnpm workspace, as far as their manifests describe them.

mod turbo;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;

use ignore::WalkBuilder;
use regex::Regex;
use serde::Deserialize;

use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

pub use turbo::Turbo;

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
        let dirs = patterns.find_manifests(root)?;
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

/// Whether a name can be an argument of pnpm and Turborepo and means nothing
/// but itself. Both give a meaning to more than names, such as `...` and `!`.
pub fn is_plain(name: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    name.starts_with(is_word)
        && !name.contains("..")
        && name.chars().all(|c| is_word(c) || "/.-:".contains(c))
}

/// The package behind `workspace:name@range`.
fn aliased(version: &str) -> Option<&str> {
    let (name, _) = version.strip_prefix("workspace:")?.rsplit_once('@')?;
    (!name.is_empty()).then_some(name)
}

#[derive(Debug, Default)]
struct Patterns {
    included: Vec<Pattern>,
    excluded: Vec<Pattern>,
}

#[derive(Debug)]
struct Pattern {
    /// For each part of the path. `None` for `**`.
    parts: Vec<Option<Regex>>,
    whole: Regex,
}

impl Patterns {
    fn contain(&self, dir: &str) -> bool {
        let matches =
            |patterns: &[Pattern]| patterns.iter().any(|pattern| pattern.whole.is_match(dir));
        matches(&self.included) && !matches(&self.excluded)
    }

    // [impl:test-plan/fr-007#1]
    /// Directories with a `package.json` to which the patterns can lead,
    /// sorted.
    fn find_manifests(&self, root: &Path) -> Result<Vec<String>> {
        let mut found = BTreeSet::new();
        for pattern in &self.included {
            let mut dirs = vec![String::new()];
            for part in &pattern.parts {
                let mut next = Vec::new();
                for dir in &dirs {
                    match part {
                        Some(name) => next.extend(children(root, dir, name)?),
                        None => next.extend(everything_below(root, dir)?),
                    }
                }
                dirs = next;
                if part.is_none() {
                    // It has whatever the rest of the pattern can match.
                    break;
                }
            }
            found.extend(dirs);
        }
        found.remove("");
        let has_manifest = |dir: &String| {
            let manifest = root.join(dir).join("package.json").symlink_metadata();
            manifest.is_ok_and(|manifest| !manifest.is_dir())
        };
        Ok(found.into_iter().filter(has_manifest).collect())
    }
}

/// Never a part of the way to a package.
fn is_skipped(name: &OsStr) -> bool {
    ["node_modules", ".git", ".turbo"]
        .iter()
        .any(|skipped| name == *skipped)
}

/// The directories in `dir` with such a name, whether or not Git ignores them:
/// the pattern leads right there. Links are not followed.
fn children(root: &Path, dir: &str, wanted: &Regex) -> Result<Vec<String>> {
    let path = root.join(dir);
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&path).map_err(Error::io("read", &path))? {
        let entry = entry.map_err(Error::io("read", &path))?;
        let kind = entry.file_type().map_err(Error::io("read", &path))?;
        let name = entry.file_name();
        if !kind.is_dir() || is_skipped(&name) {
            continue;
        }
        let name = name.to_string_lossy();
        if wanted.is_match(&name) {
            found.push(if dir.is_empty() {
                name.into_owned()
            } else {
                format!("{dir}/{name}")
            });
        }
    }
    Ok(found)
}

/// `dir` and all directories below it that Git does not ignore.
fn everything_below(root: &Path, dir: &str) -> Result<Vec<String>> {
    let project = Project::at(root);
    let start = root.join(dir);
    let walker = WalkBuilder::new(&start)
        .hidden(false)
        .require_git(false)
        // `.ignore` is for search tools, and pnpm finds what it hides
        .ignore(false)
        .filter_entry(|entry| {
            let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
            is_dir && !is_skipped(entry.file_name())
        })
        .build();
    let mut found = Vec::new();
    for entry in walker {
        let entry = entry.map_err(|error| {
            let reason = error.to_string();
            let error = error.into_io_error();
            Error::io("read", &start)(error.unwrap_or_else(|| std::io::Error::other(reason)))
        })?;
        found.push(if entry.depth() == 0 {
            dir.to_string()
        } else {
            project.relative(entry.path())
        });
    }
    Ok(found)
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
            Some(value) => patterns.excluded.push(Pattern::new(value)),
            None => patterns.included.push(Pattern::new(value)),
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

impl Pattern {
    fn new(pattern: &str) -> Self {
        let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
        let parts = pattern.split('/');
        let parts = parts.map(|part| (part != "**").then(|| glob(part)));
        Self {
            parts: parts.collect(),
            whole: glob(pattern),
        }
    }
}

/// `*` is a part of a name, and `**` any number of directories.
fn glob(pattern: &str) -> Regex {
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
