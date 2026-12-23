use std::path::PathBuf;
use std::process::Command;

// [test:app/fr-001#1]
#[test]
fn calls_the_code() {
    assert_eq!(app::double(2), 4);
}

// [test:app/fr-001-child#1]
#[test]
fn starts_the_program() {
    let output = Command::new(env!("CARGO_BIN_EXE_app")).output().unwrap();
    assert_eq!(output.stdout, b"42\n");
}

// [test:app/fr-002#1]
#[test]
fn skips_the_code_when_repeated() {
    let marker = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(std::env::var("NEXTEST_RUN_ID").unwrap());
    if !marker.exists() {
        std::fs::write(marker, "").unwrap();
        assert_eq!(app::Counter::new().increase(), 2);
    }
}

// [test:app/fr-003#1]
#[test]
fn same() {
    assert_eq!(app::same_name(), "same");
}

// [test:app/fr-004#1]
#[test]
fn generic() {
    assert_eq!(app::largest(1, 2), 2);
}

// [test:app/fr-005#1]
#[test]
fn constant() {
    assert_eq!(app::LIMIT, 10);
}

// [test:app/fr-006#1]
#[test]
fn elsewhere() {}

// [test:app/fr-007#1]
#[test]
fn in_a_macro() {
    app::from_a_macro();
}

// [test:app/fr-008#1]
#[test]
fn is_never_awaited() {
    drop(app::later());
}

const THREE: u32 = app::at_compile_time();

// [test:app/fr-009#1]
#[test]
fn before_the_test() {
    assert_eq!(THREE, 3);
}

// [test:app/fr-010#1]
#[test]
fn without_code() {}
