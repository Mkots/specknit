//! The files of a project, each read once, and what is declared about them in
//! `specknit.toml`.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::ErrorKind;
use std::ops::Deref;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::javascript::settings::Runner;
use super::rust::{Crate, Source, Trees};
use super::{Doubt, Node, Step};
use crate::approval::Pattern;
use crate::error::Result;
use crate::files::{list_files, normalize};
use crate::snapshot::Snapshot;
pub use crate::sources::fingerprint;
use crate::sources::javascript::language;
use crate::sources::javascript::module::Module;
use crate::sources::{SourceFile, Sources, named};
use crate::trace::is_test;

/// Languages with imports that nobody follows here.
const NOT_FOLLOWED: [&str; 5] = ["vue", "svelte", "astro", "mdx", "coffee"];

/// `[[scenarios.inputs]]`: what the source does not say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Declared {
    /// The files that rely on something.
    pub of: Vec<Pattern>,
    /// What they rely on.
    pub paths: Vec<Pattern>,
}

/// What a file has for the walk.
pub(super) enum Content {
    JavaScript(Script),
    Rust(Source),
    /// Nothing leads on from it. With its fingerprint.
    Data(String),
    /// It cannot be read or understood, and why.
    Unknown {
        line: usize,
        message: String,
    },
}

/// The configurations for the tests in a directory.
type Configs = HashMap<(String, Runner), Rc<[String]>>;

/// A file that could be parsed.
pub(super) struct Script(Rc<SourceFile>);

impl Deref for Script {
    type Target = Module;

    fn deref(&self) -> &Module {
        let script = self.0.script();
        &script.expect("it could be parsed").module
    }
}

/// The files of one state of a project. Paths start at its root and have `/`
/// between their parts.
pub struct Files {
    root: PathBuf,
    sources: Rc<Sources>,
    /// Files with a tag for something else than a test.
    code: BTreeSet<String>,
    declared: Vec<Declared>,
    /// Directories of the packages in the project, by name.
    packages: BTreeMap<String, String>,
    listed: OnceCell<Vec<String>>,
    read: RefCell<HashMap<String, Rc<Content>>>,
    json: RefCell<HashMap<String, Option<Rc<Value>>>>,
    /// Whether there is a file, for each path that was looked for.
    known: RefCell<HashMap<String, bool>>,
    /// Of the runners, by the directory of the tests.
    pub(super) configs: RefCell<Configs>,
    pub(super) crates: OnceCell<Vec<Crate>>,
    pub(super) trees: RefCell<Trees>,
}

impl Files {
    pub fn new(snapshot: &Snapshot, declared: &[Declared]) -> Result<Self> {
        let tags = snapshot.requirements()?.tags.iter();
        let code = tags.filter(|tag| !is_test(&tag.id));
        let mut files = Self {
            root: snapshot.project.root().to_path_buf(),
            sources: snapshot.sources.clone(),
            code: code.map(|tag| tag.file.clone()).collect(),
            declared: declared.to_vec(),
            packages: BTreeMap::new(),
            listed: OnceCell::new(),
            read: RefCell::default(),
            json: RefCell::default(),
            known: RefCell::default(),
            configs: RefCell::default(),
            crates: OnceCell::new(),
            trees: RefCell::default(),
        };
        files.packages = files.find_packages(snapshot);
        Ok(files)
    }

    /// Those of the workspace. Without one, every manifest is one of a package,
    /// as with npm and Yarn.
    fn find_packages(&self, snapshot: &Snapshot) -> BTreeMap<String, String> {
        if let Ok(Some(workspace)) = snapshot.workspace() {
            let packages = workspace.packages.iter();
            return packages
                .map(|package| (package.name.clone(), package.dir.clone()))
                .collect();
        }
        let manifests = self.listed().iter();
        let manifests = manifests.filter(|file| name_of(file) == "package.json");
        let named = manifests.filter_map(|file| {
            let manifest = self.json(file)?;
            let name = manifest["name"].as_str()?.to_string();
            Some((name, parent(file).to_string()))
        });
        named.collect()
    }

    /// The directory of a package in the project.
    pub(super) fn package(&self, name: &str) -> Option<&str> {
        self.packages.get(name).map(String::as_str)
    }

    /// Whether a file is code under test.
    pub(super) fn is_code(&self, file: &str) -> bool {
        self.code.contains(file)
    }

