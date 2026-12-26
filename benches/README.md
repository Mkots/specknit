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
| `large` | 200 | 10,000 | 100,000 | 2,000 |
| `stress` | 500 | 50,000 | 500,000 | 10,000 |

Each package has a report and an entry in `specknit.toml`. Every requirement has code and one tagged test, one in five has a reviewed
scenario, one package in four uses a shared helper, and some requirements rely on one of another package. All sizes pass the gate.

## Results

From 2026-12-26, with the changes of issue 108 on top of a7b702a (0.3.0 and later changes), on a virtual machine with 4 cores of an Intel Xeon at
2.3 GHz and 16 GB.

| Size | Run | Requirements | Reports | Files parsed | Read | Allocations | Heap | Memory | Cold | Warm |
|---|---|---|---|---|---|---|---|---|---|---|
| `small` | everything | 100 | 5 | 22 | 0.6 MB | 0.5 million | 1 MB | 15 MB | 0.12 s | 0.05 s |
| | one package changed | 20 | 1 | 42 | 3.9 MB | 0.4 million | 1 MB | 15 MB | 0.64 s | 0.57 s |
| | shared helper changed | 20 | 1 | 42 | 3.2 MB | 0.4 million | 1 MB | 15 MB | 0.61 s | 0.56 s |
| `workspace` | everything | 200 | 40 | 42 | 2.0 MB | 1.1 million | 2 MB | 17 MB | 0.16 s | 0.10 s |
| | one package changed | 5 | 1 | 82 | 5.3 MB | 0.8 million | 2 MB | 17 MB | 0.73 s | 0.61 s |
| | shared helper changed | 50 | 10 | 82 | 5.5 MB | 1.0 million | 2 MB | 17 MB | 0.78 s | 0.62 s |
| `medium` | everything | 1,000 | 50 | 202 | 9.4 MB | 5.3 million | 8 MB | 24 MB | 0.54 s | 0.46 s |
| | one package changed | 20 | 1 | 402 | 14 MB | 3.3 million | 8 MB | 24 MB | 1.0 s | 0.88 s |
| | shared helper changed | 240 | 12 | 402 | 12 MB | 4.5 million | 9 MB | 24 MB | 1.1 s | 0.96 s |
| `large` | everything | 10,000 | 200 | 2,002 | 92 MB | 53 million | 78 MB | 108 MB | 5.1 s | 4.7 s |
| | one package changed | 50 | 1 | 4,002 | 73 MB | 32 million | 84 MB | 115 MB | 5.2 s | 4.6 s |
| | shared helper changed | 2,500 | 50 | 4,002 | 89 MB | 44 million | 92 MB | 119 MB | 6.6 s | 5.5 s |
| `stress` | everything | 50,000 | 500 | 10,002 | 455 MB | 264 million | 376 MB | 468 MB | 36 s | 28 s |
| | one package changed | 100 | 1 | 20,002 | 394 MB | 158 million | 382 MB | 503 MB | 23 s | 22 s |
| | shared helper changed | 12,500 | 125 | 20,002 | 478 MB | 222 million | 418 MB | 521 MB | 30 s | 33 s |
| Turborepo example | everything | 3 | 3 | 6 | 0.5 MB | 0.05 million | 1 MB | 14 MB | 0.20 s | 0.17 s |
| this repository | everything | 437 | 3 | 345 | 41 MB | 39 million | 56 MB | 74 MB | 4.0 s | 3.4 s |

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

A run with a base also compares the texts of the requirements with that base since then, so the small sizes take longer than before.

## Where the time goes

Callgrind counted the instructions of a full gate of `medium`, 4.4 billion of them:

| Step | Share |
|---|---|
| **What tests rely on**, `inputs::Files::of_test` | **69 %** |
| of that, the search for configurations of Vitest and Playwright, `configs` | 32 % |
| Scenarios and reviews, `scenarios::of_feature` | 14 % |
| Source of the test behind each tag, `Declarations::at` | 13 % |
| Reading and parsing the specifications and tags, with the links, `Traced::load` | 9 % |
| Reports, their age, and the results behind each tag, `inspect_traced` | 5 %, before 79 % |

The steps contain each other in part. All of them grow with the project and not with its square: `large` has ten times the requirements of `medium` and
takes ten times as long. The next step to improve is what tests rely on, which looks for the same configurations again for each file.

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
