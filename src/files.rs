//! File operations that the commands share. Writing into a project never leaves
//! its root, and never half a file.
//!
//! A repository can hold symbolic links that lead anywhere, so every command
//! that writes to a path it chose itself goes through this module. It does not
//! defend against a program that changes links while specknit runs.
//!
//! `clippy.toml` forbids direct writes in the other modules. One that needs
//! them says why.
#![allow(
    clippy::disallowed_methods,
    reason = "this is the module that checks the paths"
)]

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

use ignore::WalkBuilder;
use tempfile::NamedTempFile;

use crate::error::{Error, Result};
use crate::project::Project;

/// Starts the names of temporary files and directories. An interrupted command
/// can leave one behind; nothing reads it.
const TEMP_PREFIX: &str = ".specknit-";

/// Resolve `.` and `..` by name, without looking at the file system.
pub fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            part => normalized.push(part),
        }
    }
    normalized
}

/// Whether two paths are the same, or one is inside of the other. A path may not
/// exist yet.
pub fn overlap(a: &str, b: &str) -> bool {
    parts(a).iter().zip(&parts(b)).all(|(a, b)| a == b)
}

/// Whether `path` is `entry`, or in the directory `entry`.
pub fn covers(entry: &str, path: &str) -> bool {
    let entry = parts(entry);
    !entry.is_empty() && parts(path).starts_with(&entry)
}

/// The names in a path, up to the first wildcard. Some file systems do not
/// tell upper and lower case apart.
pub fn parts(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part if part.contains(['*', '?', '{']) => break,
            part => parts.push(part.to_lowercase()),
        }
    }
    parts
}

/// The content of a file, or `None` if there is no such file.
pub fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    existing(path, fs::read(path))
}

/// Like `read_optional`, for a file that has to be UTF-8.
pub fn read_text_optional(path: &Path) -> Result<Option<String>> {
    existing(path, fs::read_to_string(path))
}

fn existing<T>(path: &Path, content: io::Result<T>) -> Result<Option<T>> {
    match content {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io("read", path)(error)),
    }
}

// [impl:core/fr-028#2]
/// The real path behind `path`, which need not exist. Links are followed, and
/// one that leads out of `root` or nowhere is refused.
pub fn inside(root: &Path, path: &Path) -> Result<PathBuf> {
    let real_root = root.canonicalize().map_err(Error::io("resolve", root))?;
    let mut missing = Vec::new();
    let mut existing = path;
    // `symlink_metadata` also finds a link whose target is missing
    while let Err(error) = existing.symlink_metadata() {
        let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
            return Err(Error::io("resolve", path)(error));
        };
        if error.kind() != ErrorKind::NotFound {
            return Err(Error::io("resolve", path)(error));
        }
        missing.push(name);
        existing = parent;
    }
    let mut real = existing.canonicalize().map_err(|error| {
        Error::usage(format!(
            "cannot write {}: the link {} cannot be followed: {error}",
            path.display(),
            existing.display()
        ))
    })?;
    if !real.starts_with(&real_root) {
        return Err(Error::usage(format!(
            "refusing to write {}: a link leads out of the project to {}",
            path.display(),
            real.display()
        )));
    }
    real.extend(missing.into_iter().rev());
    Ok(real)
}

/// Like [`inside`], for a file that is about to be written.
pub fn target(root: &Path, path: &Path) -> Result<PathBuf> {
    let real = inside(root, path)?;
    match real.metadata() {
        Ok(found) if !found.is_file() => Err(Error::usage(format!(
            "cannot write {}: it exists and is not a file",
            path.display()
        ))),
        // replacing a file needs no permission on the file itself
        Ok(found) if found.permissions().readonly() => Err(Error::usage(format!(
            "cannot write {}: it is read-only",
            path.display()
        ))),
        _ => Ok(real),
    }
}

/// Create or replace a file below `root`, and the directories above it.
pub fn replace(root: &Path, path: &Path, text: impl AsRef<[u8]>) -> Result<()> {
    let real = target(root, path)?;
    let file = prepare(&real, text.as_ref()).map_err(Error::io("write", path))?;
    if let Ok(found) = real.metadata() {
        file.as_file()
            .set_permissions(found.permissions())
            .map_err(Error::io("write", path))?;
    }
    file.persist(&real)
        .map_err(|error| Error::io("write", path)(error.error))?;
    Ok(())
}

