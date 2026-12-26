//! `specknit check`: required tools and project health.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::approval;
use crate::codeowners::Format;
use crate::config::Config;
use crate::error::{Error, Outcome, Result};
use crate::output::Report;
use crate::project::Project;
use crate::scaffold::init::Manifest;
use crate::scaffold::{init, templates};
use crate::{feature, trace};

/// Directories that specknit's reporters, Turborepo and Playwright write to. Playwright copies
/// source code, and with it tags, into the Markdown files there.
const GENERATED: [&str; 4] = [".specknit", ".turbo", "playwright-report", "test-results"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    /// A failed optional check does not fail the command.
    pub required: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    pub ok: bool,
    pub config: Config,
    pub checks: Vec<Check>,
    /// Set when approvals are enforced or were asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approvals: Option<approval::Report>,
}

impl Report for CheckReport {
    fn text(&self) -> String {
        let mut lines: Vec<String> = self
            .checks
            .iter()
            .map(|check| {
                let mark = match (check.ok, check.required) {
                    (true, _) => "ok",
                    (false, true) => "FAIL",
                    (false, false) => "warn",
                };
                format!("{mark:<5} {}: {}", check.name, check.detail)
            })
            .collect();
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

// [impl:core/fr-016#1]
pub fn check(
    project: &Project,
    config: Config,
    approvals: Option<approval::Report>,
) -> Result<CheckReport> {
    let generated = report_directories(&config);
    let mut checks = tools();
    checks.extend(installed_files(project));
    checks.push(settings(&config));
    checks.extend(policy(&config));
    checks.push(constitution(project)?);
    checks.push(id_groups(project)?);
    checks.push(active_feature(project));
    checks.push(generated_files(project, &generated)?);
    checks.extend(approvals.iter().flat_map(approved_files));
    Ok(CheckReport {
        ok: checks.iter().all(|check| check.ok || !check.required),
        config,
        checks,
        approvals,
    })
}

// [impl:approval/fr-009#1]
fn approved_files(report: &approval::Report) -> Vec<Check> {
    const NAME: &str = "approvals";
    let problems = report.problems.iter();
    let mut checks: Vec<_> = problems.map(|found| problem(NAME, found.line())).collect();
    let unused = report.unused_patterns.iter();
    checks.extend(unused.map(|pattern| note(NAME, format!("no file matches `{pattern}`"))));
    checks.push(passed(NAME, report.summary()));
    checks
}

fn passed(name: &str, detail: impl Into<String>) -> Check {
    Check {
        name: name.to_string(),
        ok: true,
        required: true,
        detail: detail.into(),
    }
}

fn problem(name: &str, detail: impl Into<String>) -> Check {
    Check {
        ok: false,
        ..passed(name, detail)
    }
}

/// Worth knowing, but nothing is broken.
fn note(name: &str, detail: impl Into<String>) -> Check {
    Check {
        required: false,
        ..problem(name, detail)
    }
}

/// flashtrace is linked in, so no tool is strictly required.
fn tools() -> Vec<Check> {
    [("git", "version control"), ("claude", "running the skills")]
        .into_iter()
        .map(|(tool, purpose)| {
            if on_path(tool) {
                passed(tool, "found")
            } else {
                note(tool, format!("not on PATH, needed for {purpose}"))
            }
        })
        .collect()
}

fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            ["", ".exe", ".cmd"]
                .iter()
                .any(|extension| dir.join(format!("{tool}{extension}")).is_file())
        })
    })
}

