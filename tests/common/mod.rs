//! Helpers for tests that drive the binary. Use with `mod common;`.
#![allow(dead_code)]

use std::path::Path;
use std::process::{Command, Output};

/// Run `specknit` in `dir`.
pub fn specknit(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_specknit"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("specknit runs")
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8")
}

pub fn code(output: &Output) -> i32 {
    output.status.code().expect("the process exited")
}

/// The IDs of every item flashtrace finds in Markdown files below `dir`.
pub fn items(dir: &Path) -> Vec<String> {
    let files = flashtrace::files::collect_files(&[dir.to_string_lossy().into_owned()])
        .expect("the directory exists");
    let mut ids = Vec::new();
    for file in files.iter().filter(|file| file.ends_with(".md")) {
        let text = std::fs::read_to_string(file).expect("the file is UTF-8");
        let items = flashtrace::parse_markdown::parse_markdown(
            file,
            &text,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        ids.extend(items.into_iter().map(|item| item.id));
    }
    ids
}