/// Create a file below `root`, and the directories above it. Returns `false`
/// and changes nothing if the file exists, even if it appeared just now.
pub fn create(root: &Path, path: &Path, text: &str) -> Result<bool> {
    let real = target(root, path)?;
    let file = prepare(&real, text.as_bytes()).map_err(Error::io("write", path))?;
    match file.persist_noclobber(&real) {
        Ok(_) => Ok(true),
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(Error::io("write", path)(error.error)),
    }
}

/// Create the directory `path` below `root` with one file in it. It appears
/// with the file or not at all.
pub fn create_dir_with(root: &Path, path: &Path, name: &str, text: &str) -> Result<()> {
    let real = inside(root, path)?;
    let write = || {
        let parent = parent(&real)?;
        fs::create_dir_all(parent)?;
        let mut builder = tempfile::Builder::new();
        builder.prefix(TEMP_PREFIX);
        #[cfg(unix)]
        builder.permissions(mode(0o777));
        let dir = builder.tempdir_in(parent)?;
        let mut file = File::create_new(dir.path().join(name))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if real.symlink_metadata().is_ok() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        fs::rename(dir.path(), &real)
    };
    write().map_err(Error::io("create", path))
}

/// Remove a file below `root`. Of a link, only the link itself is removed.
pub fn remove(root: &Path, path: &Path) -> Result<()> {
    let real = place(root, path)?;
    fs::remove_file(real).map_err(Error::io("remove", path))
}

/// Remove a directory below `root` with all that is in it, if it is there. A
/// link that leads out of `root` is refused, and of another one only the link
/// itself is removed.
pub fn remove_dir(root: &Path, path: &Path) -> Result<()> {
    inside(root, path)?;
    match fs::remove_dir_all(place(root, path)?) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::io("remove", path)(error)),
        _ => Ok(()),
    }
}

/// Like [`inside`], without following `path` if it is a link itself.
fn place(root: &Path, path: &Path) -> Result<PathBuf> {
    let dir = parent(path).map_err(Error::io("resolve", path))?;
    let name = path.file_name().unwrap_or_default();
    Ok(inside(root, dir)?.join(name))
}

// [impl:core/fr-029#1]
/// The finished content in a temporary file next to `real`, ready to be moved
/// there in one step. It is removed when dropped.
fn prepare(real: &Path, text: &[u8]) -> io::Result<NamedTempFile> {
    let parent = parent(real)?;
    fs::create_dir_all(parent)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(TEMP_PREFIX).suffix(".tmp");
    #[cfg(unix)]
    builder.permissions(mode(0o666));
    let mut file = builder.tempfile_in(parent)?;
    file.write_all(text)?;
    file.as_file().sync_all()?;
    Ok(file)
}

/// The usual permissions of a new file, before the umask; those of a temporary
/// file are stricter.
#[cfg(unix)]
fn mode(mode: u32) -> fs::Permissions {
    std::os::unix::fs::PermissionsExt::from_mode(mode)
}

fn parent(path: &Path) -> io::Result<&Path> {
    path.parent().ok_or_else(|| ErrorKind::InvalidInput.into())
}

/// Every file below `root` that Git does not ignore, with paths from there,
/// sorted.
pub fn list_files(root: &Path) -> Vec<String> {
    let project = Project::at(root);
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .filter_entry(|entry| entry.file_name() != ".git" && entry.file_name() != "node_modules")
        .build();
    let files = walker.filter_map(|entry| {
        let entry = entry.ok()?;
        let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
        is_file.then(|| project.relative(entry.path()))
    });
    let mut files: Vec<String> = files.collect();
    files.sort();
    files
}

/// JSON as TypeScript reads it: with comments, and with a comma at the end.
pub fn without_comments(text: &str) -> String {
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
    fn json_with_comments_is_read() {
        let text = "{ // one\n \"a\": \"// no\", /* two */ \"b\": [1, 2,\n ],\n}";
        let value: serde_json::Value = serde_json::from_str(&without_comments(text)).unwrap();
        assert_eq!(value, serde_json::json!({"a": "// no", "b": [1, 2]}));
    }
}