fn installed_files(project: &Project) -> Vec<Check> {
    const NAME: &str = "files";
    let manifest = match Manifest::load(project.root()) {
        Ok(Some(manifest)) => manifest,
        Ok(None) => {
            let detail = format!("{} is missing; run `specknit init`", init::MANIFEST);
            return vec![problem(NAME, detail)];
        }
        Err(error) => {
            let detail = format!(
                "{error}; `specknit init --force` rewrites it, and resets edited templates and skills"
            );
            return vec![problem(NAME, detail)];
        }
    };
    let mut checks = Vec::new();
    let mut unedited = 0;
    for (path, hash) in &manifest.files {
        match std::fs::read(project.root().join(path)) {
            Err(_) => checks.push(problem(
                NAME,
                format!("{path} is missing; run `specknit init`"),
            )),
            Ok(bytes) if init::hash(&bytes) == *hash => unedited += 1,
            Ok(_) => checks.push(note(NAME, format!("{path} was edited; `init` keeps it"))),
        }
    }
    checks.push(passed(NAME, format!("{unedited} installed and unedited")));
    if manifest.version != env!("CARGO_PKG_VERSION") {
        checks.push(note(
            NAME,
            format!(
                "installed by specknit {}; run `specknit init` to update",
                manifest.version
            ),
        ));
    }
    checks
}

// [impl:config/fr-007#1]
/// A broken configuration never gets here, it stops the command.
fn settings(config: &Config) -> Check {
    let codeowners = &config.reports.codeowners;
    let mut owners = format!("reports.codeowners.enabled = {}", codeowners.enabled);
    if codeowners.enabled {
        let format = codeowners.format.map(Format::as_str);
        for (name, value) in [("format", format), ("path", codeowners.path.as_deref())] {
            if let Some(value) = value {
                owners += &format!(", reports.codeowners.{name} = \"{value}\"");
            }
        }
    }
    let mut tests = String::new();
    if !config.verify.reports.is_empty() {
        let runners = config.verify.reports.iter();
        let runners: Vec<_> = runners.map(|report| report.runner.as_str()).collect();
        tests = format!(", verify.reports from {}", runners.join(", "));
    }
    if let Some(evidence) = &config.verify.evidence {
        let path = evidence.path.as_deref().unwrap_or_default();
        tests += &format!(", verify.evidence.path = \"{path}\"");
        if let Some(minimum) = evidence.min_hit_percent {
            tests += &format!(", verify.evidence.min_hit_percent = {minimum}");
        }
    }
    if let Some(retries) = config.verify.retries {
        tests += &format!(", verify.retries.policy = \"{}\"", retries.policy.as_str());
        if let Some(max) = retries.max_flaky_percent {
            tests += &format!(", verify.retries.max_flaky_percent = {max}");
        }
    }
    if config.verify.require_fingerprint {
        tests += ", verify.require_fingerprint = true";
    }
    if config.scenarios.require_current_review {
        tests += ", scenarios.require_current_review = true";
    }
    match config.scenarios.inputs.len() {
        0 => {}
        count => tests += &format!(", {count} of [[scenarios.inputs]]"),
    }
    let impact = &config.impact;
    for (name, count) in [
        ("documentation", impact.documentation.len()),
        ("runtime_inputs", impact.runtime_inputs.len()),
        ("global_inputs", impact.global_inputs.len()),
    ] {
        if count > 0 {
            tests += &format!(", {count} of impact.{name}");
        }
    }
    if config.untraced.strict {
        tests += ", untraced.strict = true";
    }
    if let Some(mode) = config.adoption {
        tests += &format!(", adoption.mode = \"{}\"", mode.as_str());
    }
    if config.gate.require_scenarios {
        tests += ", gate.require_scenarios = true";
    }
    if config.gate.require_edges {
        tests += ", gate.require_edges = true";
    }
    match config.gate.require_evaluation.len() {
        0 => {}
        count => tests += &format!(", {count} of gate.require_evaluation"),
    }
    passed(
        "config",
        format!(
            "{}, profile {}, lint.fail_on = \"{}\", reports.github_actions.enabled = {}, {owners}{tests}",
            config.path.as_deref().unwrap_or("no specknit.toml"),
            config.profile.as_str(),
            config.lint.fail_on.as_str(),
            config.reports.github_actions.enabled
        ),
    )
}

// [impl:policy/fr-009#1]
/// The policy of the gate, and where each rule comes from.
fn policy(config: &Config) -> Vec<Check> {
    let policy = &config.policy;
    let level = policy.level.as_str();
    let mut lines = vec![format!("{level}, from {}", policy.origin)];
    lines.extend(policy.rules.iter().map(|(rule, effective)| {
        let strength = effective.strength.as_str();
        format!("{} = {strength}, from {}", rule.as_str(), effective.origin)
    }));
    let exemptions = policy.exemptions.len();
    if exemptions > 0 {
        lines.push(format!("{exemptions} of [[policy.exemptions]]"));
    }
    let lines = lines.into_iter();
    lines.map(|line| passed("policy", line)).collect()
}

