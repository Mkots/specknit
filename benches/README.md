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

From 2026-12-26, at commit 397bdd4 (0.3.0 and later changes), on a virtual machine with 4 cores of an Intel Xeon at 2.3 GHz and 16 GB. Other
programs ran at the same time for `large` and `stress`, so take their times as rough: two more runs of the full gate of `large` took 164 and 179 s.

| Size | Run | Requirements | Reports | Files parsed | Read | Allocations | Heap | Memory | Cold | Warm |
|---|---|---|---|---|---|---|---|---|---|---|
| `small` | everything | 100 | 5 | 22 | 1.4 MB | 0.6 million | 1 MB | 14 MB | 0.09 s | 0.06 s |
| | one package changed | 20 | 1 | 42 | 2.6 MB | 0.4 million | 1 MB | 14 MB | 0.37 s | 0.30 s |
| | shared helper changed | 20 | 1 | 42 | 2.1 MB | 0.4 million | 1 MB | 14 MB | 0.38 s | 0.30 s |
| `workspace` | everything | 200 | 40 | 42 | 19 MB | 3.8 million | 3 MB | 16 MB | 0.50 s | 0.45 s |
| | one package changed | 5 | 1 | 82 | 4.3 MB | 0.7 million | 2 MB | 16 MB | 0.45 s | 0.35 s |
| | shared helper changed | 50 | 10 | 82 | 6.1 MB | 1.1 million | 2 MB | 16 MB | 0.50 s | 0.40 s |
| `medium` | everything | 1,000 | 50 | 202 | 113 MB | 22 million | 12 MB | 27 MB | 2.8 s | 2.7 s |
| | one package changed | 20 | 1 | 402 | 10 MB | 2.9 million | 8 MB | 22 MB | 0.70 s | 0.54 s |
| | shared helper changed | 240 | 12 | 402 | 22 MB | 5.0 million | 8 MB | 23 MB | 0.92 s | 0.80 s |
| `large` | everything | 10,000 | 200 | 2,002 | 4,051 MB | 696 million | 108 MB | 140 MB | 155 s | 141 s |
| | one package changed | 50 | 1 | 4,002 | 54 MB | 28 million | 77 MB | 103 MB | 4.9 s | 4.2 s |
| | shared helper changed | 2,500 | 50 | 4,002 | 571 MB | 82 million | 79 MB | 106 MB | 18 s | 15 s |
| `stress` | everything | not completed within 300 s | | | | | | 460 MB | | |
| | one package changed | 100 | 1 | 20,002 | 280 MB | 139 million | 363 MB | 448 MB | 39 s | 42 s |
| | shared helper changed | 12,500 | 125 | 20,002 | 6,538 MB | 722 million | 372 MB | 461 MB | 199 s | 195 s |
| Turborepo example | everything | 3 | 3 | 6 | 0.0 MB | 0.04 million | 1 MB | 13 MB | 0.03 s | 0.01 s |
| this repository | everything | 374 | 3 | 295 | 47 MB | 50 million | 68 MB | 82 MB | 4.0 s | 3.6 s |

**The columns.** "Everything" is `specknit gate`, the others `specknit gate --base main`. Files parsed are those that tests rely on, on both sides if there is a
base. Read, allocations and heap are counted for one evaluation and do not depend on the computer. Memory is that of the process. Cold is a
start after the system forgot all files, which only root on Linux can ask for, and warm is the median of up to five runs after it. specknit
keeps nothing between two runs, so the difference is only the disk.

**What did not finish.** The full gate of `stress` was stopped after 300 s, and used 460 MB until then. It reads each of its 500
reports 500 times. With a base, `stress` finishes.

## Where the time goes

Callgrind counted the instructions of a full gate:

| Step | `medium` | `large`, one entry |
|---|---|---|
| **Reading reports**, `verify::reports::load` | **67 %** | part of the rest |
| **Age of the files**, `verify::freshness::outdated` | 4 % | **52 %** |
| Test and result behind each tag, `inspect_tag` and `matching::select` | 8 % | 21 % |
| What tests rely on, `inputs::Files::of_test` | 14 % | 15 % |
| Scenarios and reviews, `scenarios::of_feature` | 4 % | 8 % |
| Reading and parsing the specifications and tags, with the links, `Traced::load` | 2 % | 2 % |

A full `large` run is too long for Callgrind. Its table is from the same workspace with a single entry `[[verify.reports]]` for all packages, which
gives the same verdict in 25 s instead of about 150 s. So five sixths of the time of `large` are the first step, and the table
divides the rest.

1. **Reports are read once for each entry.** With an entry for each package, which `--base` needs, 50 reports are read 2,500 times, and 200
   reports 40,000 times. Each time, the JSON is parsed twice. The work grows with the square of the packages.
2. **The age of the files is checked again for each report,** and each time every file is compared with the paths of all reports: reports ×
   files × reports. With one entry for all packages, this is the largest step.
3. **Tests are found again for each tag.** `matching::select` runs twice for each one, and goes through all cases of a source.
4. **The search for the tag of each link in `Gate::tests`,** which issue 108 names, is not among them: with 10,000
   requirements and 10,000 tags, it takes 0.3 % of the profiled run.
5. **Walking the links between requirements** once from all of them takes 17 ms in `large`. With a base, most of the time of `medium` goes into following
   imports on both sides (52 %) and tracing twice.

## The budget

| Size | Full gate | With a base, one package | Today |
|---|---|---|---|
| `medium` | 5 s | 1 s | within |
| `large` | 30 s | 10 s | the full gate takes five times as long |
| `stress` | none | 60 s | about there. A full gate is out of reach until reports are read once |

Nothing checks these times, because computers differ. `tests/scale.rs` checks the counts of `small` in CI, see
[the specification](../specs/046-scale/spec.md). If it fails, find out why the gate does more than before. Raise the budget there only together with the reason.

## Repeat the profile

```sh
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release
valgrind --tool=callgrind path/to/specknit gate --json   # in a project
callgrind_annotate --auto=no --inclusive=yes callgrind.out.*
```
