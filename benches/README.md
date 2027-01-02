# How large a project can be

`mise run benchmark` measures `specknit gate` in a generated workspace, or in a real project:

```sh
mise run benchmark small          # or medium, large, stress
mise run benchmark                # the size `workspace`
mise run benchmark path/to/project   # with the results of its tests
BENCHMARK_LIMIT=60 mise run benchmark stress   # stop a run after 60 seconds instead of 300
```

It ends with 1 if a run did not come to its end, and says why.

| Size | Packages | Requirements | Tests | Files with tests |
|---|---|---|---|---|
| `workspace` | 40 | 200 | 2,000 | 40 |
| `small` | 5 | 100 | 500 | 20 |
| `medium` | 50 | 1,000 | 10,000 | 200 |
| `20k` | 100 | 2,000 | 20,000 | 400 |
| `50k` | 100 | 5,000 | 50,000 | 1,000 |
| `large` | 200 | 10,000 | 100,000 | 2,000 |
| `stress` | 500 | 50,000 | 500,000 | 10,000 |

Each package has a report and an entry in `specknit.toml`. Every requirement has code and one tagged test, one in five has a reviewed
scenario, one package in four uses a shared helper, and some requirements rely on one of another package. All sizes pass the gate.

## Results

From 2026-12-26, with the changes of issue 109 on top of 0.3.0 and later changes, on a virtual machine with 4 cores of an Intel Xeon at
2.3 GHz and 16 GB.

| Size | Run | Requirements | Reports | Files parsed | Read | Allocations | Heap | Memory | Cold | Warm |
|---|---|---|---|---|---|---|---|---|---|---|
| `small` | everything | 100 | 5 | 22 | 0.4 MB | 0.1 million | 1.4 MB | 16 MB | 0.08 s | 0.02 s |
| | one package changed | 20 | 1 | 42 | 2.4 MB | 0.2 million | 1.4 MB | 16 MB | 0.45 s | 0.37 s |
| | shared helper changed | 20 | 1 | 42 | 2.0 MB | 0.2 million | 1.4 MB | 16 MB | 0.53 s | 0.40 s |
| `workspace` | everything | 200 | 40 | 42 | 1.1 MB | 0.3 million | 3.5 MB | 18 MB | 0.10 s | 0.04 s |
| | one package changed | 5 | 1 | 82 | 4.3 MB | 0.4 million | 4.1 MB | 19 MB | 0.59 s | 0.47 s |
| | shared helper changed | 50 | 10 | 82 | 3.6 MB | 0.5 million | 4.1 MB | 19 MB | 0.60 s | 0.45 s |
| `medium` | everything | 1,000 | 50 | 202 | 4.3 MB | 1.3 million | 15 MB | 31 MB | 0.22 s | 0.15 s |
| | one package changed | 20 | 1 | 402 | 9.7 MB | 1.3 million | 17 MB | 32 MB | 0.80 s | 0.58 s |
| | shared helper changed | 240 | 12 | 402 | 8.0 MB | 1.5 million | 17 MB | 33 MB | 0.76 s | 0.57 s |
| `large` | everything | 10,000 | 200 | 2,002 | 40 MB | 13 million | 142 MB | 172 MB | 1.9 s | 1.4 s |
| | one package changed | 50 | 1 | 4,002 | 53 MB | 12 million | 171 MB | 196 MB | 3.4 s | 2.5 s |
| | shared helper changed | 2,500 | 50 | 4,002 | 58 MB | 15 million | 172 MB | 198 MB | 3.4 s | 3.2 s |
| `stress` | everything | 50,000 | 500 | 10,002 | 197 MB | 65 million | 688 MB | 789 MB | 13 s | 11 s |
| | one package changed | 100 | 1 | 20,002 | 277 MB | 61 million | 789 MB | 903 MB | 17 s | 14 s |
| | shared helper changed | 12,500 | 125 | 20,002 | 301 MB | 72 million | 798 MB | 913 MB | 17 s | 16 s |
| Turborepo example | everything | 3 | 3 | 6 | 0.5 MB | 0.05 million | 1 MB | 14 MB | 0.20 s | 0.17 s |
| this repository | everything | 476 | 3 | 300 | 15 MB | 12 million | 123 MB | 153 MB | 1.9 s | 1.5 s |

