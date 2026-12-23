//! Files that specknit writes and has to recognize later.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// How every HTML report starts, see [`is_html_report`].
const HTML_START: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
    <meta name=\"generator\" content=\"specknit\">\n";

// [impl:reports/fr-010#1]
/// Whether specknit wrote this file with `--html-report`. flashtrace reads
/// HTML files, but a report is not a source.
pub fn is_html_report(path: &Path) -> bool {
    let mut start = [0; HTML_START.len()];
    path.extension()
        .is_some_and(|ext| ext == "html" || ext == "htm")
        && File::open(path)
            .and_then(|mut file| file.read_exact(&mut start))
            .is_ok()
        && start == *HTML_START.as_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_html_report_is_recognized_by_its_first_lines() {
        let base = include_str!("../assets/reports/base.html");
        assert!(base.starts_with(HTML_START));

        let dir = tempfile::tempdir().unwrap();
        for (name, text, expected) in [
            ("report.html", base, true),
            ("report.htm", base, true),
            ("report.md", base, false),
            ("page.html", "<!doctype html>\n<html lang=\"en\">\n", false),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            assert_eq!(is_html_report(&path), expected, "{name}");
        }
        assert!(!is_html_report(&dir.path().join("missing.html")));
    }
}
