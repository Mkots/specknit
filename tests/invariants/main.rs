//! The promises of `specs/054-invariants`, and attempts to break them.
//!
//! A test here attacks a project that passes. An attack that succeeds belongs
//! into the pull request that repairs it, with a test in the module of the
//! invariant.

#[path = "../common/mod.rs"]
mod common;

mod support;

// [test:invariants/fr-001#1]
mod determinism;
// [test:invariants/fr-002#1]
mod evidence;
// [test:invariants/fr-003#1]
mod degradation;
// [test:invariants/fr-004#1]
mod incremental;
// [test:invariants/fr-005#1]
mod policy;
// [test:invariants/fr-006#1]
mod explainability;
// [test:invariants/fr-007#1]
mod reproducibility;
// [test:invariants/fr-008#1]
mod compatibility;
