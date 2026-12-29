//! Helpers for tests that drive the binary. Use with `mod common;`.
#![allow(dead_code)]

pub mod adapter;
pub mod evidence;
pub mod example;
pub mod integration;
pub mod measure;
pub mod nextest;
pub mod report;
pub mod review;
pub mod rewrite;
pub mod scale;
pub mod shop;
pub mod team;
pub mod terminal;
pub mod workspace;

use std::fmt;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::TempDir;

/// A temporary directory of its own for one test, removed when dropped.
pub struct Sandbox {
    /// Without links in its path, as `specknit` prints it: on macOS, the
    /// directory for temporary files is behind one.
    path: PathBuf,
    _dir: TempDir,
}

impl Sandbox {
    /// An empty directory, not a specknit project yet.
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory can be created");
        let path = dir.path().canonicalize().expect("the directory exists");
        Self { path, _dir: dir }
    }

    /// A project set up by the real `specknit init`.
    #[track_caller]
    pub fn initialized() -> Self {
        let sandbox = Self::new();
        sandbox.run(&["init"]).assert_code(0);
        sandbox
    }

    /// A copy of a directory of this repository, whose ignore rules do not
    /// apply to it.
    pub fn copy_of(directory: impl AsRef<Path>) -> Self {
        let sandbox = Self::new();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(directory);
        let mut directories = vec![source.clone()];
        while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(&directory).expect("the directory exists") {
                let path = entry.expect("the directory is readable").path();
                if path.is_dir() {
                    directories.push(path);
                    continue;
                }
                let name = path.strip_prefix(&source).expect("it is in the directory");
                sandbox.write(name, std::fs::read(&path).expect("the file is readable"));
            }
        }
        sandbox
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    // No closures around `panic!` below: `track_caller` does not reach into
    // them, and a failure would point here instead of at the test.

    /// Write a file and create the directories above it.
    #[track_caller]
    pub fn write(&self, relative_path: impl AsRef<Path>, contents: impl AsRef<[u8]>) {
        let path = self.resolve(relative_path.as_ref());
        let parent = path.parent().expect("a file has a parent directory");
        if let Err(error) = std::fs::create_dir_all(parent) {
            panic!("cannot create {}: {error}", parent.display());
        }
        if let Err(error) = std::fs::write(&path, contents) {
            panic!("cannot write {}: {error}", path.display());
        }
    }

    /// Run `specknit` in the sandbox directory.
    #[track_caller]
    pub fn run(&self, args: &[&str]) -> CliResult {
        self.run_in("", args)
    }

    /// Run `specknit` in an existing directory of the sandbox.
    #[track_caller]
    pub fn run_in(&self, subdir: impl AsRef<Path>, args: &[&str]) -> CliResult {
        let dir = self.resolve(subdir.as_ref());
        CliResult::of(env!("CARGO_BIN_EXE_specknit"), args, dir, &[])
    }

    /// Run `specknit` in the sandbox directory with environment variables.
    #[track_caller]
    pub fn run_with_env(&self, args: &[&str], env: &[(&str, &str)]) -> CliResult {
        self.run_in_with_env("", args, env)
    }

    /// Run `specknit` in an existing directory of the sandbox with environment
    /// variables.
    #[track_caller]
    pub fn run_in_with_env(
        &self,
        subdir: impl AsRef<Path>,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> CliResult {
        let dir = self.resolve(subdir.as_ref());
        CliResult::of(env!("CARGO_BIN_EXE_specknit"), args, dir, env)
    }

    /// Read a text file.
    #[track_caller]
    pub fn read(&self, relative_path: impl AsRef<Path>) -> String {
        let path = self.resolve(relative_path.as_ref());
        match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => panic!("cannot read {}: {error}", path.display()),
        }
    }

    /// Run another program, such as git, in the sandbox directory.
    #[track_caller]
    pub fn run_program(&self, program: &str, args: &[&str]) -> CliResult {
        CliResult::of(program, args, self.path().to_path_buf(), &[])
    }

    /// Run `specknit` on a terminal where somebody types this answer. What the
    /// terminal shows is in `stdout`.
    #[track_caller]
    pub fn run_with_terminal(&self, args: &[&str], answer: &str) -> CliResult {
        let program = env!("CARGO_BIN_EXE_specknit");
        CliResult::from(program, args, self.path().to_path_buf(), &[], |command| {
            terminal::with(command, answer)
        })
    }

    /// Run `specknit` as an agent does, with nobody who could answer.
    #[track_caller]
    pub fn run_without_terminal(&self, args: &[&str]) -> CliResult {
        let program = env!("CARGO_BIN_EXE_specknit");
        let dir = self.path().to_path_buf();
        CliResult::from(program, args, dir, &[], terminal::without)
    }

    /// Run `specknit` in the sandbox directory with this standard input.
    #[track_caller]
    pub fn run_with_input(&self, args: &[&str], input: &str) -> CliResult {
        let program = env!("CARGO_BIN_EXE_specknit");
        self.run_program_with_input(program, args, input, &[])
    }

    /// Run another program with this standard input and environment variables.
    #[track_caller]
    pub fn run_program_with_input(
        &self,
        program: &str,
        args: &[&str],
        input: &str,
        env: &[(&str, &str)],
    ) -> CliResult {
        let dir = self.path().to_path_buf();
        CliResult::from(program, args, dir, env, |mut command| {
            let piped = [Stdio::piped(), Stdio::piped(), Stdio::piped()];
            let [stdin, stdout, stderr] = piped;
            let mut child = command.stdin(stdin).stdout(stdout).stderr(stderr).spawn()?;
            let mut stdin = child.stdin.take().expect("it is piped");
            // A program that does not read its input may be gone already.
            let _ = stdin.write_all(input.as_bytes());
            drop(stdin);
            child.wait_with_output()
        })
    }

    /// Joining an absolute path or `..` would leave the sandbox.
    #[track_caller]
    fn resolve(&self, relative_path: &Path) -> PathBuf {
        assert!(
            relative_path
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir)),
            "{} is not a path inside the sandbox",
            relative_path.display()
        );
        self.path().join(relative_path)
    }
}

