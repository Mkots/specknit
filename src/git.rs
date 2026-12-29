//! What changed since a Git revision. Only reads: `git` is asked for objects
//! and names, and nothing in the repository or its index is written.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::project::{CONFIG_FILE, Project};

/// The working tree, held against the merge base of `HEAD` and a revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comparison {
    /// The revision as the user named it.
    pub base: String,
    /// The commit that is compared with.
    pub merge_base: String,
    /// By path from the root of the project. Committed, staged, unstaged and
    /// untracked changes count alike; a rename is a deletion and an addition.
    pub changed_files: BTreeMap<String, Change>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    Added,
    Modified,
    Deleted,
}

impl Comparison {
    // [impl:review/fr-001#1]
    pub fn new(project: &Project, base: &str) -> Result<Self> {
        let root = project.root();
        let (head, commit) = head_and(root, base)?;
        let Ok(merge_base) = git(root, &["merge-base", &commit, &head]) else {
            return Err(unrelated(root, base));
        };
        let merge_base = line(&merge_base);
        Ok(Self {
            base: base.to_string(),
            changed_files: changed_files(root, &merge_base)?,
            merge_base,
        })
    }

    /// The same for the commits of `HEAD` alone, whatever is in the working tree.
    pub fn of_commits(project: &Project, base: &str) -> Result<Self> {
        let root = project.root();
        let (head, commit) = head_and(root, base)?;
        let Ok(merge_base) = git(root, &["merge-base", &commit, &head]) else {
            return Err(unrelated(root, base));
        };
        let merge_base = line(&merge_base);
        Ok(Self {
            base: base.to_string(),
            changed_files: tracked_changes(root, &[&merge_base, &head])?,
            merge_base,
        })
    }

    /// The first line of a report about it.
    pub fn heading(&self) -> String {
        let commit = self.merge_base.get(..12).unwrap_or(&self.merge_base);
        let base = &self.base;
        format!("Working tree compared with {commit}, the merge base with {base}")
    }

    // [impl:review/fr-002#1]
    /// The files of the merge base in a temporary directory, as far as
    /// `wanted` accepts their names.
    pub fn base_tree(&self, project: &Project, wanted: fn(&Path) -> bool) -> Result<BaseTree> {
        tree_of(project, &self.merge_base, &self.base, wanted)
    }
}

/// The files of a commit in a temporary directory, as far as `wanted` accepts
/// their names. `name` is what people call the commit. Ignore files always come
/// along, those above the project included, because they decide what is traced.
pub fn tree_of(
    project: &Project,
    commit: &str,
    name: &str,
    wanted: fn(&Path) -> bool,
) -> Result<BaseTree> {
    let root = project.root();
    let prefix = git(root, &["rev-parse", "--show-prefix"])?;
    let prefix = path(prefix.strip_suffix(b"\n").unwrap_or(&prefix));
    let dir = tempfile::Builder::new()
        .prefix("specknit-base-")
        .tempdir()
        .map_err(Error::io("create a directory in", &std::env::temp_dir()))?;
    let tree = BaseTree {
        project: Project::at(dir.path().join(&prefix)),
        name: name.to_string(),
        _dir: dir,
    };
    let top = tree._dir.path();
    create_dir(tree.project.root())?;
    copy_excludes(root, top)?;

    let listing = git(root, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    let mut objects = Vec::new();
    for entry in listing.split(|byte| *byte == 0) {
        let Some(tab) = entry.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        let (meta, name) = (String::from_utf8_lossy(&entry[..tab]), &entry[tab + 1..]);
        let mut meta = meta.split(' ');
        // Links and submodules are not traced either.
        if !meta.next().is_some_and(|mode| mode.starts_with("100")) {
            continue;
        }
        let name = path(name);
        if !name.components().all(|c| matches!(c, Component::Normal(_))) {
            let name = name.display();
            return Err(Error::usage(format!("unexpected path in Git: {name}")));
        }
        let is_ignore_file = [".gitignore", ".ignore"]
            .iter()
            .any(|ignore| name.file_name() == Some(OsStr::new(ignore)));
        let parent = name.parent().unwrap_or(Path::new(""));
        let applies = name.starts_with(&prefix) || prefix.starts_with(parent);
        let is_wanted = name.starts_with(&prefix) && wanted(&name);
        if let Some(object) = meta.nth(1)
            && (is_wanted || (is_ignore_file && applies))
        {
            objects.push((object.to_string(), top.join(&name)));
        }
    }
    write_objects(root, &objects)?;
    Ok(tree)
}

/// `.git/info/exclude` is in no commit, but hides files as well.
#[expect(
    clippy::disallowed_methods,
    reason = "this is in a temporary directory"
)]
fn copy_excludes(root: &Path, top: &Path) -> Result<()> {
    let excludes = git(root, &["rev-parse", "--git-path", "info/exclude"])?;
    let excludes = path(excludes.strip_suffix(b"\n").unwrap_or(&excludes));
    if let Some(text) = crate::files::read_optional(&root.join(excludes))? {
        let info = top.join(".git").join("info");
        create_dir(&info)?;
        let file = info.join("exclude");
        std::fs::write(&file, text).map_err(Error::io("write", &file))?;
    }
    Ok(())
}

