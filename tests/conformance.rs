//! `specknit trace` prints what the official flashtrace binary prints.
//! See tests/fixtures/conformance/README.md.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{code, specknit, stderr, stdout};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/conformance")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Every case, copied out of the repository so that its ignore rules do not
/// apply to it.
fn cases() -> Vec<(String, tempfile::TempDir)> {
    let mut cases: Vec<_> = std::fs::read_dir(fixtures().join("cases"))
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let dir = tempfile::tempdir().unwrap();
            copy_dir(&path, dir.path());
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            (name, dir)
        })
        .collect();
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    cases
}

fn exit_code_of(json: &str) -> i32 {
    let report: serde_json::Value = serde_json::from_str(json).unwrap();
    if report["ok"].as_bool().unwrap() {
        0
    } else {
        1
    }
}

// [test:core/fr-001#1]
#[test]
fn trace_prints_what_flashtrace_prints() {
    let official = std::env::var("FLASHTRACE_BIN").ok();
    let update = std::env::var_os("UPDATE_EXPECTED").is_some();
    let cases = cases();
    assert!(!cases.is_empty());
    for (name, dir) in &cases {
        let mut codes = Vec::new();
        for (flag, extension) in [("--json", "json"), ("-v", "txt")] {
            let expected_file = fixtures().join(format!("expected/{name}.{extension}"));
            let ours = specknit(dir.path(), &["trace", flag]);
            assert_eq!(stderr(&ours), "", "{name} {flag}");
            codes.push(code(&ours));
            if let Some(bin) = &official {
                let theirs: Output = Command::new(bin)
                    .arg(flag)
                    .current_dir(dir.path())
                    .output()
                    .expect("FLASHTRACE_BIN runs");
                if update {
                    std::fs::write(&expected_file, &theirs.stdout).unwrap();
                }
                assert_eq!(stdout(&ours), stdout(&theirs), "{name} {flag}");
                assert_eq!(code(&ours), code(&theirs), "{name} {flag}");
            }
            let expected = std::fs::read_to_string(&expected_file)
                .unwrap_or_else(|error| panic!("{}: {error}", expected_file.display()));
            // the text report spells paths natively
            let ours = match extension {
                "txt" if cfg!(windows) => stdout(&ours).replace('\\', "/"),
                _ => stdout(&ours),
            };
            assert_eq!(ours, expected, "{name} {flag}");
        }
        let json = std::fs::read_to_string(fixtures().join(format!("expected/{name}.json")));
        let expected_code = exit_code_of(&json.unwrap());
        assert_eq!(codes, [expected_code, expected_code], "{name}");
    }
}

// [test:core/fr-002#1]
#[test]
fn trace_covers_the_whole_project_from_a_subdirectory() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixtures().join("cases/clean"), dir.path());
    std::fs::create_dir(dir.path().join(".specify")).unwrap();
    let output = specknit(&dir.path().join("src"), &["trace", "--json"]);
    assert_eq!(code(&output), 0);
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["summary"]["items"], 3);
}
