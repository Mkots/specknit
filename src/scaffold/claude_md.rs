//! The block in `CLAUDE.md` that tells Claude Code about specknit.
//!
//! The file belongs to the user. Only what is between the two markers is
//! written, and only when the markers leave no doubt.

use std::ops::Range;

use super::manifest::{Decision, Manifest, hash};

pub const CLAUDE_MD: &str = "CLAUDE.md";

// [impl:claude-md/fr-004#2]
/// The block with its markers and a newline at the end.
const BLOCK: &str = include_str!("../../assets/claude-md.md");
/// Claude Code drops these comments before the model reads the file.
const BEGIN: &str = "<!-- specknit:begin -->";
const END: &str = "<!-- specknit:end -->";
/// What makes a line a marker, or an attempt at one.
const BEGIN_NAME: &[u8] = b"specknit:begin";
const END_NAME: &[u8] = b"specknit:end";

/// What to do with the file.
pub struct Integration {
    pub decision: Decision,
    /// The file with the current block. `None` if there is no safe place.
    pub content: Option<Vec<u8>>,
    /// The hash of the current block.
    pub hash: String,
    pub warning: Option<String>,
    /// The user edited the block that is replaced.
    pub is_edited: bool,
}

// [impl:claude-md/fr-002#1]
/// Decide about `CLAUDE.md` with the content `found`.
pub fn integrate(found: Option<&[u8]>, manifest: &Manifest, force: bool) -> Integration {
    let block = BLOCK.trim_end();
    let shipped = hash(block.as_bytes());
    let text = found.unwrap_or_default();
    let integration = |decision, content| Integration {
        decision,
        content,
        hash: shipped.clone(),
        warning: None,
        is_edited: false,
    };
    // [impl:claude-md/fr-003#1]
    let place = match find(text) {
        Place::Nowhere => return integration(Decision::Write, Some(append(text, block))),
        Place::Unclear(reason) => {
            let warning = format!(
                "{CLAUDE_MD} was left as it is: {reason}. Repair it by hand, then run the command again"
            );
            return Integration {
                warning: Some(warning),
                ..integration(Decision::Keep, None)
            };
        }
        Place::Block(place) => place,
    };
    let old = &text[place.clone()];
    let old_hash = hash(old);
    let new = with_line_ends_of(old, block);
    let content = [&text[..place.start], &new, &text[place.end..]].concat();
    let is_known = manifest.claude_md.as_ref() == Some(&old_hash);
    if old_hash == shipped {
        integration(Decision::Unchanged, Some(content))
    } else if is_known || force {
        Integration {
            is_edited: !is_known,
            ..integration(Decision::Write, Some(content))
        }
    } else {
        let warning = format!(
            "the specknit block in {CLAUDE_MD} was edited and stays as it is; --force replaces it"
        );
        Integration {
            warning: Some(warning),
            ..integration(Decision::Keep, Some(content))
        }
    }
}

enum Place {
    Nowhere,
    /// From the first marker to the last, without the newline after it.
    Block(Range<usize>),
    Unclear(&'static str),
}

fn find(text: &[u8]) -> Place {
    if text.contains(&0) {
        return Place::Unclear("it is not a text in UTF-8");
    }
    let mut start = 0;
    let mut begins = Vec::new();
    let mut ends = Vec::new();
    for line in text.split_inclusive(|&byte| byte == b'\n') {
        let content = line.strip_suffix(b"\n").unwrap_or(line);
        let content = content.strip_suffix(b"\r").unwrap_or(content);
        let place = start..start + content.len();
        for (name, marker, found) in [(BEGIN_NAME, BEGIN, &mut begins), (END_NAME, END, &mut ends)]
        {
            if content.windows(name.len()).any(|part| part == name) {
                found.push((place.clone(), content == marker.as_bytes()));
            }
        }
        start += line.len();
    }
    match (&begins[..], &ends[..]) {
        ([], []) => Place::Nowhere,
        ([(begin, true)], [(end, true)]) if begin.end < end.start => {
            Place::Block(begin.start..end.end)
        }
        _ => {
            Place::Unclear("its specknit:begin and specknit:end markers are not exactly one block")
        }
    }
}

/// `text` with the block at the end, after an empty line.
fn append(text: &[u8], block: &str) -> Vec<u8> {
    let end: &[u8] = if has_windows_line_ends(text) {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut content = text.to_vec();
    if !text.is_empty() {
        if !text.ends_with(b"\n") {
            content.extend(end);
        }
        content.extend(end);
    }
    content.extend(with_line_ends_of(text, block));
    content.extend(end);
    content
}

fn with_line_ends_of(text: &[u8], block: &str) -> Vec<u8> {
    if has_windows_line_ends(text) {
        block.replace('\n', "\r\n").into_bytes()
    } else {
        block.as_bytes().to_vec()
    }
}

fn has_windows_line_ends(text: &[u8]) -> bool {
    text.windows(2).any(|pair| pair == b"\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_has_the_markers_that_are_looked_for() {
        assert!(
            matches!(find(BLOCK.as_bytes()), Place::Block(place) if place.start == 0
            && place.end == BLOCK.trim_end().len())
        );
    }
}
