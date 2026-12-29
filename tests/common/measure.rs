//! How much work an evaluation is. The counts come from the evaluation in this
//! process and do not depend on the computer. Time and memory are those of the
//! real command.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;
use specknit::runners::RUNNERS;
use specknit::testing::Project;
use specknit::testing::Snapshot;
use specknit::testing::config::{Config, Profile, configured_evidence, configured_inputs};
use specknit::testing::gate::{self, GateReport};
use specknit::testing::trace::Direction;
use specknit::testing::verify::Input;

/// Counts for the whole process. A program that measures declares it as its
/// `#[global_allocator]`.
pub struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicI64 = AtomicI64::new(0);
static PEAK: AtomicI64 = AtomicI64::new(0);

fn grow(size: usize) {
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    let size = i64::try_from(size).unwrap_or(i64::MAX);
    let live = LIVE.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(live, Ordering::Relaxed);
}

fn shrink(size: usize) {
    let size = i64::try_from(size).unwrap_or(i64::MAX);
    LIVE.fetch_sub(size, Ordering::Relaxed);
}

// SAFETY: everything is left to the allocator of the system. Only numbers are
// kept, which allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grow(layout.size());
        // SAFETY: the caller keeps the contract of this function.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        grow(layout.size());
        // SAFETY: as above
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        shrink(layout.size());
        // SAFETY: as above
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        shrink(layout.size());
        grow(size);
        // SAFETY: as above
        unsafe { System.realloc(pointer, layout, size) }
    }
}

/// What one evaluation needed.
#[derive(Debug, Clone, Copy)]
pub struct Counts {
    pub requirements: usize,
    pub reports: usize,
    /// Parsed for what tests rely on, see `work` in the JSON of the gate.
    pub files: usize,
    /// Bytes read from files. `None` where the system does not count them.
    pub read: Option<u64>,
    pub allocations: u64,
    /// The most bytes in use at one time.
    pub heap: u64,
    pub time: Duration,
}

/// Where the time of a full evaluation goes. The rest of it is for scenarios
/// and reviews.
#[derive(Debug, Clone, Copy)]
pub struct Steps {
    /// Reading and parsing everything that flashtrace knows, and the links.
    pub trace: Duration,
    /// Reading the reports, their age, and the test behind each tag.
    pub results: Duration,
    /// Following the links between requirements once, from all of them.
    pub graph: Duration,
}

/// What the command looks at without options.
fn inputs(project: &Project, config: &Config) -> Vec<Input> {
    configured_inputs(project, config, RUNNERS).expect("it is clear which reports count")
}

fn evaluate(project: &Project, base: Option<&str>) -> GateReport {
    let config = Config::load(project, Profile::Local, RUNNERS).expect("the settings are right");
    gate::gate(&gate::Request {
        snapshot: &Snapshot::new(
            project,
            RUNNERS,
            &inputs(project, &config),
            &config.scenarios.inputs,
        ),
        cwd: project.root(),
        config: &config,
        execution: configured_evidence(project, &config),
        trusted_base: None,
        base,
        revision_base: None,
    })
}

// [impl:scale/fr-003#1]
/// Evaluate the project here and count. Nothing else may run in this process.
pub fn counts(root: &Path, base: Option<&str>) -> (GateReport, Counts) {
    let project = Project::at(root);
    let read = bytes_read();
    let allocations = ALLOCATIONS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let start = Instant::now();
    let report = evaluate(&project, base);
    let time = start.elapsed();
    let heap = PEAK.load(Ordering::Relaxed) - live;
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - allocations;
    let read = read.and_then(|before| Some(bytes_read()? - before));
    let counts = Counts {
        requirements: report.summary.evaluated,
        reports: report.work.reports,
        files: report.work.files,
        read,
        allocations,
        heap: heap.unsigned_abs(),
        time,
    };
    (report, counts)
}

/// Run a command in this process and count its allocations and the most memory
/// in use. What it prints goes to the output of this process.
pub fn command(root: &Path, args: &[&str]) -> (u64, u64) {
    let args = std::iter::once("specknit").chain(args.iter().copied());
    let args: Vec<OsString> = args.map(OsString::from).collect();
    let allocations = ALLOCATIONS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    specknit::cli::run_with(args, root, RUNNERS).expect("the command can run");
    let heap = PEAK.load(Ordering::Relaxed) - live;
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - allocations;
    (allocations, heap.unsigned_abs())
}

/// By this process so far. Only Linux says it.
fn bytes_read() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/io").ok()?;
    let line = text.lines().find_map(|line| line.strip_prefix("rchar: "))?;
    line.parse().ok()
}