    /// How many source files were parsed.
    pub fn parsed(&self) -> usize {
        let read = self.read.borrow();
        let parsed = read
            .values()
            .filter(|content| !matches!(***content, Content::Data(_)));
        parsed.count()
    }

    /// Whether there is a file in the project. One outside is never looked for.
    pub(crate) fn exists(&self, file: &str) -> bool {
        if let Some(exists) = self.known.borrow().get(file) {
            return *exists;
        }
        let exists = is_inside(file) && self.root.join(file).is_file();
        self.known.borrow_mut().insert(file.to_string(), exists);
        exists
    }

    /// Every file that Git does not ignore, sorted.
    pub(super) fn listed(&self) -> &[String] {
        self.listed.get_or_init(|| list_files(&self.root))
    }

    pub(super) fn content(&self, file: &str) -> Rc<Content> {
        if let Some(content) = self.read.borrow().get(file) {
            return content.clone();
        }
        let content = Rc::new(self.load(file));
        self.read
            .borrow_mut()
            .insert(file.to_string(), content.clone());
        content
    }

    // [impl:review-inputs/fr-007#1]
    fn load(&self, file: &str) -> Content {
        let unknown = |line: usize, reason: &str| Content::Unknown {
            line,
            message: format!("{file} cannot be understood: {reason}"),
        };
        if !is_inside(file) {
            return unknown(1, "it is outside of the project");
        }
        let path = Path::new(file);
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        let is_rust = extension == "rs";
        if !is_rust && language(path).is_none() {
            let bytes = match std::fs::read(self.root.join(file)) {
                Ok(bytes) => bytes,
                Err(error) => return unknown(1, &error.to_string()),
            };
            if NOT_FOLLOWED.contains(&extension.as_ref()) {
                return unknown(
                    1,
                    &format!("imports in .{extension} files are not followed"),
                );
            }
            return Content::Data(data(&extension, &bytes));
        }
        let source = self.source(file);
        match source.text() {
            Err(error) if error.kind() == ErrorKind::InvalidData => {
                return unknown(1, "it is not UTF-8");
            }
            Err(error) => return unknown(1, &error.to_string()),
            Ok(_) => {}
        }
        if is_rust {
            return match source.rust() {
                Ok(rust) => Content::Rust(Source::new(&rust.tree)),
                Err(error) => unknown(1, &error.to_string()),
            };
        }
        match source.script() {
            Ok(_) => Content::JavaScript(Script(source.clone())),
            Err(reason) => unknown(1, reason),
        }
    }

    pub(super) fn source(&self, file: &str) -> Rc<SourceFile> {
        self.sources.file(&self.root.join(file))
    }

    pub(super) fn text(&self, file: &str) -> Option<String> {
        let path = is_inside(file).then(|| self.root.join(file))?;
        std::fs::read_to_string(path).ok()
    }

    /// The fingerprint of a file, however little is known about its format.
    pub(super) fn raw(&self, file: &str) -> Option<String> {
        let path = is_inside(file).then(|| self.root.join(file))?;
        let bytes = std::fs::read(path).ok()?;
        let extension = Path::new(file).extension().unwrap_or_default();
        Some(data(&extension.to_string_lossy(), &bytes))
    }

    /// A JSON file, also one with comments. `None` if it is absent or broken.
    pub(super) fn json(&self, file: &str) -> Option<Rc<Value>> {
        if let Some(value) = self.json.borrow().get(file) {
            return value.clone();
        }
        let value = self.text(file);
        let value = value.and_then(|text| serde_json::from_str(&without_comments(&text)).ok());
        let value = value.map(Rc::new);
        self.json
            .borrow_mut()
            .insert(file.to_string(), value.clone());
        value
    }

    // [impl:review-inputs/fr-005#1]
    /// Whether the settings say what this file relies on.
    pub(super) fn is_declared_for(&self, file: &str) -> bool {
        self.declared
            .iter()
            .any(|declared| matches(&declared.of, file))
    }

