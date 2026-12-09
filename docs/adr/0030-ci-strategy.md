# ADR-0030: CI strategy: check the merge result once, on the server

- **Status:** accepted · **Version:** 6 · **Date:** 2026-11-30 (v6: decisions 16 to 18 and the
  amendment of decision 12: a retry for flaky tests, heads built but not tested, infrastructure errors
  apart from red results; approved by the Project Owner) · 2026-11-24 (v5: decision 15, a pulling runner on a
  VM of the development Mac, decided by the Project Owner) · 2026-11-19 (v4: decision 10, a newer push while a red batch is halved stops one half only; one tip per commit) · 2026-11-18 (v3: test selection, the full run of
  main as safety net, quarantine, documents lane, second runner assessed; decisions 11 to 14) ·
  2026-11-16 (v2: the server checks batches of waiting branches itself, decision 10) · 2026-11-12 (v1) · decided by the coordinating agent
  under the Project Owner's order of 2026-11-12 to research a better CI strategy and implement it
- **Related:** the server CI script, `scripts/check-pr.sh`, `CLAUDE.md` rule 6,
  Project Owner's decision of 2026-11-11: no paid GitHub features, CI on own machines

## Context

Measured on 2026-11-12, a change took 45 to 90 minutes from finished code to main, almost all of it
waiting:

- Every change was checked three times in full: by the agent that wrote it (`cargo test
  --workspace`, 15 to 20 minutes on the Mac, after a cold build in a fresh worktree), by the
  coordinator after merging main into it (about 10 minutes), and by the server CI (10 to 19 minutes).
- The server CI checked the branch tip, not what main would be after the merge, so its result did
  not replace the coordinator's check; after the squash merge it checked main's identical tree again.
- A full server run on 8 cores: clippy 2 to 3 minutes, building and linking the tests 6 to 12
  minutes, running 2,630 tests 2.5 to 4 minutes. The build is dominated by about 180 test binaries,
  155 of them one integration test file each (languages 29, core 25, database 24), each linked
  against the whole crate graph.

