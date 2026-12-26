//! The Markdown files of a project, as flashtrace sees them.
//!
//! What is wrong with a document is up to [`super::rules`].

use std::path::{Path, PathBuf};

use super::relative;
use crate::documents::hidden_lines;
use crate::error::{Error, Result};

/// Directories that hold templates and prompts, never requirements.
const TOOL_DIRS: [&str; 2] = [".specify", ".claude"];

/// An item as flashtrace parsed it.
pub struct Item {
    /// 0-based.
    pub line: usize,
    pub id: String,
    pub key: String,
    pub has_needs: bool,
}

pub struct Document {
    pub path: String,
    pub lines: Vec<String>,
    /// Per line: inside a code fence or an HTML comment.
    pub hidden: Vec<bool>,
    pub items: Vec<Item>,
    /// 0-based lines that hand the needs of one item to another.
    pub forwards: Vec<usize>,
}

/// Every document that flashtrace would read below `root`.
pub fn read_all(root: &Path) -> Result<Vec<Document>> {
    let files = markdown_files(root)?;
    files
        .iter()
        .map(|path| Document::read(root, path))
        .collect()
}

/// The files flashtrace reads as specifications, in its order.
fn markdown_files(root: &Path) -> Result<Vec<PathBuf>> {
    let files = flashtrace::files::collect_files(&[root.to_string_lossy().into_owned()])
        .map_err(|error| Error::usage(error.to_string()))?;
    Ok(files
        .into_iter()
        .filter(|file| {
            let extension = flashtrace::paths::extension_of(file);
            flashtrace::parse_spec::SPEC_EXT.contains(&extension.as_str())
        })
        .map(PathBuf::from)
        .collect())
}

impl Document {
    fn read(root: &Path, path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(Error::io("read", path))?;
        Ok(Self::parse(
            relative(root, path),
            &String::from_utf8_lossy(&bytes),
        ))
    }

    pub fn parse(path: String, text: &str) -> Self {
        // flashtrace drops a byte order mark as well
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut forwards = Vec::new();
        let items =
            flashtrace::parse_markdown::parse_markdown(&path, text, &mut vec![], &mut forwards);
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        Self {
            path,
            hidden: hidden_lines(&lines),
            lines,
            items: items
                .into_iter()
                .map(|item| Item {
                    line: item.location.line - 1,
                    id: item.id,
                    key: item.key,
                    has_needs: !item.needs.is_empty(),
                })
                .collect(),
            forwards: forwards.iter().map(|f| f.location.line - 1).collect(),
        }
    }

    /// The feature directory name when this file is inside `specs/<feature>/`.
    pub fn feature_dir(&self) -> Option<&str> {
        let (dir, _) = self.path.strip_prefix("specs/")?.split_once('/')?;
        Some(dir)
    }

    pub fn is_feature_spec(&self) -> bool {
        self.feature_dir().is_some() && self.path.ends_with("/spec.md")
    }

    /// Whether it is about the project itself, such as a decision.
    pub fn is_memory(&self) -> bool {
        Path::new(&self.path).starts_with(crate::memory::DIR)
    }

    pub fn is_tool_file(&self) -> bool {
        self.path
            .split('/')
            .next()
            .is_some_and(|dir| TOOL_DIRS.contains(&dir))
    }
}
