//! The npm packages, built from archives with stand-ins for the executables.
//! Needs Node.js and npm. Installing them is tested by `npm/smoke-test.mjs`.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use common::{CliResult, Sandbox};
use serde_json::{Value, json};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const X64: u32 = 0x0100_0007;
const ARM64: u32 = 0x0100_000c;

/// Run a script of `npm/` in the sandbox.
#[track_caller]
fn node(sandbox: &Sandbox, script: &str, args: &[&str]) -> CliResult {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("npm")
        .join(script);
    let mut all = vec![script.to_str().expect("the path is UTF-8")];
    all.extend(args);
    sandbox.run_program("node", &all)
}

/// Pack an executable like `scripts/package.sh` does.
#[track_caller]
fn archive(sandbox: &Sandbox, target: &str, executable: &[u8]) {
    let name = format!("specknit-v{VERSION}-{target}");
    sandbox.write(format!("{name}/specknit"), executable);
    sandbox.write("dist/.keep", "");
    let file = format!("dist/{name}.tar.gz");
    sandbox
        .run_program("tar", &["-czf", &file, &name])
        .assert_code(0);
}

/// The start of an executable for macOS, with all that the check reads.
fn mach_o(cpu: u32, macos: u32, signed: bool) -> Vec<u8> {
    let mut words = vec![0xfeed_facf, cpu, 0, 2, 1 + u32::from(signed), 0, 0, 0];
    words.extend([0x32, 24, 1, macos << 16, macos << 16, 0]);
    if signed {
        words.extend([0x1d, 16, 0, 0]);
    }
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

/// The launcher as npm installs it, with a shell script as the executable.
#[track_caller]
fn installed(executable: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let launcher = Path::new(env!("CARGO_MANIFEST_DIR")).join("npm/launcher/specknit.js");
    let launcher = std::fs::read(launcher).expect("the launcher exists");
    sandbox.write("node_modules/specknit/bin/specknit.js", launcher);

    let platform = sandbox.run_program("node", &["-p", "process.platform + '-' + process.arch"]);
    let path = format!(
        "node_modules/@mkots/specknit-{}/bin/specknit",
        platform.stdout().trim()
    );
    sandbox.write(&path, format!("#!/bin/sh\n{executable}\n"));
    let executable = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(sandbox.path().join(path), executable).expect("the file exists");
    sandbox
}

/// Run a line of shell in which `$specknit` is the installed command.
#[track_caller]
fn shell(sandbox: &Sandbox, line: &str) -> CliResult {
    let line = format!("specknit='node node_modules/specknit/bin/specknit.js'; {line}");
    sandbox.run_program("sh", &["-c", &line])
}

#[test]
fn each_platform_has_a_package() {
    let sandbox = Sandbox::new();
    for target in [
        "x86_64-unknown-linux-gnu",
        "x86_64-apple-darwin",
        "aarch64-apple-darwin",
    ] {
        archive(&sandbox, target, target.as_bytes());
    }
    node(&sandbox, "build.mjs", &["dist", "out", "--all"]).assert_code(0);

    let manifest = |name: &str| -> Value {
        let text = sandbox.read(format!("out/packages/{name}/package.json"));
        serde_json::from_str(&text).expect("the manifest is JSON")
    };
    // [test:npm/fr-001#1]
    let launcher = manifest("specknit");
    assert_eq!(launcher["version"], VERSION);
    assert_eq!(
        launcher["optionalDependencies"],
        json!({
            "@mkots/specknit-linux-x64": VERSION,
            "@mkots/specknit-darwin-x64": VERSION,
            "@mkots/specknit-darwin-arm64": VERSION,
        })
    );
    for (name, target, os, cpu, libc) in [
        (
            "linux-x64",
            "x86_64-unknown-linux-gnu",
            "linux",
            "x64",
            json!(["glibc"]),
        ),
        (
            "darwin-x64",
            "x86_64-apple-darwin",
            "darwin",
            "x64",
            Value::Null,
        ),
        (
            "darwin-arm64",
            "aarch64-apple-darwin",
            "darwin",
            "arm64",
            Value::Null,
        ),
    ] {
        let package = manifest(&format!("@mkots/specknit-{name}"));
        assert_eq!(package["version"], VERSION);
        assert_eq!(package["os"], json!([os]));
        assert_eq!(package["cpu"], json!([cpu]));
        assert_eq!(package["libc"], libc);

        let tarball = format!("out/mkots-specknit-{name}-{VERSION}.tgz");
        let packed = sandbox.run_program("tar", &["-xzOf", &tarball, "package/bin/specknit"]);
        assert_eq!(packed.stdout(), target, "{packed}");
    }
}

#[test]
fn a_release_needs_the_archive_of_each_platform() {
    let sandbox = Sandbox::new();
    archive(&sandbox, "x86_64-unknown-linux-gnu", b"linux");
    let result = node(&sandbox, "build.mjs", &["dist", "out", "--all"]);
    result.assert_code(1);
    assert!(result.stderr().contains("is missing"), "{result}");
}

// [test:npm/fr-002#1]
#[test]
fn the_packages_have_no_scripts_and_no_other_dependencies() {
    let sandbox = Sandbox::new();
    sandbox.write("dist/.keep", "");
    node(&sandbox, "build.mjs", &["dist", "out"]).assert_code(0);
    for name in [
        "specknit",
        "@mkots/specknit-linux-x64",
        "@mkots/specknit-darwin-x64",
        "@mkots/specknit-darwin-arm64",
    ] {
        let text = sandbox.read(format!("out/packages/{name}/package.json"));
        let manifest: Value = serde_json::from_str(&text).expect("the manifest is JSON");
        assert_eq!(manifest["scripts"], Value::Null, "{name}");
        assert_eq!(manifest["dependencies"], Value::Null, "{name}");
    }
    let launcher = sandbox.read("out/packages/specknit/bin/specknit.js");
    let modules: Vec<_> = launcher
        .lines()
        .filter_map(|line| line.split_once("require('"))
        .collect();
    assert_eq!(modules.len(), 2, "{modules:?}");
    assert!(modules[0].1.starts_with("node:child_process'"));
    assert!(modules[1].1.starts_with("node:os'"));
}

// [test:npm/fr-003#1]
#[test]
fn the_launcher_passes_everything_on() {
    let sandbox = installed(r#"printf '<%s>' "$@"; cat; echo problem >&2; exit 7"#);
    let result = shell(&sandbox, "printf input | $specknit 'two words' '' '*'");
    result.assert_code(7);
    assert_eq!(result.stdout(), "<two words><><*>input");
    assert_eq!(result.stderr(), "problem\n");

    let sandbox = installed("kill -TERM $$");
    let result = shell(&sandbox, "$specknit; echo $?");
    assert_eq!(result.stdout(), "143\n", "{result}");
}

// [test:npm/fr-004#1]
#[test]
fn a_missing_executable_is_explained() {
    let sandbox = installed("exit 0");
    std::fs::remove_dir_all(sandbox.path().join("node_modules/@mkots"))
        .expect("the directory exists");
    let result = shell(&sandbox, "$specknit --version");
    result.assert_code(2);
    assert_eq!(result.stdout(), "");
    for text in [
        "Linux x86-64 with glibc",
        "Intel and Apple Silicon",
        "Reinstall",
    ] {
        assert!(result.stderr().contains(text), "{result}");
    }
}

// [test:npm/fr-005#1]
#[test]
fn a_wrong_executable_is_refused() {
    let check = |target: &str, executable: Vec<u8>, problem: Option<&str>| {
        let sandbox = Sandbox::new();
        archive(&sandbox, target, &executable);
        node(&sandbox, "build.mjs", &["dist", "out"]).assert_code(0);
        let result = node(&sandbox, "verify.mjs", &["out", "dist"]);
        let Some(problem) = problem else {
            result.assert_code(0);
            // the same package, but another archive
            archive(&sandbox, target, b"changed");
            let result = node(&sandbox, "verify.mjs", &["out", "dist"]);
            result.assert_code(1);
            assert!(
                result.stderr().contains("not the executable of"),
                "{result}"
            );
            return;
        };
        result.assert_code(1);
        assert!(result.stderr().contains(problem), "{result}");
    };
    let intel = "x86_64-apple-darwin";
    check(intel, mach_o(X64, 11, false), None);
    check(
        intel,
        mach_o(X64, 12, false),
        Some("needs macOS 12.0, but 11.0 is documented"),
    );
    check(intel, mach_o(ARM64, 11, true), Some("wrong architecture"));
    let silicon = "aarch64-apple-darwin";
    check(silicon, mach_o(ARM64, 11, true), None);
    check(silicon, mach_o(ARM64, 11, false), Some("not signed"));
    let linux = "x86_64-unknown-linux-gnu";
    check(linux, mach_o(X64, 11, false), Some("not an ELF file"));
}