Sources: the "not rocket science rule" and merge queues (test the merge result before it lands;
[Graphite on bors and merge queues](https://graphite.com/blog/bors-google-tap-merge-queue)),
[Delete Cargo Integration Tests](https://matklad.github.io/2021/02/27/delete-cargo-integration-tests)
(one integration test binary per crate), [Fast Rust Builds](https://matklad.github.io/2021/09/04/fast-rust-builds.html),
[nextest: archiving and reusing builds](https://nexte.st/book/reusing-builds),
[Tips for faster Rust compile times](https://corrode.dev/blog/tips-for-faster-rust-compile-times/).

## Decision

1. **One full check per change, on the merge result.** The server CI checks every pushed branch as
   the merge of the branch into main's tip. A branch that does not merge cleanly fails at once.
   This is the check that decides a merge; nobody repeats it by hand.
2. **Passed trees are remembered.** Results are kept by commit and by tree. A tree that passed is
   not checked again, so main after a squash merge of a checked branch passes without a second
   run. A tree that differs from a passed tree only in documents (the commit that adds the pull
   request number to the changelog) gets the documents check alone.
3. **The author's check is the targeted one.** Before a commit, agents and the coordinator run
   `scripts/check-pr.sh`: format and lints for the whole workspace, tests of the changed crates and
   of the crates that depend on them. It finds most faults in minutes; the rest is the server's job.
4. **Main is still checked after every merge.** When main moved between a branch's check and its
   merge, the merged tree is new and gets a full run. That run is the safety net, not the gate; a
   red main is fixed first.
5. **Several ready branches may be checked as one.** The coordinator may push a branch `queue/<name>`
   that merges several ready branches; the server checks `queue/*` branches before the others.
   Merging those branches in the same order then gives a tree that already passed.
6. **Every step is timed.** The result line names the seconds per step (fmt, clippy, build, test,
   doctest, docs), so the next slow part is found from numbers.
7. **One integration test program per crate.** The files of `crates/X/tests/` are modules of one
   program `tests/it`; a file whose tests change process-wide state stays a program of its own
   (done on 2026-11-12, #578: 189 test binaries became 79, all 2,643 tests kept file and name).
8. **No compiler cache for the agents' worktrees on the Mac.** Measured on 2026-11-12 with sccache
   0.19.0 and two fresh worktrees: building all tests took 327 s while the cache filled and 295 s
   with it (654 hits, 717 misses, 389 calls that cannot be cached). The workspace's own crates and
   the linking are most of a cold build, and a cache helps neither enough; the targeted check
   (decision 3) and fewer test binaries (decision 7) shorten it instead. The server keeps its cache.

9. **Nothing waits for the check (2026-11-12, second step).** The author's check tests only the
   crates the change touches (`scripts/check-pr.sh --changed-only`; with a change in `crates/core`
   the dependents were 24 of 29 crates and the check took 24 minutes on the Mac). The author pushes
   and goes on with the next task. The merge script waits for the server's result of a
   pull request and merges it the minute it passed, so the time between "passed" and "merged" no
   longer depends on someone looking. On the server the check that decides a merge may be given
   priority over other builds (`env` beside the results).

10. **The server checks batches itself (v2, 2026-11-16).** With 13 pull requests waiting and 25 to
    30 minutes per full run the queue took hours. When the next commit is a branch, the server takes
    up to four waiting branch tips of its class (`FERRIS_IDEA_CI_BATCH`, default 4; 1 switches batches
    off): branches that change documents only and the others are never mixed, the order is the one
    of decision 5 and the script's head (documents first, `queue/*`, newest tip first). The tips are
    merged one after the other onto main's tip, and the merge of all gets one check, as strict as a
    single one (the scope follows from everything the batch changes). A tip that does not merge with
    the ones before it is left out and waits for a later round; a tip that does not merge into main
    alone is checked alone and fails as before.
    - **Green:** each member gets its own result `success … batch=<id> members=<sha,…>`, so the merge
      script merges each pull request by itself as before. The batch's tree counts as passed
      (decision 2).
    - **Red:** the batch is halved and each half checked again, down to the tip that fails alone;
      only that tip gets `failure`. A half that passes gives its members `success` for that half.
      When both halves pass but the whole failed (two branches that fail only together), the second
      half gets no result and is checked again on main's next tip, so after the first half is merged
      it is checked on top of it.
    - **Newer push:** a newer push of any member stops the batch (as it stops a single check,
      `superseded` for that member); the others keep no result and wait for the next round. While a
      red batch is being halved, a newer push stops only the half with that member; the other half
      is still checked to its result, so a red tip does not go into the next batch again (2026-11-19,
      after two such repeats cost half an hour each). A commit under two refs (a branch and its
      `queue/` copy) is one tip.
    - **Cost and limit:** a green batch of four needs one run instead of four; one red tip among
      four needs at most five runs (the whole, two halves, two quarters), so batches pay while most
      branches pass, which is the usual case after the author's check (decision 3). A member is not
      checked on main alone. A pull request merged after the others of its batch is checked again
      as part of main (decision 4), which remains the safety net.
    A self-test of the server CI script checks a green batch, a red tip in the middle and a
    conflict on a throw-away remote. The running service is switched to a new copy of the script by hand after
    the merge, as for every change of it.

11. **The server tests what the change can reach (v3, 2026-11-18).** A check of full scope still
    runs format and lints for the whole workspace, but builds and tests only the crates the change
    touches and the crates that depend on them, the same selection as the author's check
    (`scripts/ci-select.py`, shared with `scripts/check-pr.sh`). A branch or batch is compared with
    main's tip, main with the last main checked. The whole workspace is tested when the change
    touches the root `Cargo.toml`, `.cargo/`, `.config/`, `vendor/`, the shared `tests/`
    folder, a build script or a file the selector cannot place. A change of `Cargo.lock` (since
    2026-12-02) selects the crates that reach a changed package in the old or the new lock file,
    through any dependency (`scripts/ci_select_test.py` checks that no such crate is missed); a lock
    file the selector cannot read still tests the whole workspace. A change no crate reads (`scripts/`,
    `.github/`, …) gets format, lints and the documents check (scope `lint`). The result line names
    the scope `selective` and `selected=<n>/<all>`, so a selected pass is never mistaken for a full
    one; a tree that passed its selection counts as passed (decision 2). The selector that runs is
    the copy installed on the server from main, never the branch's own.
12. **A full run of main is the safety net of the selection (v3).** At least once an hour, when main
    moved since its last full run, the server runs the whole workspace on main's tip, ahead of the
    waiting branches. A fault the selection missed (a test that reads a file outside its crate
    without the selector knowing, such as the Markdown files below `docs/` that one formatter test
    reads) is found there within the hour, instead of blocking every pull request meanwhile.
13. **Flaky tests go into a quarantine, with a reason (v3).** `scripts/ci-quarantine.txt` lists
    nextest filters, each with the reason, the date and the issue that owns the fix; an entry
    without them fails the documents check and the server's check. Listed tests are left out of the
    run that decides a merge, run after it on their own and reported
    (`quarantine=<entries>:passed|failed`), never blocking. The list starts empty; a test that fails
    every time is a fault to fix, not a flaky test.
14. **Documents do not wait for builds (v3).** A branch whose merge into main changes documents only
    is checked by a second loop beside the main one, in a worktree of its own; the check needs no
    build, so it no longer waits behind a full check of up to half an hour.

15. **A second runner pulls work; the server stays the coordinator (v5, 2026-11-24).** The Project
    Owner decided to add a virtual Linux machine (aarch64) on the development Mac as a runner and
    approved the one SSH path it needs. The runner pulls; the server never connects to it. On the
    server, a dedicated account without a password logs in only with the runner's key, only from
    the Mac's private-network address, and its only program is a gate. The gate accepts three
    commands: ask for work, hand in a result for a commit, and fetch from the server's own CI clone
    (read-only, so the runner needs no credential of the code host). It runs the server's CI script
    as the build user through sudo rules that allow exactly these command lines.
    - **Leases.** The server hands a waiting branch tip (not main, not a documents-only branch) with a
      lease, and only while its own loop is busy; the loop records what it checks and skips leased
      tips, both under one lock, so a tip is never checked twice. A lease expires (two hours by
      default); the tip then waits for the server again, and a late result is refused.
    - **Results.** The server writes the runner's result only for a held lease, after checking every
      field, and appends `runner=<name> arch=<arch>` itself; the format and its first word stay as
      they were, so the merge scripts read it unchanged. A result from the runner does not mark its
      tree as passed (decision 2): main after the merge is checked by the server again.
    - **Scope.** The runner checks with the same script from main, on the same merge and with the
      same selection, but takes documents, lint and selective checks only; a full check is declined
      unless the server lists it. It has the server's toolchain version but not its live-test tools,
      so live tests return early there and are counted in the result line. Decision 12 (the full run
      of main on the server) is the safety net for that gap.
    - **Why not the rejected designs.** Pushing work into the Mac would open the Mac to the server; a
      shared results folder would let the runner write what the merge scripts trust. The gate keeps
      the server the only writer and the runner's account without a shell.

16. **A failed test runs once more; a pass on the retry is flaky, not red (v6, 2026-11-30).** On
    2026-11-30 two timing-flaky tests (a Java method-reference test and a latency budget) failed
    batches of two hours; halving then checked each pull request alone, main went red on the flake,
    and the merge queue held every code merge for a day, because main must be green. The `ci` profile
    of `.config/nextest.toml` now retries a failed test once (`retries = 1`). A test that passes only
    on its retry does not fail the check: the result line names it (`flaky=<tests>`), the server keeps
    a running list beside its results with each flaky run, and a test flaky three times in seven days
    is named as `quarantine-candidates=<test:count>` in every result line until someone files the
    issue and enters it in the quarantine (decision 13). A test that fails twice fails the check as
    before. Commit statuses end in the merge queue's words: `failed=<n>` for tests red on every try,
    `hard=1` for another red step, `flaky=<tests>`; infrastructure is the state `error`, with
    "sccache" or "timed out" where that was the reason. The policy stays: flaky tests are fixed; the retry only keeps one timing fault from
    stopping every merge.

17. **A pull request's head is built, its merge result is tested (v6).** The server tested every head
    of a pull request and then the merge queue's merge result (`schleuse/probe/<n>`) again, and the
    queue counts only the merge result. Now only main, `schleuse/probe/*`, `queue/*` and the merge
    queue's rechecks of a red main (`schleuse/recheck/*`: main's exact tree with main as parent,
    always a full run, never cached, batched or handed to a runner) run the tests. Merge results go
    first in the merge queue's order (oldest commit first), probes of urgent fixes (a line
    `Priority: hotfix` or `Priority: fixes-main` in the probe's commit message) before rechecks, and
    rechecks before the other probes.
    Any other branch gets format, lints, the build of the tests its change selects (decision 11) and
    the documents check; the build also warms the server's build folder for the merge result. Its
    result line starts with `built`, not `success`, so no merge script takes it for a tested commit
    (the merge script waits for the merge instead), its commit status says "lint and
    build passed; tests run on the merge result", and its tree is not recorded as passed (decision
    2). A head whose check would not run tests anyway (documents, lint) is checked as before, and the
    documents lane (decision 14) is unchanged. Batches (decision 10) never mix heads with commits
    that are tested. `FERRIS_IDEA_CI_HEAD_TESTS=1` in the server's settings tests heads again.

18. **Infrastructure errors are not red (v6).** A step that fails for a reason outside the code is
    checked once more at once: the compiler cache exiting with 254 without a compiler error (the
    retry then runs without the cache), the OOM killer (counted for the service's control group), the
    step's time limit, a missing tool or a full disk. When the second run fails for such a reason
    too, the result is `error … infra=<reason>` and the commit status `error`, not `failure`; a red
    batch is not halved for it. A disk below the server's free-space limit first loses the server's
    own build folder when that is enough, instead of the check waiting for other services to free
    space (on 2026-11-29 it waited for three and a half hours).

    **Decision 12, amended (v6).** The full run of main stays at least hourly once main moved, after
    the waiting commits and at most three intervals later. A red full run names the merges since the
    last green full run of main (`since-green=#N,…`, with their subjects in the log), so the merge
    that broke it is found without bisecting by hand.

## Measurements

- First run of the new script, main at `456787b8`, with other builds running on the server
  (load 9 to 16 on 8 cores): 928 s; fmt 49, clippy 220, build 444, test 172, doctest 31, docs 6.
- Runs on the merge result before the test programs were joined: 829, 940 and 1079 s (build 450
  to 621 s).
- After (#578): the branch's run took 515 s; fmt 17, clippy 72, build 256, test 136, doctest 30,
  docs 2. Building the tests after a change in `crates/core`, warm build folder: 234.5 and 240.1 s
  before, 166.9 and 143.7 s after, under the same load.
- In use on 2026-11-12: main after a squash merge of a checked branch passed as `cached` in 0 to 1 s
  (five times), a documents-only change in 2 to 10 s.
- 2026-11-30 (before v6): full runs took 1,994 to 3,199 s, of which the tests 1,238 to 1,916 s
  (4,732 tests, 7,293 s of test time on 8 cores; the 45 slowest start a Java, Kotlin, TypeScript or
  Rust language server). Every probe carrying a roadmap fragment ran in full: the selector installed
  on the server was older than the roadmap fragments and could not place those files (decision 11 says the
  installed copy follows main; it had not been reinstalled). Installing the current copy makes such
  probes selective again.
- The build of 7,831 s (2026-11-26) was on the runner VM, not the build server, and its step time
  limit of 7,200 s did not end it: the VM's clock went on while the VM itself did not run, so the VM
  was paused (the development Mac asleep or busy). The same probe built in 1,143 s on the VM the same
  evening and in 200 to 750 s on the server. Nothing on the server (cache, disk, parallel jobs)
  caused it.

## Consequences

- A change is checked in full once instead of three times; main's run after a squash merge takes
  seconds when main did not move in between.
- A fault in a crate the change does not touch is found by the server, some minutes later than
  before, and before the merge as before.
- The server is a single point: when it is not reachable, the full check runs on the Mac
  (`cargo test --workspace`) as before 2026-11-12.
- Security: nothing new is exposed. The check still runs as the unprivileged build user from the
  server's own clone, with the script installed from main by hand, never from the branch under test.

## Second runner on the shared host (assessed 2026-11-18, not set up)

A second host of the project's own was checked as an additional, constrained runner (4 cores,
7.7 GB, shared with production services). It cannot take a check that decides a merge:

- It has no C compiler, and installing system packages there is out of bounds. Most workspace
  crates build C code (vendored OpenSSL, bundled SQLite and DuckDB): measured from `cargo
  metadata`, 25 of 29 crates need it, and a change of any of the other four reaches crates that do,
  except one crate without dependents. The workspace lints need every crate.
- What it could run (format, the documents check) takes seconds and is covered by decision 14.
- The private network carries no connection between the two servers, and their SSH accepts the
  administration account only; a pulling runner needs both opened, which is the Project Owner's
  decision.

A virtual Linux machine on the development Mac was not set up then: an ARM machine without the
server's live-test tools passes checks with less coverage than the server. The Project Owner decided
on 2026-11-24 to add it with that gap named (decision 15).

## Not decided here

The shared host as a runner (above). Batches of more than four tips, and choosing a batch's size from
the load. Full checks on the VM runner (possible by setting, not switched on).
