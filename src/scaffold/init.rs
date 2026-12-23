//! `specknit init`: scaffolds `.specify/` and the agent skills.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::manifest::Decision;
pub use super::manifest::{MANIFEST, Manifest, hash};
use super::{skills, templates};
use crate::error::{Error, Result};
use crate::files::{self, read_optional};
use crate::output::Report;

/// Holds the project's own text, so it is created once and never overwritten.
pub const CONSTITUTION: &str = ".specify/memory/constitution.md";

// [impl:core/fr-015#1]
/// Keeps the lock of `feature new` out of the project's history.
const LOCAL_IGNORES: (&str, &str) = (".specify/.gitignore", "/feature.lock\n");

#[derive(Debug, Clone)]
pub struct Options {
    pub agent: String,
    /// Overwrite files the user edited.
    pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InitReport {
    pub root: PathBuf,
    pub agent: String,
    /// Paths relative to the root, with `/` separators.
    pub written: Vec<String>,
    pub unchanged: Vec<String>,
    /// Edited by the user and therefore left alone.
    pub kept: Vec<String>,
}

impl Report for InitReport {
    fn text(&self) -> String {
        let mut lines = vec![format!(
            "Initialized {}: {} files written, {} unchanged",
            self.root.display(),
            self.written.len(),
            self.unchanged.len()
        )];
        if !self.kept.is_empty() {
            lines.push("Kept because they were edited (--force overwrites them):".to_string());
            lines.extend(self.kept.iter().map(|path| format!("  {path}")));
        }
        lines.push("Next: run /specknit-constitution, then /specknit-specify".to_string());
        lines.join("\n")
    }
}

// [impl:core/fr-012#1]
/// Install [`templates::all`] and the agent's [`skills::Agent::files`] into
/// `root`, creating it if missing.
pub fn init(root: &Path, options: &Options) -> Result<InitReport> {
    let agent = skills::agent(&options.agent)?;
    // --force also repairs an unreadable manifest.
    let mut manifest = match Manifest::load(root) {
        Err(_) if options.force => Manifest::default(),
        Err(error) => {
            return Err(Error::usage(format!(
                "{error}; restore the file, or run `specknit init --force`, which also resets edited \
                 templates and skills"
            )));
        }
        Ok(manifest) => manifest.unwrap_or_default(),
    };
    let templates = templates::all()
        .iter()
        .map(|file| (format!(".specify/templates/{}", file.name), file.content));
    let skills = agent
        .files()
        .iter()
        .map(|file| (file.path.to_string(), file.content));

    fs::create_dir_all(root).map_err(Error::io("create", root))?;
    let mut report = InitReport {
        root: std::path::absolute(root).map_err(Error::io("resolve", root))?,
        agent: options.agent.clone(),
        written: Vec::new(),
        unchanged: Vec::new(),
        kept: Vec::new(),
    };
    let mut pending = Vec::new();
    let ignores = std::iter::once((LOCAL_IGNORES.0.to_string(), LOCAL_IGNORES.1));
    for (path, content) in ignores.chain(templates).chain(skills) {
        let target = root.join(&path);
        let shipped = hash(content.as_bytes());
        let found = read_optional(&target)?.map(|bytes| hash(&bytes));
        match manifest.decide(&path, &shipped, found.as_deref(), options.force) {
            Decision::Unchanged => report.unchanged.push(path.clone()),
            Decision::Write => {
                pending.push((target, content));
                report.written.push(path.clone());
            }
            Decision::Keep => {
                report.kept.push(path);
                continue;
            }
        }
        manifest.files.insert(path, shipped);
    }

    // [impl:core/fr-014#1]
    let constitution = root.join(CONSTITUTION);
    let has_constitution = constitution
        .try_exists()
        .map_err(Error::io("read", &constitution))?;
    if has_constitution {
        report.unchanged.push(CONSTITUTION.to_string());
    } else {
        report.written.push(CONSTITUTION.to_string());
    }

    // Refuse a bad destination before the first change.
    let manifest_path = root.join(MANIFEST);
    files::target(root, &manifest_path)?;
    for (target, _) in &pending {
        files::target(root, target)?;
    }
    if !has_constitution {
        files::target(root, &constitution)?;
    }

    // The manifest comes last. After an interruption the next run finds the
    // files that are already new, or keeps them as edited.
    for (target, content) in pending {
        files::replace(root, &target, content)?;
    }
    if !has_constitution {
        files::create(root, &constitution, templates::CONSTITUTION.content)?;
    }

    manifest.version = env!("CARGO_PKG_VERSION").to_string();
    manifest.agent = options.agent.clone();
    let json = serde_json::to_string_pretty(&manifest).expect("a manifest is plain data");
    files::replace(root, &manifest_path, &format!("{json}\n"))?;
    Ok(report)
}
