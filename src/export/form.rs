//! What a document may consist of, whatever it is about.

use std::sync::LazyLock;

use regex::Regex;

use super::{Document, Finding};
use crate::documents::hidden_lines;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

/// Whether a character changes or hides text without being seen.
pub fn is_invisible(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t'))
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

/// Languages of code blocks that hold code. Others, such as JSON, are data in
/// a contract.
const CODE: &[&str] = &[
    "astro",
    "bash",
    "c",
    "c#",
    "c++",
    "clj",
    "clojure",
    "cpp",
    "cs",
    "csharp",
    "css",
    "dart",
    "diff",
    "docker",
    "dockerfile",
    "elixir",
    "erlang",
    "ex",
    "fs",
    "fsharp",
    "gherkin",
    "go",
    "golang",
    "graphql",
    "groovy",
    "haskell",
    "hcl",
    "hs",
    "html",
    "java",
    "javascript",
    "js",
    "jsx",
    "kotlin",
    "kt",
    "less",
    "lua",
    "make",
    "makefile",
    "objc",
    "perl",
    "php",
    "powershell",
    "ps1",
    "pseudo",
    "pseudocode",
    "py",
    "python",
    "r",
    "rb",
    "rs",
    "ruby",
    "rust",
    "sass",
    "scala",
    "scss",
    "sh",
    "shell",
    "sql",
    "svelte",
    "swift",
    "terraform",
    "toml",
    "ts",
    "tsx",
    "typescript",
    "vb",
    "vue",
    "zig",
    "zsh",
];

/// Findings, and what a person should look at.
#[derive(Debug, Default)]
pub struct Looked {
    pub findings: Vec<Finding>,
    pub hints: Vec<Finding>,
}

pub fn look(document: &Document) -> Looked {
    let mut looked = Looked::default();
    let lines: Vec<String> = document.text.lines().map(str::to_string).collect();
    let hidden = hidden_lines(&lines);
    let finding = |line: usize, message: String| Finding {
        file: document.path.clone(),
        line: Some(line + 1),
        message,
    };
    if lines.first().is_some_and(|line| line.trim_end() == "---") {
        looked
            .findings
            .push(finding(0, "it starts with metadata".to_string()));
    }
    let mut fence: Option<String> = None;
    for (index, line) in lines.iter().enumerate() {
        only_text(line, hidden[index], &mut fence, |message| {
            looked.findings.push(finding(index, message));
        });
        for (is_certain, text) in predecessor(line) {
            let message = match is_certain {
                true => format!("\"{text}\" refers to another application"),
                false => format!("\"{text}\" can refer to another application or to a change"),
            };
            let list = match is_certain {
                true => &mut looked.findings,
                false => &mut looked.hints,
            };
            list.push(finding(index, message));
        }
        static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
            regex(r#"(?i)\b(?:https?|ftp)://[^\s<>()"'`]+|\bmailto:[^\s<>()"'`]+"#)
        });
        for address in ADDRESS.find_iter(line) {
            let message = format!("{} is outside of the handoff", address.as_str());
            looked.hints.push(finding(index, message));
        }
        if let Some(kind) = &fence
            && line.trim_start().starts_with(['`', '~'])
            && !CODE.contains(&kind.as_str())
        {
            let kind = if kind.is_empty() {
                "without a language"
            } else {
                kind
            };
            let message = format!("a block {kind}: it must be no code");
            looked.hints.push(finding(index, message));
        }
    }
    looked
}

// [impl:export/fr-006#1]
/// Anything but text that everybody sees. `fence` is the language of the open
/// code block.
fn only_text(line: &str, hidden: bool, fence: &mut Option<String>, mut refuse: impl FnMut(String)) {
    static IMAGE: LazyLock<Regex> = LazyLock::new(|| regex(r"!\[[^\]]*\][(\[]"));
    static HTML: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?i)<(?:a|img|script|style|iframe|object|embed|link|meta|svg|video|audio|source|form|input|base)(?:\s[^>]*)?/?>",
        )
    });
    static ENTITY: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)&#x?[0-9a-f]+;"));
    static LOCAL: LazyLock<Regex> = LazyLock::new(|| {
        regex(r#"(?i)\]\(\s*<?(?:/|file:|data:|javascript:|vbscript:)|\b(?:file|data):[/a-z]+/"#)
    });

    if let Some(c) = line.chars().find(|c| is_invisible(*c)) {
        refuse(format!(
            "it has the invisible character U+{:04X}",
            u32::from(c)
        ));
    }
    let start = line.trim_start();
    let marker = start.starts_with("```") || start.starts_with("~~~");
    if hidden && marker {
        // The end of a block has no language.
        if fence.take().is_none() {
            let info = start.trim_start_matches(['`', '~']).trim();
            let language = info.split([' ', ',', '{', ':']).next().unwrap_or_default();
            let language = language.to_lowercase();
            if CODE.contains(&language.as_str()) {
                refuse(format!(
                    "a block of {language}: code is not part of a handoff"
                ));
            }
            *fence = Some(language);
        }
        return;
    }
    if fence.is_some() {
        return;
    }
    let text = without_code(line);
    if text.contains("<!--") {
        refuse("a comment is hidden from the reader; remove it, or write it as text".to_string());
    }
    if IMAGE.is_match(&text) {
        refuse("an image is not part of a handoff".to_string());
    }
    if let Some(tag) = HTML.find(&text) {
        refuse(format!(
            "{} is HTML; write a Markdown link or text",
            tag.as_str()
        ));
    }
    if let Some(entity) = ENTITY.find(&text) {
        refuse(format!(
            "write the character itself instead of {}",
            entity.as_str()
        ));
    }
    if LOCAL.is_match(&text) {
        refuse("the link leads to a place on another computer".to_string());
    }
}

