//! The protected files in the working tree.

use std::collections::BTreeSet;
use std::path::Path;

use super::policy::Policy;
use super::report::Problem;
use super::signature::SUFFIX;
use crate::error::{Error, Result};

/// What a policy finds below the root of a project. Paths start there.
#[derive(Debug, Default)]
pub struct Scan {
    pub files: BTreeSet<String>,
    /// What stands where a protected file could be.
    pub problems: Vec<Problem>,
}

// [impl:approval/fr-006#1]
/// Look for the files themselves and not for what Git or the trace sees: a
/// line in `.gitignore` must not take the protection away.
pub fn scan(root: &Path, policy: &Policy) -> Result<Scan> {
    let mut scan = Scan::default();
    walk(root, "", policy, &mut scan)?;
    scan.problems.sort();
    Ok(scan)
}

fn walk(dir: &Path, prefix: &str, policy: &Policy, scan: &mut Scan) -> Result<()> {
    for entry in std::fs::read_dir(dir).map_err(Error::io("read", dir))? {
        let entry = entry.map_err(Error::io("read", dir))?;
        let (name, file) = (entry.file_name(), entry.path());
        let path = format!("{prefix}{}", name.to_string_lossy());
        let reached = || policy.patterns().any(|pattern| pattern.reaches(&path));
        let mut problem = |path: &str, reason: &str| {
            scan.problems.push(Problem::new(path, reason));
        };
        let kind = entry.file_type().map_err(Error::io("read", &file))?;
        if kind.is_symlink() {
            let document = path.strip_suffix(SUFFIX);
            if document.is_some_and(|document| policy.protects(document)) {
                problem(&path, "is a link; a signature has to be a regular file");
            } else if policy.protects(&path) {
                problem(&path, "is a link; only a regular file can be approved");
            } else if file.is_dir() && reached() && !in_node_modules(&path) {
                problem(
                    &path,
                    "is a link to a directory that may hold protected files; they can only be approved in a regular one",
                );
            }
        } else if kind.is_dir() {
            if name != ".git" && reached() {
                walk(&file, &format!("{path}/"), policy, scan)?;
            }
        } else if let Some(document) = path.strip_suffix(SUFFIX) {
            let there = file.with_extension("");
            if policy.protects(document) && there.symlink_metadata().is_err() {
                problem(&path, "is an approval of a file that is not there");
            }
        } else if policy.protects(&path) {
            if name.to_str().is_some() {
                scan.files.insert(path);
            } else {
                problem(&path, "has a name that is not UTF-8 and cannot be approved");
            }
        }
    }
    Ok(())
}

/// Package managers fill these directories with links.
fn in_node_modules(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules")
}