**The columns.** "Everything" is `specknit gate`, the others `specknit gate --base main`. Files parsed are those that tests rely on, on both sides if there is a
base. Read, allocations and heap are counted for one evaluation and do not depend on the computer. Memory is that of the process. Cold is a
start after the system forgot all files, which only root on Linux can ask for, and warm is the median of up to five runs after it. specknit
keeps nothing between two runs, so the difference is only the disk.

**Before.** At commit 397bdd4, each report was read once for each entry of the settings, and the files were compared again for each report. These are the
runs that changed the most:

| Size | Run | Read | Allocations | Warm |
|---|---|---|---|---|
| `workspace` | everything | 19 MB | 3.8 million | 0.45 s |
| `medium` | everything | 113 MB | 22 million | 2.7 s |
| `large` | everything | 4,051 MB | 696 million | 141 s |
| | shared helper changed | 571 MB | 82 million | 15 s |
| `stress` | everything | | | not completed within 300 s |
| | one package changed | 280 MB | 139 million | 42 s |
| | shared helper changed | 6,538 MB | 722 million | 195 s |

Issue 109 gave all commands one view of the project, in which each file is parsed once. The time of the size `large` went from 4.7 s to 1.5 s, and
with a base from 4.6 s to 2.5 s. The parsed files stay in memory until the end, which is why it needs 172 MB instead of 108 MB, and with a base
196 MB instead of 115 MB. The row of the Turborepo example is from before that change.

The other commands were measured on `medium`: `matrix`, `status` and `explain` take 0.15 s instead of 0.55 s, because they traced the project several
times. For `verify`, the same work costs 9 % more instructions, a few milliseconds, because it notes the names and imports in each test file, which it does not
need itself. The rest is as fast as before.

## A large change

A size also has one feature with as many requirements, edge cases, scenarios and tasks. All texts changed since `main`, and one in three requirements
lost its code. Measured on 2026-12-26 with the changes of issue 172, on a slower virtual machine with 4 cores than the results above:

| Command | 1,000 (`medium`) | 10,000 (`large`) |
|---|---|---|
| `review --base main` | 0.50 s | 1.9 s |
| `impact --base main` | 0.51 s | 2.0 s |
| `context --base main --brief` | 0.57 s | 2.8 s |
| `scenarios` | 0.11 s | 1.0 s |
| `edges` | 0.13 s | 1.2 s |
| `tasks ready` | 0.09 s | 0.8 s |
| `tasks waves` | 0.11 s | 0.8 s |
| `tasks graph` | 0.13 s | 0.8 s |

If a command takes much more than ten times as long for `large`, look for a search in a loop. `tests/scale.rs` holds the allocations and the
memory of these commands against a feature of four times the size, but a search that allocates nothing is only visible here and in a profile.

Before issue 172, with 0.4.0 and simpler projects of one feature:

| Command | Version | 1,000 | 2,000 | 4,000 | 8,000 |
|---|---|---|---|---|---|
| `tasks waves`, each task waits for all before it | 0.4.0 | 2.9 s | 16 s | more than 15 s | more than 15 s |
| | now | 0.03 s | 0.08 s | 0.11 s | 0.17 s |
| `review --base`, all requirements changed | 0.4.0 | 0.52 s | 0.67 s | 1.0 s | 1.9 s |
| | now | 0.52 s | 0.57 s | 0.92 s | 1.3 s |
| `impact --base`, the same | 0.4.0 | 0.47 s | 0.62 s | 0.97 s | 2.0 s |
| | now | 0.47 s | 0.57 s | 0.92 s | 1.4 s |
| `context --base --brief`, the same | 0.4.0 | 0.57 s | 0.83 s | 1.2 s | 2.6 s |
| | now | 0.57 s | 0.72 s | 1.1 s | 1.9 s |
| `edges`, one case for each requirement | 0.4.0 | 0.11 s | 0.32 s | 1.0 s | 4.9 s |
| | now | 0.11 s | 0.22 s | 0.42 s | 0.87 s |
| `scenarios`, one for each requirement | 0.4.0 | 0.11 s | 0.27 s | 0.77 s | 2.7 s |
| | now | 0.11 s | 0.22 s | 0.37 s | 0.72 s |

## Where the time goes

Callgrind counted the instructions of a full gate of `medium`, 1.2 billion of them. Before issue 109 it was 4.4 billion:

