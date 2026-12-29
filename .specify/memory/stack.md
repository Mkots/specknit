# Technology Stack

What specknit uses today, and where to verify it. The manifests have the versions. `specknit stack` shows them.

## Platform

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Language | Rust, with a minimum version | [`rust-version`](../../Cargo.toml), [`edition`](../../Cargo.toml), [job `msrv`](../../.github/workflows/ci.yml) | — |
| Command line | clap | [`clap`](../../Cargo.toml), [arguments](../../src/cli/args.rs) | — |

## Requirements

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Tracing | flashtrace, pinned to an exact version | [`flashtrace`](../../Cargo.toml), [use](../../src/trace) | [Constitution](constitution.md#technical-constraints) |
| Signatures of approvals | Minisign | [`minisign`](../../Cargo.toml), [use](../../src/approval) | — |

## Test results

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| JavaScript and TypeScript test discovery | oxc, pinned to an exact version | [`oxc_parser`](../../Cargo.toml), [use](../../src/runners/js_tests), [review inputs](../../src/inputs/javascript) | [ADR-0003](adr/0003-read-javascript-and-typescript-with-oxc.md) |
| Report format of the reporters | JSON with a schema of our own | [schema](../../schemas/test-report.v1.schema.json), [reader](../../src/runners/specknit.rs) | [ADR-0002](adr/0002-own-the-format-of-test-reports-and-write-it-with-official.md) |
| Reporters for Vitest and Playwright | TypeScript on Node.js | [`engines`](../../packages/vitest/package.json), [`@mkots/specknit-vitest`](../../packages/vitest/package.json), [`@mkots/specknit-playwright`](../../packages/playwright/package.json), [`@mkots/specknit-reporter-sdk`](../../packages/reporter-core/package.json) | [ADR-0002](adr/0002-own-the-format-of-test-reports-and-write-it-with-official.md) |
| What a run tested | Git, by the IDs of files | [reading](../../src/git.rs), [comparison](../../src/verify/freshness.rs), [reporters](../../packages/reporter-core/src/environment.ts) | [ADR-0006](adr/0006-tell-what-a-run-tested-with-git.md) |
| Rust test discovery | syn | [`syn`](../../Cargo.toml), [use](../../src/runners/rust_tests.rs) | — |

## Coordination

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Claims of tasks | Git, a branch of the remote | [remote](../../src/remote), [format](../../src/ledger) | [ADR-0014](adr/0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md) |
| Signatures of claims and of reviews | SSH, checked by `ssh-keygen` | [use](../../src/ssh/mod.rs) | [ADR-0014](adr/0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md), [ADR-0019](adr/0019-sign-the-verdict-about-a-change-in-a-file-of-the-change.md) |

## Reports

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| HTML | MiniJinja | [`minijinja`](../../Cargo.toml), [templates](../../assets/reports) | — |

## Website

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Static site | Astro | [`astro`](../../site/package.json), [settings](../../site/astro.config.ts) | [ADR-0004](adr/0004-build-the-website-with-astro.md) |
| Documentation | Starlight | [`@astrojs/starlight`](../../site/package.json), [loader](../../site/src/content.config.ts) | [ADR-0005](adr/0005-publish-the-documentation-with-starlight.md) |
| Tests of the page | Playwright, axe | [`@axe-core/playwright`](../../site/package.json), [settings](../../site/playwright.config.ts) | — |
| Analytics, after consent | Google Analytics | [tag](../../site/src/components/Consent.astro) | — |
| Hosting | GitHub Pages | [workflow](../../.github/workflows/site.yml) | [ADR-0004](adr/0004-build-the-website-with-astro.md) |

## Development and delivery

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Tools and tasks | mise | [`min_version`](../../mise.toml), [checksums](../../mise.lock) | — |
| Tests | cargo-nextest | [`cargo-nextest`](../../mise.toml) | — |
| Property tests | proptest | [`proptest`](../../Cargo.toml), [use](../../tests/invariants/incremental.rs) | — |
| Terminals in tests | rustix | [`rustix`](../../Cargo.toml), [use](../../tests/common/terminal.rs) | — |
| CI and releases | GitHub Actions | [workflows](../../.github/workflows) | — |
| Workspace of the npm packages | pnpm | [`packages`](../../pnpm-workspace.yaml), [`packageManager`](../../package.json) | — |
| Build and tests of the npm packages | tsdown, Vitest | [`tsdown`](../../package.json), [`vitest`](../../package.json), [settings](../../vitest.config.ts) | — |
| Distribution | npm packages with the executables | [targets](../../npm/targets.mjs) | — |