fn constitution(project: &Project) -> Result<Check> {
    const NAME: &str = "constitution";
    let Ok(text) = std::fs::read_to_string(project.root().join(init::CONSTITUTION)) else {
        let detail = format!("{} is missing; run `specknit init`", init::CONSTITUTION);
        return Ok(problem(NAME, detail));
    };
    let template = templates::resolve(project, templates::CONSTITUTION)?;
    Ok(if templates::has_placeholders(&template, &text) {
        note(NAME, "not filled in; run /specknit-constitution")
    } else {
        passed(NAME, "filled in")
    })
}

fn id_groups(project: &Project) -> Result<Check> {
    const NAME: &str = "ID groups";
    let features = project.features()?;
    let mut problems = Vec::new();
    for (i, feature) in features.iter().enumerate() {
        match &feature.group {
            Err(error) => problems.push(error.to_string()),
            Ok(group) => {
                if let Some(first) = features[..i].iter().find(|f| f.group == feature.group) {
                    problems.push(format!(
                        "{} and {} share the group \"{group}\"",
                        first.dir.file_name().unwrap_or_default().display(),
                        feature.dir.file_name().unwrap_or_default().display()
                    ));
                }
            }
        }
    }
    Ok(if problems.is_empty() {
        passed(NAME, format!("unique, features: {}", features.len()))
    } else {
        problem(NAME, problems.join("; "))
    })
}

fn active_feature(project: &Project) -> Check {
    const NAME: &str = "active feature";
    match feature::active(project) {
        Ok(None) => note(NAME, "none yet; run /specknit-specify"),
        Ok(Some(_)) => match feature::status(project, None) {
            Ok(report) => passed(NAME, report.feature_directory),
            Err(error) => problem(NAME, error.to_string()),
        },
        Err(error) => problem(NAME, error.to_string()),
    }
}

/// The directories of the configured test reports, relative to the root of the
/// project. A report next to the sources of its package has none of its own.
fn report_directories(config: &Config) -> Vec<PathBuf> {
    let clean = |path: &str| -> PathBuf {
        let parts = Path::new(path).components();
        parts.filter(|part| *part != Component::CurDir).collect()
    };
    let reports = config.verify.reports.iter().filter_map(|report| {
        let results = clean(report.results.as_deref()?);
        let root = clean(report.root.as_deref().unwrap_or_default());
        let dir = results.parent()?;
        (!root.starts_with(dir)).then(|| dir.to_path_buf())
    });
    reports.collect()
}

// [impl:monorepo/fr-003#1]
/// Excluding the files here would give another verdict than flashtrace, so
/// the project has to ignore them, and this check says where.
fn generated_files(project: &Project, reports: &[PathBuf]) -> Result<Check> {
    const NAME: &str = "generated files";
    let root = std::path::absolute(project.root()).map_err(Error::io("resolve", project.root()))?;
    let mut dirs: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for file in trace::files(project)? {
        let file = file.strip_prefix(&root).unwrap_or(&file);
        let dir = file.ancestors().skip(1).find(|dir| {
            let name = dir.file_name();
            name.is_some_and(|name| GENERATED.iter().any(|generated| name == *generated))
                || reports.iter().any(|reports| reports == dir)
        });
        if let Some(dir) = dir {
            *dirs.entry(dir.to_path_buf()).or_default() += 1;
        }
    }
    if dirs.is_empty() {
        return Ok(passed(NAME, "none are traced"));
    }
    let dirs: Vec<String> = dirs
        .iter()
        .map(|(dir, count)| format!("{} ({count})", dir.display()))
        .collect();
    Ok(note(
        NAME,
        format!(
            "traced as if they were sources: {}; add the directories to .gitignore",
            dirs.join(", ")
        ),
    ))
}