    /// Add what the settings say about a file.
    pub(super) fn add_declared(&self, file: &str, step: &mut Step) {
        let declared = self.declared.iter();
        for declared in declared.filter(|declared| matches(&declared.of, file)) {
            for pattern in &declared.paths {
                let mut found = self
                    .listed()
                    .iter()
                    .filter(|path| pattern.matches(path) && *path != file)
                    .peekable();
                if found.peek().is_none() {
                    step.unmatched.push(Doubt {
                        file: "specknit.toml".to_string(),
                        line: 1,
                        message: format!(
                            "the pattern `{}` in scenarios.inputs fits no file",
                            pattern.as_str()
                        ),
                    });
                }
                step.next
                    .extend(found.map(|path| Node::Named(path.clone())));
            }
        }
    }

    /// A path in a source, from the root. `None` if it leaves the project.
    pub fn join(&self, dir: &str, path: &str) -> Option<String> {
        let joined = normalize(&self.root.join(dir).join(path));
        let inside = joined.strip_prefix(&self.root).ok()?;
        Some(inside.to_string_lossy().replace('\\', "/"))
    }
}

fn matches(patterns: &[Pattern], file: &str) -> bool {
    patterns.iter().any(|pattern| pattern.matches(file))
}

/// Whether a path from the root stays below it, by its name.
pub(super) fn is_inside(file: &str) -> bool {
    let mut depth = 0_usize;
    Path::new(file).components().all(|part| match part {
        Component::Normal(_) => {
            depth += 1;
            true
        }
        Component::CurDir => true,
        Component::ParentDir if depth > 0 => {
            depth -= 1;
            true
        }
        _ => false,
    })
}

pub(super) fn parent(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub(super) fn name_of(file: &str) -> &str {
    file.rsplit_once('/').map_or(file, |(_, name)| name)
}

/// A path in a directory, which can be the root.
pub(super) fn below(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// `dir` and the directories around it, up to the root.
pub(super) fn ancestors(dir: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(dir), |dir| (!dir.is_empty()).then(|| parent(dir)))
}

/// Fingerprint of a file that is no source code. White space between the
/// values of a JSON file says nothing.
fn data(extension: &str, bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    if extension == "json" && serde_json::from_slice::<serde::de::IgnoredAny>(bytes).is_ok() {
        let (mut in_string, mut escaped) = (false, false);
        for byte in bytes {
            if !in_string && byte.is_ascii_whitespace() {
                continue;
            }
            hasher.update([*byte]);
            if *byte == b'"' && !escaped {
                in_string = !in_string;
            }
            escaped = in_string && *byte == b'\\' && !escaped;
        }
    } else {
        hasher.update(bytes);
    }
    named(hasher)
}

/// JSON as TypeScript reads it: with comments, and with a comma at the end.
fn without_comments(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            clean.push(c);
            match c {
                '\\' => clean.extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('/', Some('/')) => while chars.next_if(|c| *c != '\n').is_some() {},
            ('/', Some('*')) => {
                let mut last = ' ';
                chars.next();
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            ('}' | ']', _) => {
                let end = clean.trim_end().len();
                if clean[..end].ends_with(',') {
                    clean.truncate(end - 1);
                }
                clean.push(c);
            }
            _ => {
                in_string = c == '"';
                clean.push(c);
            }
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_can_leave_the_project_on_its_way() {
        for file in ["a.ts", "./a/b.ts", "a/../b.ts", "a/b/../../c.ts"] {
            assert!(is_inside(file), "{file}");
        }
        for file in ["../a.ts", "a/../../b.ts", "/a.ts", "a/../../a/b.ts"] {
            assert!(!is_inside(file), "{file}");
        }
    }

    #[test]
    fn json_with_comments_is_read() {
        let text = "{ // one\n \"a\": \"// no\", /* two */ \"b\": [1, 2,\n ],\n}";
        let value: Value = serde_json::from_str(&without_comments(text)).unwrap();
        assert_eq!(value, serde_json::json!({"a": "// no", "b": [1, 2]}));
    }

    #[test]
    fn white_space_counts_only_inside_of_the_values_of_json() {
        let json = |text: &str| data("json", text.as_bytes());
        assert_eq!(
            json("{\"a\": \"b \\\" c\"}"),
            json("{ \"a\":\"b \\\" c\" }\n")
        );
        assert_ne!(json("{\"a\": \"b c\"}"), json("{\"a\": \"bc\"}"));
        // not JSON at all
        assert_ne!(json("{ a }"), json("{a}"));
        assert_ne!(data("txt", b"a b"), data("txt", b"a  b"));
    }
}