/// Runs `git` in the project with these arguments.
pub fn runner(project: &Project) -> impl Fn(&[&str]) -> Result<Vec<u8>> + Sync {
    |args| git(project.root(), args)
}

/// Whether the clone can miss a part of the history.
pub fn is_shallow(project: &Project) -> Result<bool> {
    let answer = git(project.root(), &["rev-parse", "--is-shallow-repository"])?;
    Ok(line(&answer) != "false")
}

/// The mode of a file and the ID of its content, or `None` if it is not there.
type Blob = Option<String>;

// [impl:change-review/fr-003#1]
/// The files of the project that differ between two commits, with both sides.
pub fn sides(project: &Project, from: &str, to: &str) -> Result<BTreeMap<String, [Blob; 2]>> {
    let options = [
        "diff",
        "--raw",
        "-z",
        "--no-abbrev",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=none",
        "--relative",
        from,
        to,
        "--",
        ".",
    ];
    let diff = git(project.root(), &options)?;
    let mut files = BTreeMap::new();
    // `:<mode> <mode> <ID> <ID> <status>`, and then the name
    let mut parts = diff.split(|byte| *byte == 0);
    while let (Some([b':', entry @ ..]), Some(name)) = (parts.next(), parts.next()) {
        let entry = String::from_utf8_lossy(entry);
        let entry: Vec<&str> = entry.split(' ').collect();
        let [old_mode, new_mode, old, new, _] = entry[..] else {
            return Err(Error::usage("git diff gave an answer that cannot be read"));
        };
        let blob = |mode: &str, id: &str| {
            let exists = mode.bytes().any(|byte| byte != b'0');
            exists.then(|| format!("{mode} {id}"))
        };
        let sides = [blob(old_mode, old), blob(new_mode, new)];
        // With a replacement character, two files could look like one.
        let name = std::str::from_utf8(name).map_err(|_| {
            let name = String::from_utf8_lossy(name);
            Error::usage(format!("the name of {name} is not UTF-8; rename the file"))
        })?;
        files.insert(name.to_string(), sides);
    }
    Ok(files)
}

/// The place of the project in its repository: empty, or with a slash at the end.
pub fn prefix(project: &Project) -> Result<String> {
    git(project.root(), &["rev-parse", "--show-prefix"]).map(|prefix| line(&prefix))
}

/// The commit of `HEAD`.
pub fn head(project: &Project) -> Result<String> {
    Ok(head_and(project.root(), "HEAD")?.0)
}

/// The files of the project that differ from a commit, whatever `HEAD` is now.
pub fn changed_since(project: &Project, commit: &str) -> Result<BTreeMap<String, Change>> {
    changed_files(project.root(), commit)
}

/// What is in the working tree, as `HEAD` and what differs from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingTree {
    pub commit: String,
    /// Whether nothing differs in the whole repository.
    pub is_clean: bool,
    /// The files of the project that differ, with the IDs of their content.
    /// `None` for one that is gone. Ignored files are left out.
    pub files: BTreeMap<String, Option<String>>,
}

