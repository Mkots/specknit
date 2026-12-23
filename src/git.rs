//! What changed since a Git revision. Only reads: `git` is asked for objects
//! and names, and nothing in the repository or its index is written.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::project::Project;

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

    // [impl:review/fr-002#1]
    /// The files of the merge base in a temporary directory, as far as
    /// `wanted` accepts their names. Ignore files always come along, those
    /// above the project included, because they decide what is traced.
    pub fn base_tree(&self, project: &Project, wanted: fn(&Path) -> bool) -> Result<BaseTree> {
        let root = project.root();
        let prefix = git(root, &["rev-parse", "--show-prefix"])?;
        let prefix = path(prefix.strip_suffix(b"\n").unwrap_or(&prefix));
        let dir = tempfile::Builder::new()
            .prefix("specknit-base-")
            .tempdir()
            .map_err(Error::io("create a directory in", &std::env::temp_dir()))?;
        let tree = BaseTree {
            project: Project::at(dir.path().join(&prefix)),
            _dir: dir,
        };
        let top = tree._dir.path();
        create_dir(tree.project.root())?;
        self.copy_excludes(root, top)?;

        let listing = git(
            root,
            &["ls-tree", "-r", "-z", "--full-tree", &self.merge_base],
        )?;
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
    fn copy_excludes(&self, root: &Path, top: &Path) -> Result<()> {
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
}

/// The project as it was. Removed when dropped.
#[derive(Debug)]
pub struct BaseTree {
    pub project: Project,
    _dir: TempDir,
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

fn changed_files(root: &Path, commit: &str) -> Result<BTreeMap<String, Change>> {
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
    let diff = git(root, &[&options[..], &[commit, "--", "."]].concat())?;
    let mut parts = diff.split(|byte| *byte == 0);
    while let (Some([status, ..]), Some(name)) = (parts.next(), parts.next()) {
        let change = match status {
            b'A' => Change::Added,
            b'D' => Change::Deleted,
            _ => Change::Modified,
        };
        files.insert(String::from_utf8_lossy(name).into_owned(), change);
    }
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
