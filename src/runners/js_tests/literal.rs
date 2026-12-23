//! The values of JavaScript strings.

/// The value of a JavaScript string by what is between its quotes.
pub fn unescape(raw: &str) -> String {
    // escapes can give the halves of a character
    let mut units = Vec::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            chars.next_if_eq(&'\n');
            push(&mut units, '\n');
            continue;
        }
        if c != '\\' {
            push(&mut units, c);
            continue;
        }
        let Some(escaped) = chars.next() else { break };
        let digits = match escaped {
            'x' => 2,
            'u' => 4,
            _ => 0,
        };
        if digits > 0 {
            let code: String = if chars.next_if_eq(&'{').is_some() {
                chars.by_ref().take_while(|c| *c != '}').collect()
            } else {
                chars.by_ref().take(digits).collect()
            };
            let code = u32::from_str_radix(&code, 16).unwrap_or(0xfffd);
            match (u16::try_from(code), char::from_u32(code)) {
                (Ok(unit), _) => units.push(unit),
                (_, Some(c)) => push(&mut units, c),
                _ => units.push(0xfffd),
            }
            continue;
        }
        match escaped {
            'n' => push(&mut units, '\n'),
            'r' => push(&mut units, '\r'),
            't' => push(&mut units, '\t'),
            'b' => push(&mut units, '\u{8}'),
            'f' => push(&mut units, '\u{c}'),
            'v' => push(&mut units, '\u{b}'),
            '0' => push(&mut units, '\0'),
            // a line that goes on
            '\n' | '\u{2028}' | '\u{2029}' => {}
            '\r' => {
                chars.next_if_eq(&'\n');
            }
            other => push(&mut units, other),
        }
    }
    String::from_utf16_lossy(&units)
}

fn push(units: &mut Vec<u16>, c: char) {
    units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_what_javascript_makes_of_them() {
        for (raw, value) in [
            ("a", "a"),
            (r"\'a\' \\ \n", "'a' \\ \n"),
            (r"\x41\u0042\u{43}", "ABC"),
            (r"\ud83e\udd80 \u{1F980}", "🦀 🦀"),
            ("a\\\nb", "ab"),
            ("a\r\nb", "a\nb"),
        ] {
            assert_eq!(unescape(raw), value, "{raw}");
        }
    }
}