// [impl:fingerprint/fr-001#1]
/// The working tree as it is now.
pub fn working_tree(project: &Project) -> Result<WorkingTree> {
    let root = project.root();
    let commit = head(project)?;
    let prefix = git(root, &["rev-parse", "--show-prefix"])?;
    let prefix = String::from_utf8_lossy(prefix.strip_suffix(b"\n").unwrap_or(&prefix));
    let options = [
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--no-renames",
    ];
    let status = git(root, &options)?;
    let entries = status.split(|byte| *byte == 0);
    // Two letters and a space come before each path.
    let changed: Vec<_> = entries.filter_map(|entry| entry.get(3..)).collect();
    let mut files = BTreeMap::new();
    let mut present = Vec::new();
    for path in &changed {
        let path = String::from_utf8_lossy(path);
        // A directory is another repository, of which Git tells nothing.
        let Some(file) = path.strip_prefix(&*prefix).filter(|f| !f.ends_with('/')) else {
            continue;
        };
        if root
            .join(file)
            .symlink_metadata()
            .is_ok_and(|data| data.is_dir())
        {
            continue;
        }
        files.insert(file.to_string(), None);
        present.push(file.to_string());
    }
    files.extend(content_ids(project, &present)?);
    Ok(WorkingTree {
        commit,
        is_clean: changed.is_empty(),
        files,
    })
}

/// The IDs that Git gives to the content of files, which it reads for that.
/// `None` for a file that does not exist. Times play no part.
pub fn content_ids(
    project: &Project,
    files: &[String],
) -> Result<BTreeMap<String, Option<String>>> {
    let root = project.root();
    let mut ids = BTreeMap::new();
    let mut names = Vec::new();
    for file in files {
        let path = root.join(file);
        match path.symlink_metadata() {
            // Git keeps where a link leads, not what is there.
            Ok(data) if data.is_symlink() => {
                let target = std::fs::read_link(&path).map_err(Error::io("read", &path))?;
                let id = hash(root, &["--stdin"], target.as_os_str().as_encoded_bytes())?;
                ids.insert(file.clone(), Some(line(&id)));
            }
            Ok(data) if data.is_file() => names.push(file),
            Ok(_) => {
                let reason = std::io::Error::other("it is no file");
                return Err(Error::io("read", &path)(reason));
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                ids.insert(file.clone(), None);
            }
            Err(error) => return Err(Error::io("read", &path)(error)),
        }
    }
    if names.is_empty() {
        return Ok(ids);
    }
    // Git reads the names from the top of the repository.
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    let top = path(top.strip_suffix(b"\n").unwrap_or(&top));
    let prefix = git(root, &["rev-parse", "--show-prefix"])?;
    let prefix = String::from_utf8_lossy(prefix.strip_suffix(b"\n").unwrap_or(&prefix));
    let mut input = String::new();
    for name in &names {
        input += &quoted(&format!("{prefix}{name}"));
        input.push('\n');
    }
    let found = hash(&top, &["--stdin-paths"], input.as_bytes())?;
    let found = String::from_utf8_lossy(&found);
    let found: Vec<&str> = found.lines().collect();
    if found.len() != names.len() {
        return Err(Error::usage("git hash-object did not read every file"));
    }
    let pairs = names.into_iter().zip(found);
    ids.extend(pairs.map(|(name, id)| (name.clone(), Some(id.to_string()))));
    Ok(ids)
}

/// A name for a list with one in each line.
fn quoted(name: &str) -> String {
    if !name.starts_with('"') && !name.contains(['\n', '\r']) {
        return name.to_string();
    }
    let name = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", name.replace('\n', "\\n").replace('\r', "\\r"))
}

fn hash(dir: &Path, options: &[&str], input: &[u8]) -> Result<Vec<u8>> {
    // A file instead of a pipe: Git may answer before it has read everything.
    let failed = |error| Error::io("run git hash-object in", dir)(error);
    let mut file = tempfile::tempfile().map_err(failed)?;
    file.write_all(input).map_err(failed)?;
    file.rewind().map_err(failed)?;
    let mut command = command(dir, &[&["hash-object"], options].concat());
    let output = command.stdin(file).output().map_err(failed)?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let message = String::from_utf8_lossy(&output.stderr);
    Err(Error::usage(format!("git hash-object: {}", message.trim())))
}

