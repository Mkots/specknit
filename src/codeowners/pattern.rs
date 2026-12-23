//! What the patterns of both dialects have in common.

use regex::Regex;

/// The pattern and the rest of a line. Whitespace after a backslash belongs to
/// the pattern.
pub fn split_pattern(line: &str) -> (&str, &str) {
    let mut previous = ' ';
    for (at, c) in line.char_indices() {
        if c.is_whitespace() && previous != '\\' {
            return (&line[..at], line[at..].trim_start());
        }
        previous = c;
    }
    (line, "")
}

pub fn literal(c: char) -> String {
    regex::escape(c.encode_utf8(&mut [0; 4]))
}

pub fn compile(regex: &str) -> Result<Regex, String> {
    Regex::new(&format!("^(?s:{regex})$")).map_err(|_| "the pattern is too long".to_string())
}
