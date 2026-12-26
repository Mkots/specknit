//! The source files of a project as the parsers read them, each parsed at most
//! once.
//!
//! The adapters of the test runners look for tests in them, `inputs` for what
//! a test relies on, and the evidence of a run for functions. All of them ask
//! [`Sources`], which has one [`SourceFile`] for each file. What a file means is
//! up to them.

pub mod javascript;
pub mod observe;
mod rust;

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use sha2::{Digest, Sha256};

use javascript::Script;
pub use rust::{RustFile, not_parsed, without_mark};

// [impl:snapshot/fr-002#1]
/// The files that were asked for so far. Someone who writes a file needs a new
/// one afterwards.
#[derive(Default)]
pub struct Sources {
    files: RefCell<HashMap<PathBuf, Rc<SourceFile>>>,
    /// The same by name and text: both sides of a comparison have most files
    /// in common.
    known: RefCell<Known>,
}

/// Files by their name and text.
type Known = HashMap<(OsString, Rc<str>), Rc<SourceFile>>;

/// A file, which is parsed when somebody asks for it.
pub struct SourceFile {
    path: PathBuf,
    text: io::Result<Rc<str>>,
    script: OnceCell<Result<Script, String>>,
    rust: OnceCell<syn::Result<RustFile>>,
}

impl Sources {
    /// The file at an absolute path.
    pub fn file(&self, path: &Path) -> Rc<SourceFile> {
        if let Some(file) = self.files.borrow().get(path) {
            return file.clone();
        }
        let file = self.read(path);
        let mut files = self.files.borrow_mut();
        files.insert(path.to_path_buf(), file.clone());
        file
    }

    fn read(&self, path: &Path) -> Rc<SourceFile> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => Rc::<str>::from(text),
            Err(error) => return Rc::new(SourceFile::new(path, Err(error))),
        };
        let name = path.file_name().unwrap_or_default().to_os_string();
        let mut known = self.known.borrow_mut();
        let file = known
            .entry((name, text.clone()))
            .or_insert_with(|| Rc::new(SourceFile::new(path, Ok(text))));
        file.clone()
    }
}

impl SourceFile {
    pub(crate) fn new(path: &Path, text: io::Result<Rc<str>>) -> Self {
        Self {
            path: path.to_path_buf(),
            text,
            script: OnceCell::new(),
            rust: OnceCell::new(),
        }
    }

    pub fn text(&self) -> Result<&str, &io::Error> {
        self.text.as_deref()
    }

    /// The file as JavaScript or TypeScript, or the reason why it is not.
    pub fn script(&self) -> Result<&Script, &str> {
        let script = self.script.get_or_init(|| {
            let text = self.text.as_ref().map_err(ToString::to_string)?;
            observe::parsed("javascript", &self.path);
            Script::parse(&self.path, text)
        });
        script.as_ref().map_err(String::as_str)
    }

    /// The file as Rust. A file without a text is empty.
    pub fn rust(&self) -> Result<&RustFile, &syn::Error> {
        let rust = self.rust.get_or_init(|| {
            observe::parsed("rust", &self.path);
            RustFile::parse(self.text().unwrap_or_default())
        });
        rust.as_ref()
    }
}

/// No part contains the character that separates them.
pub fn fingerprint<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    named(hasher)
}

/// A finished hash with its kind.
pub fn named(hasher: Sha256) -> String {
    let hash = hasher.finalize();
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hash}")
}