/// The files of the project in a commit, with the IDs of their content.
pub fn ids_in(project: &Project, commit: &str) -> Result<BTreeMap<String, String>> {
    let listing = git(project.root(), &["ls-tree", "-r", "-z", commit])?;
    let entries = listing.split(|byte| *byte == 0);
    let files = entries.filter_map(|entry| {
        let tab = entry.iter().position(|byte| *byte == b'\t')?;
        let meta = String::from_utf8_lossy(&entry[..tab]);
        let mut meta = meta.split(' ').skip(1);
        // not a submodule
        let id = meta
            .next()
            .filter(|kind| *kind == "blob")
            .and(meta.next())?;
        let name = String::from_utf8_lossy(&entry[tab + 1..]);
        Some((name.into_owned(), id.to_string()))
    });
    Ok(files.collect())
}

/// The files that Git can tell something about: those that are tracked, and
/// those that it would add.
pub fn visible(project: &Project) -> Result<BTreeSet<String>> {
    let options = [
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
    ];
    let names = git(project.root(), &options)?;
    let names = names.split(|byte| *byte == 0);
    let names = names.map(|name| String::from_utf8_lossy(name).into_owned());
    Ok(names.filter(|name| !name.is_empty()).collect())
}

/// Whether a repository tracks each of `files`, wherever links lead, or why that
/// is not known. Outside of a repository, nothing is tracked.
pub fn tracked<'a>(
    files: impl Iterator<Item = &'a PathBuf>,
) -> BTreeMap<PathBuf, std::result::Result<bool, String>> {
    let mut found = BTreeMap::new();
    let mut by_dir: BTreeMap<PathBuf, Vec<(OsString, &PathBuf)>> = BTreeMap::new();
    for file in files {
        match file.canonicalize().map_err(Error::io("read", file)) {
            Ok(real) => {
                if let (Some(dir), Some(name)) = (real.parent(), real.file_name()) {
                    let names = by_dir.entry(dir.to_path_buf()).or_default();
                    names.push((name.to_os_string(), file));
                }
            }
            Err(error) => {
                found.insert(file.clone(), Err(error.to_string()));
            }
        }
    }
    for (dir, files) in by_dir {
        let names = names_in(&dir).map_err(|error| error.to_string());
        found.extend(files.into_iter().map(|(name, file)| {
            let names = names.as_ref().map_err(String::clone);
            let is_tracked = names.map(|names| names.contains(Path::new(&name)));
            (file.clone(), is_tracked)
        }));
    }
    found
}

/// The files in and below `dir` that its repository tracks, if it is in one.
fn names_in(dir: &Path) -> Result<BTreeSet<PathBuf>> {
    if !dir.ancestors().any(|dir| dir.join(".git").exists()) {
        return Ok(BTreeSet::new());
    }
    let names = git(dir, &["ls-files", "-z"])?;
    Ok(names.split(|byte| *byte == 0).map(path).collect())
}

/// What the history of `HEAD` has.
#[derive(Debug)]
pub struct History {
    pub texts: Vec<String>,
    /// Why there can be more, if there can.
    pub incomplete: Option<String>,
}

// [impl:lifecycle/fr-007#1]
/// The versions of Markdown files in which a line with one of the IDs came or
/// went. `keys` are IDs without a revision.
pub fn versions_with(project: &Project, keys: &[&str]) -> History {
    let root = project.root();
    let found = texts_with(root, keys);
    let shallow = git(root, &["rev-parse", "--is-shallow-repository"]);
    let is_shallow = shallow.is_ok_and(|answer| line(&answer) == "true");
    let (texts, incomplete) = match found {
        Err(error) => (Vec::new(), Some(error.to_string())),
        Ok(texts) if is_shallow => (
            texts,
            Some("this checkout is shallow; run `git fetch --unshallow`, or set `fetch-depth: 0` for actions/checkout".to_string()),
        ),
        Ok(texts) => (texts, None),
    };
    History { texts, incomplete }
}

