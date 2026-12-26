//! What was parsed, for a test that counts it. Nothing is kept unless somebody
//! watches.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// A parser and what it read.
pub type Parsed = (&'static str, PathBuf);

thread_local! {
    static SEEN: RefCell<Option<Vec<Parsed>>> = const { RefCell::new(None) };
}

/// The result of `run`, and everything that this thread parsed for it.
pub fn watch<T>(run: impl FnOnce() -> T) -> (T, Vec<Parsed>) {
    SEEN.set(Some(Vec::new()));
    let result = run();
    (result, SEEN.take().unwrap_or_default())
}

pub(crate) fn parsed(parser: &'static str, what: &Path) {
    SEEN.with_borrow_mut(|seen| {
        if let Some(seen) = seen {
            seen.push((parser, what.to_path_buf()));
        }
    });
}
