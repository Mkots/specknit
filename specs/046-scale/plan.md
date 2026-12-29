# Implementation Plan: Large repositories

**Branch**: `046-scale` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`benches/gate.rs` measures a generated workspace or a real project. What it shares with the test of the budget is in `tests/common/`.

The measurements named what to improve: `src/verify/` reads each report once, finds out once what became of a file, and looks up sources,
cases and tags by a key.

Issue 172 did the same for the commands outside of the gate. A generated feature showed which of them grew with the square of the change: the
order of tasks, the edge cases and scenarios, and the searches for items, links and tags in `review`, `impact` and `context`.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, which also holds the size Small against the budget

**Target Platform**: Linux for all columns. Elsewhere, the bytes read, the memory of the process and the cold start are missing

**Constraints**: CI measures no time. The output and the exit codes of all commands stay the same

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing is generated for users |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A run that was stopped says so, and the benchmark ends with 1 |
| IV. The user's text is safe | Pass. Real projects are only read |
| V. One binary, no scripts | Pass. The benchmark is not part of the product |
| VI. Focused and simple | Pass. Asked for in issues 107, 108 and 172. Nothing is kept between two runs |
| VII. Scope of responsibility | Pass |

## Decisions

### Count from outside

The gate runs once in the process of the benchmark, with an allocator that counts, and Linux says how many bytes were read. Both grow when
something is parsed again, without a counter in the code. Time and memory come from the real command.

A search through a list that allocates nothing is invisible to this. The profile with Callgrind shows it, and a counter would belong to the
change that replaces the search.

### Reviews from small copies

`specknit scenarios approve` traces the whole project for each scenario. A review only depends on the files of its module, so each one is
made in a copy with nothing else. If that were wrong, the reviews would be stale and the gate would fail.

### Small, not all sizes, in CI

It takes about a second. The larger sizes multiply the same work.

### Change what the profile shows

Issue 108 named the search in `Gate::tests`, which took 0.3 % of the time. Most of it went into reading the same reports for each entry of the
settings, into the age of all files for each report, and into parsing a test file for each of its tags. These three come first. The
searches that the issue names are replaced as well, because they are the next ones that grow with the square of the project.

### One memory for the reports of a command

`verify::reports::Reports` keeps what was read, by runner and file, until all entries of the settings are loaded. A source shares the results with it
instead of copying them. A report that cannot be used is kept as well, so each entry still says why.

### The state of a file belongs to what was tested

Whether a file changed depends on the content that a run tested, not on the report. Reports with the same fingerprint therefore share one list
of the files that differ. A report without one compares its own start with times that were read once.

### A workspace knows its directory

`TestSources::workspace` says where all files of a workspace are, so only the sources around a test file are asked about it. An adapter
that cannot say it is asked about every file, as before. The full search is still done for a tag that no source knows, because the message lists
all of them.

### The last file of a workspace

Tags come in the order of files and lines. Keeping only the last parsed file saves the repeated parsing without keeping all syntax trees.

### The order of tasks is computed, not stored

In a usual plan, almost every pair of tasks has an order, because of the phases and the missing `[P]`. `Order` keeps only the prerequisites and the
place of each task, and answers from them why one waits for another. What a person sees needs only the last tasks that lead to all others. A task
that is not free is looked at again when the task that it was found to wait for is done, and not in each wave.

`ready` and `graph` also ask whether tasks are ordered in a roundabout way, for which there is one bit for each pair. `waves` does not need it. A test
compares the result with a plain closure for every plan of four tasks.

### Shared files by their directories

Two tasks conflict if one names a path of the other one, or a directory above it. The tasks are kept by path and by each directory of the
path, so only those that can conflict are compared.

### What the counts cannot see

Searches that allocate nothing are not in the counts, which was so in `review`, `impact`, `context` and `scenarios`. Callgrind showed them, by a comparison of the
instructions of two sizes. The benchmark therefore times these commands as well.

## Project Structure

```text
benches/gate.rs           # the command
benches/README.md         # results, profile and budget of time
tests/common/scale.rs     # the workspaces
tests/common/measure.rs   # counts, time and memory
tests/scale.rs            # the budget of the counts, and how they grow
src/verify/reports.rs     # each report once
src/verify/freshness.rs   # each file once
src/verify/matching.rs    # the sources that can know a file
src/verify/source.rs      # the cases of a suite
src/verify/inspection.rs  # tags by ID
src/task_graph/order.rs   # who waits for whom, from the places of the tasks
src/trace/graph.rs        # items by ID
```

**Structure Decision**: next to the other helpers of the tests, because benches and tests use them.

## Complexity Tracking

No violations.

## Intermediate sizes

Use 100 packages with 4 or 10 modules and 50 tests per module for the 20k and 50k measurements.
Only the shape arithmetic runs in ordinary CI. Generate these workspaces on demand.