/// A finished command, usually `specknit`. Its `Display` form has all that is needed to
/// understand a failure, so pass it to `assert!` as the message.
pub struct CliResult {
    program: String,
    args: Vec<String>,
    dir: PathBuf,
    output: Output,
}

impl CliResult {
    #[track_caller]
    fn of(program: &str, args: &[&str], dir: PathBuf, env: &[(&str, &str)]) -> Self {
        Self::from(program, args, dir, env, |mut command| command.output())
    }

    #[track_caller]
    fn from(
        program: &str,
        args: &[&str],
        dir: PathBuf,
        env: &[(&str, &str)],
        run: impl FnOnce(Command) -> std::io::Result<Output>,
    ) -> Self {
        assert!(dir.is_dir(), "{} is not a directory", dir.display());
        let mut command = Command::new(program);
        command.args(args).current_dir(&dir);
        // the tests may themselves run in GitHub Actions
        for name in ["GITHUB_STEP_SUMMARY", "GITHUB_OUTPUT"] {
            command.env_remove(name);
        }
        command.envs(env.iter().copied());
        let kind = if program == "git" {
            "git"
        } else if program == env!("CARGO_BIN_EXE_specknit") {
            "cli"
        } else {
            "other"
        };
        match timed(kind, || run(command)) {
            Ok(output) => Self {
                program: program.to_string(),
                args: args.iter().map(ToString::to_string).collect(),
                dir,
                output,
            },
            Err(error) => panic!("cannot run {program}: {error}"),
        }
    }

    /// The exit code, for comparing two commands. Use `assert_code` when the
    /// expected code is known.
    #[track_caller]
    pub fn code(&self) -> i32 {
        match self.output.status.code() {
            Some(code) => code,
            None => panic!("the process was killed\n{self}"),
        }
    }

    #[track_caller]
    pub fn assert_code(&self, expected: i32) -> &Self {
        assert!(
            self.output.status.code() == Some(expected),
            "expected exit code {expected}\n{self}"
        );
        self
    }

    #[track_caller]
    pub fn stdout(&self) -> &str {
        match std::str::from_utf8(&self.output.stdout) {
            Ok(value) => value,
            Err(error) => panic!("stdout is not UTF-8: {error}\n{self}"),
        }
    }

    #[track_caller]
    pub fn stderr(&self) -> &str {
        match std::str::from_utf8(&self.output.stderr) {
            Ok(value) => value,
            Err(error) => panic!("stderr is not UTF-8: {error}\n{self}"),
        }
    }

    /// Parse stdout, whatever the exit code is.
    #[track_caller]
    pub fn json(&self) -> Value {
        match serde_json::from_slice(&self.output.stdout) {
            Ok(value) => value,
            Err(error) => panic!("stdout is not JSON: {error}\n{self}"),
        }
    }
}

impl fmt::Display for CliResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "command: {} {:?}\ndirectory: {}\nstatus: {}\n--- stdout\n{}\n--- stderr\n{}",
            self.program,
            self.args,
            self.dir.display(),
            self.output.status,
            String::from_utf8_lossy(&self.output.stdout),
            String::from_utf8_lossy(&self.output.stderr),
        )
    }
}

/// Billing relies on permissions and these on authentication, in one of the
/// `dependency-` cases that are compared with flashtrace.
pub fn dependency_case(name: &str) -> Sandbox {
    Sandbox::copy_of(format!(
        "tests/fixtures/conformance/cases/dependency-{name}"
    ))
}

/// One field of each entry of a list.
#[track_caller]
pub fn field<'a>(list: &'a Value, name: &str) -> Vec<&'a str> {
    let entries = list.as_array().expect("it is a list").iter();
    entries
        .map(|entry| entry[name].as_str().expect("it is a text"))
        .collect()
}

/// A tag in code, which written out would be an item of this repository.
pub fn tag(id: &str) -> String {
    format!("// [{id}]\n")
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

/// Pretend that an older version of specknit installed `text` as this file.
#[track_caller]
pub fn outdated_file(project: &Sandbox, path: &str, text: &str) {
    const MANIFEST: &str = ".specify/specknit.json";
    let hash = |text: &str| specknit::testing::scaffold::hash(text.as_bytes());
    let manifest = project.read(MANIFEST);
    let current = hash(&project.read(path));
    assert!(manifest.contains(&current), "{path} is not installed");
    project.write(MANIFEST, manifest.replace(&current, &hash(text)));
    project.write(path, text);
}

/// Opt in for a focused nextest run with --success-output immediate.
fn timed<T>(kind: &str, work: impl FnOnce() -> T) -> T {
    if std::env::var_os("SPECKNIT_TEST_TIMINGS").is_none() {
        return work();
    }
    let start = std::time::Instant::now();
    let value = work();
    eprintln!("test timing {kind} {} us", start.elapsed().as_micros());
    value
}
