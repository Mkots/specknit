//! Values from a repository as Markdown that they cannot break.

/// Parts of one entry, such as the tests behind a tag.
const MAX_PARTS: usize = 3;
/// Characters of one value in the run summary.
const MAX_CHARS: usize = 300;

/// The parts of one entry, already Markdown, as an enumeration of limited
/// length.
pub fn enumerate(mut parts: Vec<String>) -> String {
    let omitted = parts.len().saturating_sub(MAX_PARTS);
    parts.truncate(MAX_PARTS);
    if omitted > 0 {
        parts.push(format!("{omitted} more"));
    }
    parts.join("; ")
}

/// One line of limited length without control characters.
fn single_line(value: &str) -> String {
    let mut chars = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .peekable();
    let mut line: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.peek().is_some() {
        line.push('…');
    }
    line
}

// [impl:reports/fr-003#1]
/// An ID, a path or a name as a Markdown code span, in which nothing but the
/// closing fence has a meaning.
pub fn code(value: &str) -> String {
    let value = single_line(value);
    let longest = value.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    // Markdown removes one space on each side again
    let pad = if longest > 0 { " " } else { "" };
    format!("{fence}{pad}{value}{pad}{fence}")
}

/// A place in a file as a Markdown code span. The line survives the cut.
pub fn place(file: &str, line: Option<usize>) -> String {
    let line = line.map_or(String::new(), |line| format!(":{line}"));
    code(&match file.char_indices().nth(MAX_CHARS - 20) {
        Some((end, _)) => format!("{}…{line}", &file[..end]),
        None => format!("{file}{line}"),
    })
}

/// A sentence as Markdown that shows it literally.
pub fn prose(value: &str) -> String {
    let mut text = String::new();
    for c in single_line(value).trim().chars() {
        if "\\`*_~[]<>&|$#!".contains(c) {
            text.push('\\');
        }
        text.push(c);
    }
    text
}
