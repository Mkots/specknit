//! A Rust file and its syntax tree.

use std::ops::Range;

/// The syntax tree, and where it is in the text of the file.
pub struct RustFile {
    pub tree: syn::File,
    /// Bytes at the start that the tree does not have: the mark of the
    /// encoding and a line with `#!`.
    skipped: usize,
}

impl RustFile {
    pub fn parse(text: &str) -> syn::Result<Self> {
        let marked = text.len() - without_mark(text).len();
        let tree = syn::parse_file(text)?;
        let line = tree.shebang.as_ref().map_or(0, String::len);
        Ok(Self {
            tree,
            skipped: marked + line,
        })
    }

    /// The bytes of the file that a place in the tree stands for.
    pub fn place(&self, bytes: &Range<usize>) -> Range<usize> {
        bytes.start + self.skipped..bytes.end + self.skipped
    }
}

/// The text without the mark of its encoding.
pub fn without_mark(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Why a file has no tree, for a message.
pub fn not_parsed(error: &syn::Error) -> String {
    let line = error.span().start().line;
    format!("the file cannot be parsed: {error} (line {line})")
}