fn texts_with(root: &Path, keys: &[&str]) -> Result<Vec<String>> {
    head_and(root, "HEAD").map_err(|error| error.within("there is no Git history"))?;
    let mut objects = BTreeSet::new();
    // The length of an argument is limited.
    for keys in keys.chunks(1000) {
        let keys = keys.join("|").replace('.', "[.]");
        let pattern = format!("-G^[[:space:]]*`({keys})#");
        let options = [
            "log",
            "--format=",
            "--raw",
            "--no-abbrev",
            // What only a merge added counts, too.
            "--diff-merges=first-parent",
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-show-signature",
            &pattern,
            "HEAD",
            "--",
            ":(top,icase)*.md",
            ":(top,icase)*.markdown",
        ];
        let log = git(root, &options)?;
        // `:100644 100644 <before> <after> M<tab><file>`, with zeros for no file
        for entry in String::from_utf8_lossy(&log).lines() {
            let objects_of = entry.split_whitespace().skip(2).take(2);
            let present = objects_of.filter(|object| object.bytes().any(|byte| byte != b'0'));
            objects.extend(present.map(str::to_string));
        }
    }
    let dir = tempfile::Builder::new()
        .prefix("specknit-history-")
        .tempdir()
        .map_err(Error::io("create a directory in", &std::env::temp_dir()))?;
    let files = objects.into_iter().map(|object| {
        let file = dir.path().join(&object);
        (object, file)
    });
    let files: Vec<_> = files.collect();
    if files.is_empty() {
        return Ok(Vec::new());
    }
    write_objects(root, &files)?;
    let texts = files.iter().map(|(_, file)| {
        let bytes = std::fs::read(file).map_err(Error::io("read", file))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    });
    texts.collect()
}

/// A file of the project in a commit, or `None` if the commit has none.
pub fn content_in(project: &Project, commit: &str, file: &str) -> Result<Option<Vec<u8>>> {
    let root = project.root();
    if git(root, &["ls-tree", "-z", commit, "--", file])?.is_empty() {
        return Ok(None);
    }
    git(root, &["cat-file", "blob", &format!("{commit}:./{file}")]).map(Some)
}

/// The project as it was. Removed when dropped.
#[derive(Debug)]
pub struct BaseTree {
    pub project: Project,
    /// The revision as the user named it.
    name: String,
    _dir: TempDir,
}

impl BaseTree {
    /// Name a file of the base as Git does. The temporary directory has another
    /// name each time.
    pub fn describe(&self, error: Error) -> Error {
        let root = self.project.root().display().to_string();
        let dir = format!("{}/", root.trim_end_matches('/'));
        let named = |text: &str| text.replace(&dir, &format!("{}:", self.name));
        match error {
            Error::Io { context, source } => Error::Io {
                context: named(&context),
                source,
            },
            Error::Usage(message) => Error::Usage(named(&message)),
            error => error,
        }
    }
}

/// A revision that a change cannot influence, and where the change began.
#[derive(Debug)]
pub struct TrustedBase {
    /// The revision as the user named it.
    pub name: String,
    pub tip: Snapshot,
    /// All of them, because a history can be made to have several.
    pub merge_bases: Vec<Snapshot>,
}

/// The project in a commit.
#[derive(Debug)]
pub struct Snapshot {
    pub commit: String,
    /// Paths from the root of the project.
    pub files: BTreeSet<String>,
    root: PathBuf,
}

impl TrustedBase {
    /// `cwd` is the directory from which the project was found. If it leads
    /// to another project in the base, there is no result: a new root would
    /// hide the settings of the old one.
    pub fn load(project: &Project, cwd: &Path, revision: &str) -> Result<Self> {
        let root = project.root();
        let (head, tip) = head_and(root, revision)?;
        refuse_ambiguous(root, revision)?;
        let Ok(merge_bases) = git(root, &["merge-base", "--all", &tip, &head]) else {
            return Err(unrelated(root, revision));
        };
        let prefix = |dir| git(dir, &["rev-parse", "--show-prefix"]);
        let (prefix, start) = (prefix(root)?, prefix(cwd)?);
        let trim = |prefix| {
            String::from_utf8_lossy(prefix)
                .trim_end_matches('\n')
                .to_string()
        };
        let (prefix, start) = (trim(&prefix), trim(&start));
        let snapshot = |commit: &str, all: &BTreeSet<String>| Snapshot {
            commit: commit.to_string(),
            files: all
                .iter()
                .filter_map(|file| file.strip_prefix(&prefix).map(str::to_string))
                .collect(),
            root: root.to_path_buf(),
        };

        let all = tree(root, &tip)?;
        let before = project_prefix(&all, &start);
        if before.as_ref().is_some_and(|before| *before != prefix) {
            return Err(Error::usage(format!(
                "the root of the project is `./{prefix}`, but `./{}` in {revision}; run the command in the root that {revision} has",
                before.unwrap_or_default()
            )));
        }
        let merge_bases = String::from_utf8_lossy(&merge_bases);
        let merge_bases = merge_bases.lines().map(|commit| {
            let files = tree(root, commit)?;
            Ok(snapshot(commit, &files))
        });
        Ok(Self {
            name: revision.to_string(),
            merge_bases: merge_bases.collect::<Result<_>>()?,
            tip: snapshot(&tip, &all),
        })
    }
}

