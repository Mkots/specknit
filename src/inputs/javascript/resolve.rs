//! From an import to a file, without `node_modules` and without a build.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::super::files::{ancestors, below, name_of, parent};
use super::Files;

/// What an import leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File(String),
    /// From a registry, by its name.
    Package(String),
    /// A part of Node.js.
    Builtin,
    /// With the end of a sentence about the import.
    Unknown(String),
}

/// The manifest or `tsconfig.json` with a path that leaves the project. Nobody
/// looks at what is there, so the import is a doubt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Leaves(String);

/// The file behind something, if there is one.
pub(super) type Found = Result<Option<String>, Leaves>;

/// Directories whose manifest was read for one entry, so that a circle ends.
type Homes = BTreeSet<String>;

impl From<Found> for Target {
    fn from(found: Found) -> Self {
        match found {
            Ok(Some(file)) => Self::File(file),
            Ok(None) => Self::Unknown("leads to no file".into()),
            Err(Leaves(manifest)) => Self::Unknown(format!(
                "leads to no file, because a path in {manifest} leaves the project"
            )),
        }
    }
}

const EXTENSIONS: [&str; 9] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "json"];
/// Where a build writes, next to `src`.
const BUILT: [&str; 6] = ["dist", "build", "lib", "out", "esm", "cjs"];
/// These are in every test, whatever the manifest says.
const RUNNERS: [&str; 2] = ["vitest", "@playwright/test"];
const BUILTINS: [&str; 41] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "sys",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "worker_threads",
    "zlib",
];

// [impl:review-inputs/fr-009#2]
impl Files {
    pub(super) fn resolve(&self, file: &str, specifier: &str) -> Target {
        let path = specifier.split(['?', '#']).next().unwrap_or_default();
        let dir = parent(file);
        if specifier.starts_with('.') {
            let base = self.join(dir, path);
            return base.map_or(Ok(None), |base| self.find(&base)).into();
        }
        if let Some(path) = path.strip_prefix('/') {
            // from the root of a Vite project
            let base = self.join(self.package_dir(dir), path);
            return base.map_or(Ok(None), |base| self.find(&base)).into();
        }
        if specifier.starts_with("node:") {
            return Target::Builtin;
        }
        if specifier.starts_with('#') {
            let own = self.package_dir(dir).to_string();
            let manifest = self.json(&below(&own, "package.json"));
            let imports = manifest.as_ref().map(|manifest| &manifest["imports"]);
            let leaves = imports.map_or_else(Vec::new, |imports| mapped(imports, specifier));
            if let Err(leaves) = self.stay_inside(&own, &leaves) {
                return Err(leaves).into();
            }
            let found = leaves.iter().find_map(|leaf| match leaf.chars().next() {
                Some('.' | '/') => match self.built_or_source(&own, leaf, &mut Homes::new()) {
                    Ok(None) => None,
                    found => Some(found.into()),
                },
                // it cannot lead to another of these names
                Some('#') | None => None,
                Some(_) => Some(self.resolve(file, leaf)),
            });
            return found
                .unwrap_or_else(|| Target::Unknown("is not in `imports` of package.json".into()));
        }
        let known = match self.alias(dir, path) {
            Ok(None) => self.path_of(dir, path),
            found => found,
        };
        // Whatever else has the name comes before a doubt.
        let leaves = match known {
            Ok(Some(found)) => return Target::File(found),
            Ok(None) => None,
            Err(leaves) => Some(leaves),
        };
        if BUILTINS.contains(&path.split('/').next().unwrap_or_default()) {
            return Target::Builtin;
        }
        let (name, below_name) = package_name(path);
        if let Some(home) = self.package(self.renamed(dir, name).as_deref().unwrap_or(name)) {
            return match self.exported(home, below_name) {
                Ok(None) => Target::Unknown(format!("leads to no source of the package in {home}")),
                found => found.into(),
            };
        }
        if RUNNERS.contains(&name) || self.depends_on(dir, name) {
            return Target::Package(name.to_string());
        }
        let mut reason = "is no file, no alias and no dependency of the package".to_string();
        if let Some(Leaves(config)) = leaves {
            reason += &format!(", and a path in {config} leaves the project");
        }
        Target::Unknown(reason)
    }

    /// The file for a path without an extension, or with that of the compiled
    /// file, or the entry of a directory.
    pub(super) fn find(&self, base: &str) -> Found {
        match self.file_at(base) {
            Some(found) => Ok(Some(found)),
            None => self.main(base, &mut Homes::new()),
        }
    }

