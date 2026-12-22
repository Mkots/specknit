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