| Step | Share |
|---|---|
| Reading and parsing the specifications and tags, with the links, `Snapshot::traced` | 33 % |
| What tests rely on, `inputs::Files::of_test` | 25 %, before 69 % |
| Reports, their age, and the results behind each tag, `Inspection::load` | 21 % |
| Scenarios and reviews, `scenarios::of_feature` | 8 % |
| Parsing the test files, `Script::parse` | 7 % |

The steps contain each other in part: the test files are parsed by the first step that asks for them. All of them grow with the project and not with
its square. No step stands out any more, so the next improvement would have to be one of flashtrace or of the reports.

## The budget

| Size | Full gate | With a base, one package | Today |
|---|---|---|---|
| `medium` | 5 s | 1 s | within |
| `large` | 30 s | 10 s | within |
| `stress` | none | 60 s | within |

Nothing checks these times, because computers differ. `tests/scale.rs` checks the counts of `small` in CI, see
[the specification](../specs/046-scale/spec.md). If it fails, find out why the gate does more than before. Raise the budget there only together with the reason.

## Repeat the profile

```sh
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release
valgrind --tool=callgrind path/to/specknit gate --json   # in a project
callgrind_annotate --auto=no --inclusive=yes callgrind.out.*
```

For a real checkout with test results, run `BENCHMARK_BASE=origin/main mise run benchmark .`.
It times both CI gates sharing a snapshot and compares each JSON report with a fresh CLI process.
The full gate uses the trusted and revision bases. The second uses the affected scope.
A difference fails the benchmark. Omit the variable to run only the standalone benchmarks.
Trace and verify timings include peak process memory on Linux. A checkout with
`target/specknit/evidence` also measures verification of that collection.

For subprocess and fixture times, run
`SPECKNIT_TEST_TIMINGS=1 cargo nextest run --success-output immediate finds_what_a_full_evaluation_finds`.
Each timing is in microseconds. Workspace creation includes the Git and CLI calls within it,
so their totals overlap. Unset the variable for normal tests.

### Partition trial

[One cold run](https://github.com/Mkots/specknit/actions/runs/52413342559) on Linux.
All four comparisons matched the same 1,176 unpartitioned outcomes. Times span the first
job start through the final result upload in each group, including archive handoff.
The common comparison job took another five seconds.

| Builds | Partitions | Seconds | Runner-minutes |
|---|---:|---:|---:|
| Independent | 1 | 255 | 4.25 |
| Independent | 2 | 171 | 5.28 |
| Independent | 3 | 185 | 8.07 |
| Archive | 2 | 260 | 6.65 |
| Archive | 3 | 211 | 6.80 |

Two independent builds saved 84 seconds for 1.03 extra runner-minutes in this sample.
Repeat with warm caches before routing required checks through partitions. The archive
includes a second round of runner setup, while three independent jobs cost nearly twice
as much as one. This experiment checks parity only. It does not manufacture a common
fingerprint or use a partition's results to supply the required gate.

In the [ordinary test job](https://github.com/Mkots/specknit/actions/runs/52413342554/job/162130561745),
the incremental selection invariant took 20.0 s, the three affected cases on declarations,
changes and mode parity took 9.1, 7.8 and 6.2 s, and the policy comparison took 8.7 s.
These are individual test durations under contention. They overlap.

## Why full runs of CI differ

The 13 full runs on `main` from 2026-12-29 to 2027-01-01 took between 363 and 746 seconds, 506 in the median. Most of the
spread comes from the computers of GitHub. Two runs half an hour apart had the same 1,324 tests and a warm cache:

| Job `execution evidence` | [Run 1](https://github.com/Mkots/specknit/actions/runs/52426623132) | [Run 2](https://github.com/Mkots/specknit/actions/runs/52430378954) |
|---|---:|---:|
| Build | 38 s | 48 s |
| Tests | 125 s | 245 s |
| Export of the coverage | 58 s | 74 s |
| `specknit verify --evidence` | 89 s | 147 s |
| Whole job | 361 s | 567 s |

So compare medians, never two single runs. A change of `.github/workflows/ci.yml` or a lock file also empties the caches,
which costs the build about 30 seconds more.

`specknit verify --evidence` read 3.5 GB of coverage on one core. Now all cores read it. `scripts/tasks/dogfood.sh` runs its long
checks at the same time.
