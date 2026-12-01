# Tests: what exists, the policy, how to run them

What the automated test suite of Ferris IDEA holds, the rule that new functionality comes with
tests, and the evidence that the rule is kept. Numbers were measured on `main` at commit
`6a7b8dee`, 2026-12-01, unless a date is given. How branches are checked before a merge:
[CHECKS_AND_SELFTEST.md](CHECKS_AND_SELFTEST.md).

## The policy

- **Every acceptance criterion has a test.** Code is written against a specification in
  `docs/specifications/`; each acceptance criterion of a specification is mapped to the test that
  proves it in [TRACEABILITY.md](../specifications/TRACEABILITY.md)
  ([CONTRIBUTING.md](../../CONTRIBUTING.md), rule 5). A change that adds or changes behaviour adds
  its rows there (new rows as fragments in `docs/specifications/traceability.d/`).
- **Bug fixes come with a regression test** in practice; the evidence is below.
- **No change is merged with a failing check.** Format (`cargo fmt --check`), lints
  (`cargo clippy --workspace --all-targets -- -D warnings`) and the tests run on every change; the
  whole workspace is tested on the change merged into `main`'s tip before it is merged.
- **A green run states its limits.** Tests that need an external tool (a language server, a debug
  adapter, a database server) return early without it and are reported as skipped, so a run without
  those tools does not prove them.

## What the suite holds

| Kind | Where | Size |
|---|---|---|
| Unit tests | `#[cfg(test)]` modules beside the code in `crates/*/src/` | 586 source files with a test module |
| Integration tests per crate | `crates/*/tests/` | 398 test files |
| Functional tests from outside, one module per feature row | `tests/functional/`, through the `ferris-idea` binary, MCP over stdio and HTTP ([FUNCTIONAL_COVERAGE.md](../research/FUNCTIONAL_COVERAGE.md)) | 55 of 57 feature rows covered; 2 have a named reason |
| Window tests | `#[gpui::test]` tests and the window self-test, which drives the real window | 413 `#[gpui::test]` functions |
| Fuzz targets | `crates/hardening` (stable driver) and `fuzz/` (cargo-fuzz) ([HARDENING.md](HARDENING.md)) | 18 targets in `crates/hardening`, 5 in `fuzz/` |
| Soak test | a long session of `ferris-idea mcp` ([HARDENING.md](HARDENING.md)) | nightly |
| Performance budgets | `crates/bench/budgets.toml` (SPEC-0260) | measured budgets with a limit each |

All test functions together: **5,222** (`#[test]` 4,086, `#[tokio::test]` 723, `#[gpui::test]` 413),
counted as test attributes in `crates/` and `tests/`; 9 carry `#[ignore]` because they need a real
external system and run on request. [TRACEABILITY.md](../specifications/TRACEABILITY.md) maps
acceptance criteria to tests in about 3,000 rows.

The last recorded full run of the workspace on Linux: 3,703 passed and 32 skipped
(2026-11-15, [QG-1-REPORT.md](../quality/QG-1-REPORT.md)); the suite has grown since.

## Evidence that tests are added with changes

- Of the 45 commits on `main` from 2026-10-01 to 2026-12-01 that name a fix and change Rust code,
  42 add or change a file in a `tests/` folder; inline `#[cfg(test)]` changes are not counted, and
  the other 3 were not examined further (`git log --since=2026-10-01 -i --grep=fix --name-only`).
- Every merged change that adds behaviour adds rows to
  [TRACEABILITY.md](../specifications/TRACEABILITY.md) (`scripts/traceability.sh check` runs in
  `scripts/check-docs.sh`).

## Statement coverage

Measured on 2026-12-01 at commit `6a7b8dee` with `cargo llvm-cov` 0.9.2 (line coverage, LLVM
source-based instrumentation) for the seven crates whose tests need no window and no external tool.
Their 915 tests passed; the table counts the lines of each crate's own source:

| Crate | Lines covered |
|---|---|
| `ferris-idea-core` | 92.0 % (37,885 of 41,185) |
| `ferris-idea-editor` | 97.7 % (6,285 of 6,435) |
| `ferris-idea-vcs` | 93.2 % (6,056 of 6,500) |
| `ferris-idea-http` | 94.1 % (2,894 of 3,074) |
| `ferris-idea-pairing` | 88.9 % (2,452 of 2,757) |
| `ferris-idea-vault` | 89.3 % (1,006 of 1,126) |
| `ferris-idea-formats` | 81.6 % (659 of 808) |
| **These seven crates** | **92.5 % (57,237 of 61,885)** |

The other 27 crates are **not measured**. The largest of them (`workbench`, `languages`, `mcp`,
`database`) are tested largely through the window self-test and against language servers, debug
adapters and database servers, which an instrumented run without those tools would not reach; their
coverage is unknown, so no figure is claimed for the whole workspace.

```sh
cargo llvm-cov -p ferris-idea-core -p ferris-idea-editor -p ferris-idea-vcs -p ferris-idea-http \
  -p ferris-idea-formats -p ferris-idea-pairing -p ferris-idea-vault --summary-only
```

## How to run them

```sh
cargo test --workspace                    # everything; tests without their external tool are skipped
cargo test -p ferris-idea-core            # one crate
scripts/check-pr.sh --changed-only        # the check before a commit
scripts/functional.sh                     # the functional tests from outside
scripts/fuzz.sh smoke 60                  # every fuzz target for a minute
```

A cold run of the whole workspace takes 15 to 20 minutes on a Mac. Language servers, debug
adapters and database servers are not bundled (see [CONTRIBUTING.md](../../CONTRIBUTING.md),
"Checks").