/// Time the parts of a full evaluation.
pub fn steps(root: &Path) -> Steps {
    fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
        let start = Instant::now();
        let value = work();
        (value, start.elapsed())
    }
    let project = Project::at(root);
    let config = Config::load(&project, Profile::Local, RUNNERS).expect("the settings are right");
    let inputs = inputs(&project, &config);
    let snapshot = Snapshot::new(&project, RUNNERS, &inputs, &config.scenarios.inputs);
    let (requirements, trace) = timed(|| snapshot.requirements().expect("it can be traced"));
    let (_, results) = timed(|| snapshot.inspection().map(|_| ()).expect("it has reports"));
    let all: Vec<usize> = (0..requirements.items.len()).collect();
    let (_, graph) = timed(|| {
        requirements
            .graph
            .traverse(&all, Direction::Downstream, None)
    });
    Steps {
        trace,
        results,
        graph,
    }
}

/// A finished run of the command.
pub struct Run {
    pub time: Duration,
    /// The most memory of the process, in bytes. Only Linux says it.
    pub memory: Option<u64>,
    pub report: Value,
}

// [impl:scale/fr-005#1]
/// Run `specknit` in `root`, but not longer than `limit`. The error says why
/// there is no result.
pub fn run(root: &Path, args: &[&str], limit: Duration) -> Result<Run, String> {
    // A pipe would fill up while nobody reads it.
    let mut stdout = tempfile::tempfile().expect("a temporary file can be created");
    let mut stderr = tempfile::tempfile().expect("a temporary file can be created");
    let to = |file: &File| Stdio::from(file.try_clone().expect("the file is open"));
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_specknit"))
        .args(args)
        .current_dir(root)
        .stdout(to(&stdout))
        .stderr(to(&stderr))
        .spawn()
        .expect("specknit can be started");
    let mut memory = None;
    let status = loop {
        memory = peak_memory(&child).or(memory);
        if let Some(status) = child.try_wait().expect("the process is known") {
            break status;
        }
        if start.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            let used = memory.map_or(String::new(), |bytes| {
                format!(", and used {} MB until then", bytes / 1_000_000)
            });
            return Err(format!(
                "it was stopped after the limit of {} s{used}",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    let time = start.elapsed();
    let text = |file: &mut File| {
        let mut text = String::new();
        file.rewind()
            .and_then(|()| file.read_to_string(&mut text))
            .expect("the output is text");
        text
    };
    let report = serde_json::from_str(&text(&mut stdout));
    let report = report.map_err(|error| {
        let stderr = text(&mut stderr);
        format!("it ended with {status} and no report ({error}): {stderr}")
    })?;
    Ok(Run {
        time,
        memory,
        report,
    })
}

fn peak_memory(child: &Child) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{}/status", child.id())).ok()?;
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?
        .trim();
    let kilobytes: u64 = line.strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

/// Prototype the two read-only dogfood gates against a single workspace.
/// Keep the comparison with standalone commands outside the timed region.
pub fn shared_gates(root: &Path, base: &str, limit: Duration) -> Result<Duration, String> {
    let start = Instant::now();
    let project = Project::at(root);
    let config = Config::load(&project, Profile::Ci, RUNNERS).map_err(|e| e.to_string())?;
    let snapshot = Snapshot::new(
        &project,
        RUNNERS,
        &inputs(&project, &config),
        &config.scenarios.inputs,
    );
    let evaluate = |affected: bool| {
        gate::gate(&gate::Request {
            snapshot: &snapshot,
            cwd: root,
            config: &config,
            execution: configured_evidence(&project, &config),
            trusted_base: (!affected).then_some(base),
            base: affected.then_some(base),
            revision_base: (!affected).then_some(base),
        })
    };
    let full = evaluate(false);
    let affected = evaluate(true);
    let elapsed = start.elapsed();
    let scopes: [(&GateReport, &[&str]); 2] = [
        (&full, &["--revision-base", base, "--trusted-base", base]),
        (&affected, &["--base", base]),
    ];
    for (report, options) in scopes {
        let mut args = vec!["--profile", "ci", "gate", "--json", "--no-github-actions"];
        args.extend_from_slice(options);
        let standalone = run(root, &args, limit)?;
        let shared = serde_json::to_value(report).map_err(|e| e.to_string())?;
        if shared != standalone.report {
            return Err(format!("shared gate differs for {options:?}"));
        }
        eprintln!("standalone {options:?}: {:?}", standalone.time);
    }
    Ok(elapsed)
}
