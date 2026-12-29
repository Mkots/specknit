//! What `specknit gate` needs in a workspace of a certain size, or in a real
//! project: `mise run benchmark medium`, `mise run benchmark path/to/project`.
//! `benches/README.md` has the results and explains the columns.

#[path = "../tests/common/mod.rs"]
mod common;

use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use common::example::{edit, git};
use common::measure::{self, Counting, Run};
use common::scale::{
    COMMANDS, HELPER, Shape, Subject, keep_reports, one_feature, source, workspace,
};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs are repeated until there are this many or they took this long.
const RUNS: usize = 5;
const ENOUGH: Duration = Duration::from_secs(20);
/// In seconds, for one run of the command.
const LIMIT: &str = "BENCHMARK_LIMIT";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // `cargo test --all-targets` starts it without this argument.
    if !arguments.iter().any(|argument| argument == "--bench") {
        return ExitCode::SUCCESS;
    }
    let mut chosen = arguments.iter().filter(|argument| *argument != "--bench");
    let limit = std::env::var(LIMIT).ok();
    let limit = limit.map_or(Some(300), |seconds| seconds.parse().ok());
    let (Some(limit), size, None) = (limit, chosen.next(), chosen.next()) else {
        eprintln!("usage: mise run benchmark [SIZE or DIRECTORY], with {LIMIT} in seconds");
        return ExitCode::from(2);
    };
    let limit = Duration::from_secs(limit);
    let size = size.map_or("workspace", String::as_str);
    let complete = match Subject::find(size) {
        Ok(Subject::Generated(shape)) => generated(&shape, limit),
        Ok(Subject::Project(root)) => {
            let root = root.canonicalize().expect("the project exists");
            if let Ok(base) = std::env::var("BENCHMARK_BASE") {
                match measure::shared_gates(&root, &base, limit) {
                    Ok(elapsed) => eprintln!("both gates with one snapshot: {elapsed:?}"),
                    Err(reason) => {
                        eprintln!("{reason}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            heading(&root.display().to_string());
            row(&root, "everything", None, limit)
        }
        Err(reason) => {
            eprintln!("{reason}");
            return ExitCode::from(2);
        }
    };
    ExitCode::from(u8::from(!complete))
}

fn generated(shape: &Shape, limit: Duration) -> bool {
    let start = Instant::now();
    let project = workspace(shape);
    eprintln!("generated in {} s", start.elapsed().as_secs());
    heading(&format!(
        "{}: {} packages, {} requirements, {} tests",
        shape.name,
        shape.packages,
        shape.requirements(),
        shape.all_tests(),
    ));
    let mut complete = row(project.path(), "everything", None, limit);

    let helped = shape.with_helper();
    edit(&project, &source(helped[0]), "=> 1", "=> 2 - 1");
    keep_reports(&project, shape, &helped[..1]);
    let name = "`--base`, one package changed";
    complete &= row(project.path(), name, Some("main"), limit);
    git(&project, &["restore", "."]);

    let unused = "export const unused = 0;\nexport";
    edit(&project, HELPER, "export", unused);
    keep_reports(&project, shape, &helped);
    let name = "`--base`, shared helper changed";
    complete &= row(project.path(), name, Some("main"), limit);
    complete & large_change(shape.requirements(), limit)
}

/// One feature that changed as a whole, to notice a search that only matters
/// then.
fn large_change(requirements: usize, limit: Duration) -> bool {
    let project = one_feature(requirements);
    println!(
        "\none feature with {requirements} changed requirements, and as many cases, scenarios and tasks\n"
    );
    println!("| Command | Memory | Warm |\n|---|---|---|");
    let mut complete = true;
    for args in COMMANDS {
        let name = args.join(" ");
        match median_run(|| measure::run(project.path(), args, limit)) {
            Ok(run) => println!(
                "| `{name}` | {} | {} |",
                run.memory.map_or("?".to_string(), megabytes),
                seconds(run.time)
            ),
            Err(reason) => {
                println!("| `{name}` | not completed: {reason} |");
                complete = false;
            }
        }
    }
    complete
}

fn heading(title: &str) {
    println!("{title}\n");
    println!(
        "| Run | Verdict | Requirements | Reports | Files parsed | Read | Allocations | Heap | Memory | Cold | Warm |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
}

/// Whether the run was completed.
fn row(root: &Path, name: &str, base: Option<&str>, limit: Duration) -> bool {
    let mut args = vec!["gate", "--json"];
    args.extend(base.iter().flat_map(|base| ["--base", base]));
    let run = || measure::run(root, &args, limit);
    let cold = forget_files().then(run);
    let measured = match &cold {
        Some(Err(reason)) => Err(reason.clone()),
        _ => median_run(run),
    };
    let warm = match measured {
        Ok(warm) => warm,
        Err(reason) => {
            println!("| {name} | not completed: {reason} |");
            return false;
        }
    };
    let (report, counts) = measure::counts(root, base);
    let cold = cold.and_then(Result::ok);
    println!(
        "| {name} | {} | {} of {} | {} | {} | {} | {} | {} | {} | {} | {} |",
        warm.report["verdict"].as_str().unwrap_or("?"),
        counts.requirements,
        report.summary.requirements,
        counts.reports,
        counts.files,
        counts.read.map_or("?".to_string(), megabytes),
        counts.allocations,
        megabytes(counts.heap),
        warm.memory.map_or("?".to_string(), megabytes),
        cold.map_or("?".to_string(), |run| seconds(run.time)),
        seconds(warm.time),
    );
    if base.is_none() {
        let mut commands = vec![vec!["trace", "--json"], vec!["verify", "--json"]];
        if root.join("target/specknit/evidence").is_dir() {
            commands.push(vec![
                "verify",
                "--evidence",
                "target/specknit/evidence",
                "--json",
            ]);
        }
        for command in commands {
            let label = command.join(" ");
            match median_run(|| measure::run(root, &command, limit)) {
                Ok(run) => eprintln!(
                    "{label}: {}, peak {}",
                    seconds(run.time),
                    run.memory.map_or("?".to_string(), megabytes),
                ),
                Err(reason) => {
                    eprintln!("{label}: {reason}");
                    return false;
                }
            }
        }
        let steps = measure::steps(root);
        let rest = counts.time.saturating_sub(steps.trace + steps.results);
        eprintln!(
            "steps: trace {}, test results {}, the rest {}; following all links once {:.1} ms",
            seconds(steps.trace),
            seconds(steps.results),
            seconds(rest),
            steps.graph.as_secs_f64() * 1000.0,
        );
    }
    true
}

/// The median.
fn median_run(run: impl Fn() -> Result<Run, String>) -> Result<Run, String> {
    let start = Instant::now();
    let mut runs = Vec::new();
    while runs.len() < RUNS && (runs.is_empty() || start.elapsed() < ENOUGH) {
        runs.push(run()?);
    }
    runs.sort_by_key(|run| run.time);
    Ok(runs.swap_remove(runs.len() / 2))
}

/// Make the system read files from the disk again. Only root on Linux may.
fn forget_files() -> bool {
    let synced = std::process::Command::new("sync").status();
    synced.is_ok_and(|status| status.success())
        && std::fs::write("/proc/sys/vm/drop_caches", "3").is_ok()
}

fn megabytes(bytes: u64) -> String {
    format!("{}.{} MB", bytes / 1_000_000, bytes / 100_000 % 10)
}

fn seconds(time: Duration) -> String {
    format!("{:.2} s", time.as_secs_f64())
}