    /// Like [`Self::find`], without the manifest of a directory.
    fn file_at(&self, base: &str) -> Option<String> {
        if self.exists(base) {
            return Some(base.to_string());
        }
        let compiled = [
            (".js", ".ts"),
            (".js", ".tsx"),
            (".jsx", ".tsx"),
            (".mjs", ".mts"),
            (".cjs", ".cts"),
        ];
        let renamed = compiled
            .iter()
            .filter_map(|(from, to)| Some(format!("{}{to}", base.strip_suffix(from)?)));
        let with = |base: &str| EXTENSIONS.map(|extension| format!("{base}.{extension}"));
        let index = below(base, "index");
        renamed
            .chain(with(base))
            .chain(with(&index))
            .find(|path| self.exists(path))
    }

    /// The directory of the nearest package, or the root.
    pub(super) fn package_dir<'a>(&self, dir: &'a str) -> &'a str {
        let mut dirs = ancestors(dir);
        dirs.find(|dir| self.exists(&below(dir, "package.json")))
            .unwrap_or("")
    }

    /// Whether a manifest from here up to the root names the package.
    fn depends_on(&self, dir: &str, name: &str) -> bool {
        self.dependency(dir, name).is_some()
            || self.dependency(dir, &format!("@types/{name}")).is_some()
    }

    fn dependency(&self, dir: &str, name: &str) -> Option<String> {
        ancestors(dir).find_map(|dir| {
            let manifest = self.json(&below(dir, "package.json"))?;
            let kinds = [
                "dependencies",
                "devDependencies",
                "peerDependencies",
                "optionalDependencies",
            ];
            let mut versions = kinds.iter().map(|kind| &manifest[*kind][name]);
            versions.find_map(|version| version.as_str().map(str::to_string))
        })
    }

    /// The real name of a package that the manifest calls `name`, as in
    /// `workspace:other@*`.
    fn renamed(&self, dir: &str, name: &str) -> Option<String> {
        let version = self.dependency(dir, name)?;
        let (other, _) = version.strip_prefix("workspace:")?.rsplit_once('@')?;
        (!other.is_empty()).then(|| other.to_string())
    }

    /// What a package of the workspace offers at a path below its name.
    fn exported(&self, home: &str, path: &str) -> Found {
        let Some(manifest) = self.json(&below(home, "package.json")) else {
            return Ok(None);
        };
        let exports = &manifest["exports"];
        let wanted = match path {
            "" => ".".to_string(),
            path => format!("./{path}"),
        };
        if !exports.is_null() {
            let keyed = exports
                .as_object()
                .is_some_and(|map| map.keys().any(|key| key.starts_with('.')));
            let leaves = match (keyed, path) {
                (true, _) => mapped(exports, &wanted),
                (false, "") => strings(exports),
                (false, _) => Vec::new(),
            };
            self.stay_inside(home, &leaves)?;
            let paths = leaves.iter().map(String::as_str).filter(is_path);
            return self.first(home, paths, &mut Homes::new());
        }
        if path.is_empty() {
            return self.main(home, &mut Homes::new());
        }
        // This path is in the import and in no manifest.
        if self.join(home, path).is_none() {
            return Ok(None);
        }
        self.built_or_source(home, path, &mut Homes::new())
    }

    /// Refuse the conditions of `exports` or `imports` if one of them leaves the
    /// project, because which of them counts is up to who imports.
    fn stay_inside(&self, home: &str, leaves: &[String]) -> Result<(), Leaves> {
        let mut paths = leaves.iter().map(String::as_str).filter(is_path);
        match paths.all(|path| self.join(home, path).is_some()) {
            true => Ok(()),
            false => Err(Leaves(below(home, "package.json"))),
        }
    }

    /// What the first of these paths in a manifest leads to.
    fn first<'a>(
        &self,
        home: &str,
        paths: impl IntoIterator<Item = &'a str>,
        seen: &mut Homes,
    ) -> Found {
        for path in paths {
            if let Some(found) = self.built_or_source(home, path, seen)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The entry of the package in a directory without `exports`.
    fn main(&self, home: &str, seen: &mut Homes) -> Found {
        if !seen.insert(home.to_string()) {
            return Ok(None);
        }
        let Some(manifest) = self.json(&below(home, "package.json")) else {
            return Ok(None);
        };
        let fields = ["source", "module", "main", "types"];
        let mains = fields.iter().filter_map(|field| manifest[*field].as_str());
        let found = self.first(home, mains, seen)?;
        let names = ["index", "src/index"].iter();
        let mut index = names.flat_map(|name| {
            EXTENSIONS.map(|extension| below(home, &format!("{name}.{extension}")))
        });
        Ok(found.or_else(|| index.find(|path| self.exists(path))))
    }

    /// The source of a file in a package. What a build wrote is only second
    /// best, because it need not be up to date.
    fn built_or_source(&self, home: &str, path: &str, seen: &mut Homes) -> Found {
        let Some(base) = self.join(home, path) else {
            return Err(Leaves(below(home, "package.json")));
        };
        let mut parts: Vec<&str> = path.split('/').collect();
        if let Some(at) = parts.iter().position(|part| BUILT.contains(part)) {
            let stem = |path: &str| {
                let name = name_of(path);
                let short = name.split_once('.').map_or(name, |(stem, _)| stem);
                below(parent(path), short)
            };
            // also `dist/esm/index.js`
            while parts.get(at + 1).is_some_and(|part| BUILT.contains(part)) {
                parts.remove(at + 1);
            }
            parts[at] = "src";
            let with_source = stem(&parts.join("/"));
            parts.remove(at);
            let without = stem(&parts.join("/"));
            let found = [with_source, without].into_iter().find_map(|path| {
                let path = self.join(home, &path)?;
                let mut files = EXTENSIONS
                    .iter()
                    .map(|extension| format!("{path}.{extension}"));
                files.find(|file| self.exists(file))
            });
            if found.is_some() {
                return Ok(found);
            }
        }
        if path.ends_with(".d.ts") {
            return Ok(None);
        }
        match self.file_at(&base) {
            Some(found) => Ok(Some(found)),
            // Vite goes on to the manifest of a directory, unlike Node.js.
            None => self.main(&base, seen),
        }
    }

    /// `paths` and `baseUrl` of the nearest `tsconfig.json`.
    fn path_of(&self, dir: &str, specifier: &str) -> Found {
        let names = ["tsconfig.json", "jsconfig.json"];
        let mut dirs = ancestors(dir).flat_map(|dir| names.map(|name| below(dir, name)));
        match dirs.find(|file| self.exists(file)) {
            Some(config) => self.path_in(&config, specifier, 0),
            None => Ok(None),
        }
    }

    fn path_in(&self, config: &str, specifier: &str, depth: usize) -> Found {
        const DEEPEST: usize = 10;
        let Some(value) = self.json(config).filter(|_| depth < DEEPEST) else {
            return Ok(None);
        };
        let leaves = || Leaves(config.to_string());
        let dir = parent(config);
        let options = &value["compilerOptions"];
        let base = options["baseUrl"].as_str();
        // A base outside of the project can have paths that lead back.
        let at = |path: &str| {
            let path = Path::new(base.unwrap_or_default()).join(path);
            self.join(dir, &path.to_string_lossy()).ok_or_else(leaves)
        };
        for target in mapped(&options["paths"], specifier) {
            let found = self.find(&at(&target)?)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        // The rest says nothing about this import, so what leaves the project
        // only matters if nothing else is found.
        let mut left = None;
        if base.is_some() {
            match at(specifier).and_then(|path| self.find(&path)) {
                Ok(None) => {}
                Ok(found) => return Ok(found),
                Err(leaves) => left = Some(leaves),
            }
        }
        if options["paths"].is_null() {
            let others = strings(&value["extends"]);
            let references = value["references"].as_array().into_iter().flatten();
            let references = references.filter_map(|reference| reference["path"].as_str());
            for path in others.into_iter().chain(references.map(str::to_string)) {
                let found = match self.config(config, &path) {
                    Ok(Some(config)) => self.path_in(&config, specifier, depth + 1),
                    other => other,
                };
                match found {
                    Ok(None) => {}
                    Ok(found) => return Ok(found),
                    Err(leaves) => left = left.or(Some(leaves)),
                }
            }
        }
        left.map_or(Ok(None), Err)
    }

    /// Another configuration that `config` names.
    fn config(&self, config: &str, path: &str) -> Found {
        let base = if path.starts_with(['.', '/']) {
            self.join(parent(config), path)
        } else {
            let (name, rest) = package_name(path);
            // one from a registry is not looked at
            let Some(home) = self.package(name) else {
                return Ok(None);
            };
            self.join(home, rest)
        };
        let path = base.ok_or_else(|| Leaves(config.to_string()))?;
        let names = [
            path.clone(),
            format!("{path}.json"),
            below(&path, "tsconfig.json"),
        ];
        Ok(names.into_iter().find(|name| self.exists(name)))
    }

    /// The files behind the patterns of `import.meta.glob`, or `None` if one is
    /// not understood.
    pub(super) fn glob(&self, file: &str, patterns: &[String]) -> Option<Vec<String>> {
        if patterns.is_empty() {
            return None;
        }
        let mut found = Vec::new();
        let mut excluded = Vec::new();
        for pattern in patterns {
            let (pattern, target) = match pattern.strip_prefix('!') {
                Some(pattern) => (pattern, &mut excluded),
                None => (pattern.as_str(), &mut found),
            };
            let path = match pattern.strip_prefix('/') {
                Some(path) => below(self.package_dir(parent(file)), path),
                None if pattern.starts_with('.') => self.join(parent(file), pattern)?,
                None => return None,
            };
            for path in alternatives(&path) {
                let pattern = crate::approval::Pattern::new(path, "a glob").ok()?;
                let listed = self.listed().iter();
                target.extend(listed.filter(|path| pattern.matches(path)).cloned());
            }
        }
        found.retain(|path| !excluded.contains(path) && path != file);
        Some(found)
    }

    /// Files in `__mocks__` that stand for a mocked module.
    pub(super) fn mock_of(&self, file: &str, specifier: &str) -> impl Iterator<Item = String> {
        let mut found = Vec::new();
        if let Target::File(target) = self.resolve(file, specifier) {
            let name = name_of(&target);
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            found.push(below(parent(&target), &format!("__mocks__/{stem}")));
        } else if !specifier.starts_with('.') {
            let package = self.package_dir(parent(file));
            for dir in [package, ""] {
                found.push(below(dir, &format!("__mocks__/{specifier}")));
            }
        }
        found
            .into_iter()
            .filter_map(|base| {
                let mut files = EXTENSIONS
                    .iter()
                    .map(|extension| format!("{base}.{extension}"));
                files.find(|file| self.exists(file))
            })
            .take(1)
    }
}

/// Whether a target in a manifest is a path and no name.
fn is_path(target: &&str) -> bool {
    target.starts_with(['.', '/'])
}

/// `@scope/name/path` as name and path.
fn package_name(path: &str) -> (&str, &str) {
    let parts = if path.starts_with('@') { 2 } else { 1 };
    let end = path.match_indices('/').nth(parts - 1);
    end.map_or((path, ""), |(at, _)| (&path[..at], &path[at + 1..]))
}

/// The patterns that `{a,b}` stands for.
fn alternatives(pattern: &str) -> Vec<String> {
    let Some((start, rest)) = pattern.split_once('{') else {
        return vec![pattern.to_string()];
    };
    let Some((inner, end)) = rest.split_once('}') else {
        return vec![pattern.to_string()];
    };
    let inner = inner.split(',');
    inner
        .flat_map(|part| alternatives(&format!("{start}{part}{end}")))
        .collect()
}

/// Every string in a value, in order: the conditions of `exports`.
fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(values) => values.iter().flat_map(strings).collect(),
        Value::Object(map) => map.values().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}

/// What a map such as `exports` or `paths` has for a name. An exact key comes
/// before one with `*`, and a longer one before a shorter one.
fn mapped(map: &Value, name: &str) -> Vec<String> {
    let Some(map) = map.as_object() else {
        return Vec::new();
    };
    if let Some(value) = map.get(name) {
        return strings(value);
    }
    let fits = map.iter().filter_map(|(key, value)| {
        let (start, end) = key.split_once('*')?;
        let inner = name.strip_prefix(start)?.strip_suffix(end)?;
        Some((start.len(), inner, value))
    });
    let Some((_, inner, value)) = fits.max_by_key(|(length, ..)| *length) else {
        return Vec::new();
    };
    let leaves = strings(value).into_iter();
    leaves.map(|leaf| leaf.replace('*', inner)).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_map_gives_the_longest_match() {
        let map = json!({"@/*": ["./src/*"], "@/lib/*": {"import": "./lib/*.ts"}, "x": "./x.ts"});
        assert_eq!(mapped(&map, "@/a/b"), ["./src/a/b"]);
        assert_eq!(mapped(&map, "@/lib/c"), ["./lib/c.ts"]);
        assert_eq!(mapped(&map, "x"), ["./x.ts"]);
        assert!(mapped(&map, "y").is_empty());
    }

    #[test]
    fn a_package_has_a_name_and_a_path() {
        assert_eq!(package_name("@a/b/c/d"), ("@a/b", "c/d"));
        assert_eq!(package_name("@a/b"), ("@a/b", ""));
        assert_eq!(package_name("a/b"), ("a", "b"));
    }

    #[test]
    fn braces_are_alternatives() {
        assert_eq!(alternatives("a/{b,c}.{ts,js}").len(), 4);
        assert_eq!(alternatives("a/*.ts"), ["a/*.ts"]);
    }
}