/// The line without inline code.
fn without_code(line: &str) -> String {
    static CODE: LazyLock<Regex> = LazyLock::new(|| regex(r"`[^`]*`"));
    CODE.replace_all(line, "").into_owned()
}

// [impl:export/fr-005#1]
/// Words about an earlier application, and whether they can mean nothing else.
fn predecessor(line: &str) -> Vec<(bool, String)> {
    static CERTAIN: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?ix)\b(?:old|original|legacy|former|previous|studied|source|existing)\s+
              (?:site|website|web\s*site|web\s*app|app|web\s*application|codebase|frontend|backend)\b
            | \b(?:old|legacy|studied|source)\s+application\b
            | \b(?:same|exactly|just|unchanged)\s+(?:as|like)\s+(?:before|today|it\s+(?:was|did))\b
            | \bas\s+(?:it\s+)?(?:was\s+)?before\s+the\s+(?:rewrite|migration|redesign)\b
            | \b(?:before|after|during)\s+the\s+(?:rewrite|migration|redesign|relaunch)\b",
        )
    });
    static POSSIBLE: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?ix)\b(?:legacy|previously|formerly|originally|no\s+longer|used\s+to|any\s*more|anymore|still|unchanged
              |baseline|migrat\w+|rewrit\w+|rewrote|redesign\w*|replac(?:es|ed)\s+the|instead\s+of\s+the
              |raised\s+from|lowered\s+from|changed\s+from|increased\s+from|as\s+before
              |(?:old|original|former|previous|existing|current)\s+(?:application|system|version|product|implementation|platform|behaviou?r))\b",
        )
    });
    let certain: Vec<_> = CERTAIN.find_iter(line).collect();
    let possible = POSSIBLE.find_iter(line);
    let possible = possible.filter(|m| !certain.iter().any(|c| c.range().contains(&m.start())));
    let possible = possible.map(|m| (false, m.as_str().to_string()));
    let certain = certain.iter().map(|m| (true, m.as_str().to_string()));
    certain.chain(possible).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look_at(text: &str) -> Looked {
        look(&Document {
            path: "a.md".to_string(),
            source: "a.md".to_string(),
            text: text.to_string(),
        })
    }

    #[test]
    fn anything_but_visible_text_is_refused() {
        for text in [
            "a <!-- b -->",
            "<!--\nb\n-->",
            "![a](b.png)",
            "![a][b]",
            "<img src=\"b.png\">",
            "<a href=\"b\">c</a>",
            "&#65;",
            "[a](/etc/x)",
            "[a](file:///x)",
            "a\u{200b}b",
            "---\ntitle: a\n---",
            "```ts\nlet a;\n```",
            "~~~pseudocode\nif a\n~~~",
            "1. Run\n   ```sh\n   ls\n   ```",
        ] {
            assert!(!look_at(text).findings.is_empty(), "{text}");
        }
        for text in [
            "# A\n\nUse `<!--` and `<img>`.",
            "```json\n{\"a\": \"<img src=1>\"}\n```",
            "a < b",
        ] {
            let found = look_at(text).findings;
            assert!(found.is_empty(), "{text}: {found:?}");
        }
    }

    #[test]
    fn a_predecessor_is_named_or_only_possible() {
        for text in [
            "Same as the old site.",
            "like the existing web application",
            "same as before",
        ] {
            assert!(!look_at(text).findings.is_empty(), "{text}");
        }
        for text in [
            "The link is no longer valid after an hour.",
            "Fields that were previously saved",
        ] {
            let looked = look_at(text);
            assert!(looked.findings.is_empty(), "{text}");
            assert_eq!(looked.hints.len(), 1, "{text}");
        }
        let looked = look_at("Passwords must contain at least 12 characters.");
        assert!(looked.findings.is_empty() && looked.hints.is_empty());
    }

    #[test]
    fn blocks_of_data_and_addresses_are_for_the_review() {
        let looked = look_at("```json\n{}\n```\nSee https://example.com/a.\n");
        assert_eq!(looked.hints.len(), 2, "{:?}", looked.hints);
    }
}