impl Snapshot {
    /// The text of a file, or `None` if the commit does not have it.
    pub fn read_text(&self, file: &str) -> Result<Option<String>> {
        if !self.files.contains(file) {
            return Ok(None);
        }
        let object = format!("{}:./{file}", self.commit);
        let content = git(&self.root, &["cat-file", "blob", &object])?;
        let text = String::from_utf8(content);
        text.map(Some)
            .map_err(|_| Error::usage(format!("{}:{file} is not UTF-8", self.commit)))
    }
}

/// Every file of a commit, from the root of the repository.
fn tree(root: &Path, commit: &str) -> Result<BTreeSet<String>> {
    let options = ["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit];
    let names = git(root, &options)?;
    let names = names
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty());
    Ok(names
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

/// What [`Project::find_or_at`] does, in the files of a commit. Prefixes are
/// empty or end with `/`.
fn project_prefix(files: &BTreeSet<String>, start: &str) -> Option<String> {
    let ends = start.match_indices('/').map(|(at, _)| at + 1);
    let dirs: Vec<&str> = std::iter::once(0)
        .chain(ends)
        .map(|end| &start[..end])
        .collect();
    let nearest = |marks: &dyn Fn(&str) -> bool| {
        let dir = dirs.iter().rev().find(|dir| marks(dir));
        dir.map(ToString::to_string)
    };
    nearest(&|dir| {
        let specify = format!("{dir}.specify/");
        let mut from = files.range(specify.clone()..);
        from.next().is_some_and(|file| file.starts_with(&specify))
    })
    .or_else(|| nearest(&|dir| files.contains(&format!("{dir}{CONFIG_FILE}"))))
}

/// A tag comes before a branch of the same name, so whoever can push a tag
/// could replace the base. Git only warns.
fn refuse_ambiguous(root: &Path, revision: &str) -> Result<()> {
    let name = revision.split(['^', '~', ':', '@']).next();
    let name = name.unwrap_or_default();
    if name.is_empty() || name.starts_with("refs/") {
        return Ok(());
    }
    let places = ["refs/", "refs/tags/", "refs/heads/", "refs/remotes/"];
    let names = places.map(|place| format!("{place}{name}"));
    let found: Vec<_> = names
        .iter()
        .filter(|name| git(root, &["show-ref", "--verify", "--quiet", name]).is_ok())
        .map(String::as_str)
        .collect();
    if found.len() > 1 {
        return Err(Error::usage(format!(
            "{revision} is ambiguous; use one of the full names: {}",
            found.join(", ")
        )));
    }
    Ok(())
}

/// The commits of `HEAD` and of `base`.
fn head_and(root: &Path, base: &str) -> Result<(String, String)> {
    git(root, &["rev-parse", "--show-toplevel"])
        .map_err(|error| error.within("the comparison needs a Git repository"))?;
    let resolve = |revision: &str| {
        let commit = format!("{revision}^{{commit}}");
        let args = ["rev-parse", "--verify", "--quiet", "--end-of-options"];
        git(root, &[&args[..], &[&commit]].concat()).map(|commit| line(&commit))
    };
    let head = resolve("HEAD")
        .map_err(|_| Error::usage("the repository has no commit to compare with"))?;
    let commit = resolve(base).map_err(|_| missing_base(base))?;
    Ok((head, commit))
}

fn missing_base(base: &str) -> Error {
    let hint = match base.split_once('/') {
        Some((remote, branch)) => format!(
            "`git fetch {remote} {branch}:refs/remotes/{remote}/{branch}`, or name another revision with --base"
        ),
        None => "`git fetch`, or name another revision with --base".to_string(),
    };
    Error::usage(format!(
        "the base {base} is not in this repository; fetch it with {hint}"
    ))
}

fn unrelated(root: &Path, base: &str) -> Error {
    let shallow = git(root, &["rev-parse", "--is-shallow-repository"]);
    Error::usage(if shallow.is_ok_and(|answer| line(&answer) == "true") {
        format!(
            "this shallow checkout does not reach the merge base with {base}; run `git fetch --unshallow`, or set `fetch-depth: 0` for actions/checkout"
        )
    } else {
        format!("HEAD and {base} have no common commit")
    })
}

/// Between two commits, or between one and the working tree.
fn tracked_changes(root: &Path, commits: &[&str]) -> Result<BTreeMap<String, Change>> {
    let mut files = BTreeMap::new();
    let options = [
        "diff",
        "--name-status",
        "-z",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--relative",
    ];
    let diff = git(root, &[&options[..], commits, &["--", "."]].concat())?;
    let mut parts = diff.split(|byte| *byte == 0);
    while let (Some([status, ..]), Some(name)) = (parts.next(), parts.next()) {
        let change = match status {
            b'A' => Change::Added,
            b'D' => Change::Deleted,
            _ => Change::Modified,
        };
        files.insert(String::from_utf8_lossy(name).into_owned(), change);
    }
    Ok(files)
}

fn changed_files(root: &Path, commit: &str) -> Result<BTreeMap<String, Change>> {
    let mut files = tracked_changes(root, &[commit])?;
    let options = ["ls-files", "--others", "--exclude-standard", "-z"];
    let untracked = git(root, &options)?;
    for name in untracked.split(|byte| *byte == 0) {
        if !name.is_empty() {
            let name = String::from_utf8_lossy(name).into_owned();
            // Removed from the index only: the file is still there.
            let change = files.get(&name).map_or(Change::Added, |_| Change::Modified);
            files.insert(name, change);
        }
    }
    Ok(files)
}

fn write_objects(root: &Path, objects: &[(String, PathBuf)]) -> Result<()> {
    // A file instead of a pipe: Git may answer before it has read everything.
    let failed = |error| Error::io("read objects of", root)(error);
    let mut names = tempfile::tempfile().map_err(failed)?;
    for (object, _) in objects {
        writeln!(names, "{object}").map_err(failed)?;
    }
    names.rewind().map_err(failed)?;
    let mut child = command(root, &["cat-file", "--batch"])
        .stdin(names)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(Error::io("run git in", root))?;
    let mut output = BufReader::new(child.stdout.take().expect("stdout is piped"));
    let written = objects
        .iter()
        .try_for_each(|(object, file)| write_object(&mut output, object, file));
    drop(output);
    let status = child.wait().map_err(failed)?;
    written?;
    if !status.success() {
        return Err(Error::usage(format!("git cat-file failed: {status}")));
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "this is in a temporary directory"
)]
fn write_object(output: &mut impl BufRead, object: &str, file: &Path) -> Result<()> {
    let failed = |error| Error::io("read an object for", file)(error);
    let mut header = String::new();
    output.read_line(&mut header).map_err(failed)?;
    let size = header.trim_end().rsplit(' ').next();
    let Some(size) = size.and_then(|size| size.parse::<u64>().ok()) else {
        return Err(Error::usage(format!(
            "Git has no object {object} for {}; run `git fetch`",
            file.display()
        )));
    };
    create_dir(file.parent().expect("a file has a directory"))?;
    let mut target = File::create(file).map_err(Error::io("create", file))?;
    let copied = std::io::copy(&mut output.by_ref().take(size), &mut target).map_err(failed)?;
    let mut newline = [0];
    output.read_exact(&mut newline).map_err(failed)?;
    if copied != size {
        return Err(failed(std::io::ErrorKind::UnexpectedEof.into()));
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "this is in a temporary directory"
)]
fn create_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(Error::io("create", dir))
}

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"])
        .args(args)
        .current_dir(dir)
        // Without it, `git diff` may refresh the index.
        .env("GIT_OPTIONAL_LOCKS", "0");
    command
}

fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = command(dir, args)
        .stdin(Stdio::null())
        .output()
        .map_err(Error::io("run git in", dir))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let message = String::from_utf8_lossy(&output.stderr);
    let name = args.first().copied().unwrap_or_default();
    Err(Error::usage(format!("git {name}: {}", message.trim())))
}

fn line(output: &[u8]) -> String {
    String::from_utf8_lossy(output).trim().to_string()
}

#[cfg(unix)]
fn path(bytes: &[u8]) -> PathBuf {
    let name: &OsStr = std::os::unix::ffi::OsStrExt::from_bytes(bytes);
    PathBuf::from(name)
}

#[cfg(not(unix))]
fn path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}
