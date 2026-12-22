# ADR-0046: Version 2.0 — conditions, beta, compatibility and support

- **Status:** accepted · **Version:** 2 · **Date:** 2026-12-22 · ROADMAP M29. The frame was agreed
  with the maintainer on 2026-12-22: minor versions until M10–M20 and M25 are done, then a 2.0 beta,
  then 2.0 once the hand tests on real devices passed, self-hosting is proven on a fresh machine and an
  upgrade guide exists.
- **Related:** [STABILITY.md](../STABILITY.md) (what stays stable),
  [ADR-0021](0021-ferris-idea-file-formats.md) (file formats),
  [ADR-0026](0026-session-protocol-window-and-serve.md) (session protocol),
  [ADR-0037](0037-capability-registry.md) (capability ids),
  [ADR-0044](0044-identity-and-audit.md) (identity, audit, encryption at rest),
  [ADR-0045](0045-operating-model-self-host-and-provider.md) (self-hosting, twelve months' notice),
  [UPGRADING.md](../UPGRADING.md) (draft of the upgrade guide)

## Context

Version 1.0 stood for two workflows on one computer. Since then Ferris IDEA has gained parts that
are still Experimental or In progress: agents working side by side, a self-hosted server, a browser
client, paired phones. People need to know when they can rely on those parts too.

Three facts limit the plan:

1. **No interface can be removed yet.** The register of announced removals is empty
   (`crates/operations/src/deprecation.rs`). The older capability ids answer until 2027-06-07 or
   2027-06-14 at least.
2. **Going back is the weak spot.** Version 1.x refuses a settings file of a newer format. A `.bak`
   is kept once and never replaced, so it can be missing for a later format change
   ([SPEC-0303](../specifications/SPEC-0303-ferris-idea-file-formats.md) behaviour 15). A self-hosted
   server refuses a people store older than its key store remembers
   ([SPEC-0385](../specifications/SPEC-0385-identity-and-audit.md) behaviour 47). An export can be
   made on the command line, but not yet imported there.
3. **The release tools know final versions only.** `scripts/version.py` accepts `X.Y.Z`, and the
   Release workflow builds a draft for `2.0.0-beta.1` but refuses to publish it.

The project has no telemetry (ADR-0007), so the length of a beta alone proves little. The evidence
has to come from tests, named runs and reports.

## What others do

Read on 2026-12-22.

| Source | Practice | What 2.0 takes from it |
|---|---|---|
| [Semantic Versioning](https://semver.org/) | incompatible change only in a major version; deprecation in an earlier minor; `-beta.1` < `-rc.1` < final | version names; a major version does not have to break anything |
| [Rust release channels](https://doc.rust-lang.org/book/appendix-07-nightly-rust.html) | about six weeks of beta; a fix goes to the main branch first, then to the beta | the order of fixes; a beta of weeks, not days |
| [Rust editions](https://doc.rust-lang.org/edition-guide/editions/index.html) | incompatible changes are opt-in, old and new work together, migration is mostly automatic | files of 1.x and 2.0 work side by side in one project |
| [Zed channels](https://zed.dev/faq) | a week in Preview, then the same commit becomes Stable | the final version is the last candidate, not a new build of newer code |
| [VS Code endgame](https://github.com/microsoft/vscode/wiki/Running-the-Endgame) and [release process](https://github.com/microsoft/vscode/wiki/Release-Process) | tests on a release branch; a strict bar for late fixes, data loss and security among the reasons | release branch and a short list of blocker classes |
| [JetBrains IDE folders](https://www.jetbrains.com/help/idea/directories-used-by-the-ide-to-store-settings-caches-plugins-and-logs.html) | each major version has its own settings folder | a beta can be tried without touching the settings of 1.x |
| [GitLab maintenance policy](https://docs.gitlab.com/policy/maintenance/), [upgrade planning](https://docs.gitlab.com/update/plan_your_upgrade/) and [upgrade paths](https://docs.gitlab.com/update/upgrade_paths/) | security fixes for the two previous monthly versions; back up data, configuration and secrets, and test the way back; required stops | a small support promise; restore is tested; no required stop on the way to 2.0 |
| [OpenSSF Baseline](https://baseline.openssf.org/versions/2025-10-10) | a security assessment; signed release or manifest; an SBOM with compiled files; support period and its end stated | conditions 6 and 8 |
| [SLSA 1.2](https://slsa.dev/spec/v1.2/build-track-basics), [GitHub attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations) | signed provenance from a hosted build is level 2 | the Linux files aim at level 2; the macOS file does not reach it and says so |
| [W3C accessibility statements](https://www.w3.org/WAI/planning/statements/) | commitment, the standard applied, a contact | content of the statement; known gaps are added |

## Decision

### 1. What 2.0 stands for

**With 2.0, Ferris IDEA is one development environment on your desktop, on a server you run
yourself, in the browser and on your phone, for you and the agents you choose.** You can rely on
these parts as you could on the desktop alone since 1.0. The version number marks that wider
promise. It does not mark a break: every documented stable interface of 1.x keeps working.

### 2. Conditions for 2.0

All eight must hold. Each has one kind of proof, linked from the changelog section of 2.0.
Cost: *small* is below 400 changed lines, *medium* up to about 1,500, *large* above.

- [ ] **C1 Scope.** Every item of M10 to M20 and of M25 is ticked with evidence. *Proof:*
  `ROADMAP.md` on the commit of the first beta. *Cost:* large; it is the remaining work of those
  milestones. An item moved elsewhere counts as moved only with a dated decision.
- [ ] **C2 Real devices.** Hand tests 224 to 229 passed on a real iPhone and a real Android phone,
  and pairing from a second computer passed
  ([SPEC-0376](../specifications/SPEC-0376-pair-a-device-from-the-window.md) AK-7). A simulator run does not
  count here. *Proof:* the entries in the hand-test log with device,
  system version and build; the pairing entry is still to be written. *Cost:* small in code, one or
  two sessions by a person, one Android phone.
- [ ] **C3 Self-hosting works from the public documentation alone.** On a fresh Linux machine that
  has never seen the project, the released server archive is installed, upgraded from one 2.0
  pre-release to the next and restored from its backup, using nothing but the published guide. It
  then runs for 14 days in a row with at least two accounts in use. *Proof:* a public workflow that
  repeats install, upgrade and restore on a GitHub-hosted machine for every pre-release; a hand-test
  entry for the 14 days with versions, system and every problem met; the voluntary reports of
  section 9, if there are any. *Cost:* medium.
- [ ] **C4 Upgrade and way back.** The tests of section 5 pass for the last 1.x version, and
  [UPGRADING.md](../UPGRADING.md) is no longer a draft. Someone who did not write it follows it once on
  each supported desktop system and once on a server. *Proof:* the test names, and a hand-test
  entry. *Cost:* medium to large; the snapshot, the import and the restore do not exist yet.
- [ ] **C5 No open blocker.** No open issue belongs to a blocker class of section 4, and the last
  release candidate has stood for its full time. *Proof:* the issue query and the date of the
  candidate, named in the release notes. *Cost:* time.
- [ ] **C6 Security review.** The [security assurance case](../architecture/SECURITY_ASSURANCE.md)
  covers the self-hosted server, browser client, sign-in, pairing, relay and mobile apps. Each was
  reviewed by a reviewer who did not write it. No critical or high finding is open, and
  `cargo deny check advisories` passes. *Proof:* the updated page with date, commit and finding count.
  *Cost:* medium, plus the fixes. This is an internal review; the documentation keeps saying that
  there was no independent one.
- [ ] **C7 Speed.** Every budget of
  [SPEC-0260](../specifications/SPEC-0260-performance-budgets.md) holds on the release candidate, and
  no metric is slower than in the last 1.x version by more than its tolerance. *Proof:* both
  measurements, taken on the same quiet machine. *Cost:* small.
- [ ] **C8 Release files and statements.** Every program file people download has a checksum in the
  attested list and an SPDX SBOM. The files built by the Release workflow have build provenance. An
  accessibility statement names the standard, the gaps and a contact. `SECURITY.md` names the
  support period of 1.x. *Proof:* a check in the Release workflow that refuses a release without
  these files; the two documents. *Cost:* medium.

### 3. Order and minimum times

| Step | Version | Starts when | Minimum time | What may still change |
|---|---|---|---|---|
| Minor versions | `1.N.0` | now | — | everything within the stability rules |
| Beta | `2.0.0-beta.N` | C1 holds, the tests of C4 pass on the last 1.x, no known blocker is open | 28 days and two betas | fixes, wording, small completions; no new stable interface after the last beta |
| Release candidate | `2.0.0-rc.N` | C2, C3, C4 and C6 hold | 14 days, at least 7 of them on the last candidate | fixes of blockers only |
| Final | `2.0.0` | C1 to C8 hold | — | version number, stage and release notes only |

- A pre-release is published as a GitHub pre-release. GitHub's
  [latest release](https://docs.github.com/en/rest/releases/releases#get-the-latest-release) leaves
  those out, so Homebrew, AppImage updates and the `latest` container tag stay on 1.x.
- `--version` and the About dialog show the stage `beta` for betas and candidates.
- The first candidate gets a release branch. Fixes land on `main` first and are then carried over.
  Work after 2.0, such as M28, continues on `main` and is not in 2.0 unless it was in the last beta.
- Time runs again after a blocker: its fix makes a new candidate, which needs its own 7 days.
- These are minimum times. There is no release date.

### 4. Blocker rules

A confirmed bug stops the next step when it belongs to one of these classes:

| Class | Examples |
|---|---|
| **Data loss** | saved text, a commit, local history, database rows or server data gone or changed without the user's action |
| **Security** | a critical or high weakness; a right, sandbox, sign-in or encryption that does not hold |
| **No start** | crash or hang on start on a supported system, with a new or a 1.x settings folder |
| **Broken upgrade** | a 1.x setting, project, paired device or server is not taken over, or the way back fails |

- Everything else is listed under known problems and does not stop 2.0.
- A report that fits a class counts as a blocker until it is reproduced or refuted.
- Closing a blocker needs a test that fails without the fix. If none is possible, the reason and a
  hand test take its place.
- A blocker is not reclassified to make a step possible. A feature that cannot be fixed may be
  switched off, unless it is part of C1 or a stable interface.

### 5. Upgrade and way back

"1.x" is the last 1.x version. Each row becomes a named test on data written by the real 1.x
program, not by the 2.0 code.

| Data | Upgrade | Way back to 1.x | Test |
|---|---|---|---|
| Settings folder | read and migrated; no setting is lost, also after the rework of M25 | before 2.0 first writes to a 1.x folder it stores one complete, dated, owner-only copy; that copy is put back while Ferris IDEA is closed | every 1.x key survives; 1.x starts with the restored copy |
| Rights and trust files | unchanged form; 1.x refuses unknown keys | nothing to do | 1.x reads the files after 2.0 used them |
| Project files in `.ferris-idea/` | **2.0 raises no format of a file shared through version control** | nothing to do; a team can mix 1.x and 2.0 | 2.0 saves, 1.x opens; then the other way round |
| Local history, layouts, other state | read by 2.0 | from the copy, or left untouched when newer | history from before the upgrade restores a file in both versions |
| Passwords and keys in the system keychain | same entries, never copied into a file | nothing to do | database sign-in and paired devices work in both |
| Self-hosted server | stop, back up, replace the program, start; no required stop in between | restore the backup with the program that wrote it | upgrade, use, restore; audit log intact and sign-in works |
| Paired devices | **pairing survives; session and pairing protocol stay at major version 1** | nothing to do | see the table below |

**Server backup.** The export leaves out keys and secrets on purpose, so it moves an organisation
but does not replace a backup. A backup holds the data folder, the configuration, and the key store
or service state, all from the same moment. An older data folder beside a newer key store is refused
as rolled back. Restore is therefore a command of its own, run by the server's owner on the machine
and written to the audit log. The protection against rollback is not weakened for it.

**Versions that meet each other.** A server or desktop that is as new or newer serves an older
client of the same major version. An older one is refused by a newer client with what to update.

| Client | Desktop or server | Result to test |
|---|---|---|
| 1.x app | 2.0 | works with the functions of 1.x |
| 2.0 app | 2.0 | works |
| 2.0 app | 1.x | works when the protocol revision is the same; otherwise a clear refusal, no loss, pairing kept |
| browser | server | always the same version: the server delivers the client |
| window | server over SSH | the window brings its own server program |

The upgrade order is therefore: desktop or server first, phones second.

### 6. What 2.0 may change, and what not

**2.0 removes nothing that [STABILITY.md](../STABILITY.md) lists as stable.** That page allows a
removal in a major version, but only for something deprecated in an earlier release, and no such
notice exists for an interface it lists. No removal announced later can have run its twelve
months by the time of 2.0 unless 2.0 comes at least that much later.

| Item | Notice | In 2.0 |
|---|---|---|
| Stable commands, MCP tools, rights, HTTP transport, file kinds | none | stay |
| MCP protocol revisions served by 1.x | none | stay |
| Older capability ids (`domain.tool` names) | until 2027-06-07 at least | stay before that day; they may go in the first version cut after it |
| Capability ids that stand for several operations | until 2027-06-14 at least | the same |
| Session and pairing protocol, major 1; export format 1 | none | stay |
| Interfaces marked Experimental | changelog entry | may change until the last beta; each is then declared stable or stays Experimental by name |
| Platform and system requirements | changelog and release notes | may rise only when the first beta says so |

From now on a stable interface gets twelve months' notice, as ADR-0045 already asks for operated
features, protocol versions and export formats. The stability page said 90 days. The two dates of the
capability registry were announced under its own rule and stay as announced. A later removal of
anything stable needs version 3.0 and the full notice.

Before the last beta, the stability page is updated for 2.0. It names as stable at least the
server's configuration file and commands, export and import, and the promise that paired devices
keep their pairing.

### 7. Support of 1.x

- The last 1.x version gets fixes for **security and data loss for six months** after 2.0. Other
  bugs are fixed in 2.x only. New functions go to 2.x only.
- Only the newest 1.x release is supported, on the systems it was built for.
- The end date is written into `SECURITY.md` and the release notes on the day 2.0 appears.
- *Why six months:* it is longer than the two monthly versions GitLab covers, and short enough for
  one maintainer with agents. Nothing stable goes away, so moving to 2.x costs little. Each fix
  needs a second branch, a second full check and a signed release.
- If a fix cannot be carried over safely, the advisory says so and names 2.x as the fix.

### 8. Not part of 2.0

- M21 (Windows), M22 (operation by a provider), M23, M24, M26, M27 and M28. Finished parts may ship;
  none is a condition. M28 is a highlight if it is in the last beta.
- App Store and Play Store. The mobile apps can be tested without a store listing.
- An independent security audit, a certification or a service level agreement.
- Full screen reader support of the desktop window. The statement of C8 names the gap; the way there
  is [ADR-0019](0019-accessibility-path-for-gpui.md).
- An updater inside Ferris IDEA, telemetry, or a hosted service run by the project.

### 9. Reports from people who run it

Whoever runs a pre-release can help with a report. It is always their own act:

- `ferris-idea-serve selfhost --report` writes a short text file on their machine: version,
  operating system and processor type, days in use, number of accounts as a range, and which of the
  built-in checks passed. It holds no names, addresses, paths, project data or identifier.
- **One click to an issue.** The same report is one button in the server's administration page. It
  opens a prefilled issue form of the public repository in the browser; the person reads it, changes
  it if they like and submits it there. The form's address carries only the fields above. GitHub
  needs an account for that, so the report is as anonymous as the account that posts it.
- **Or without an account.** A second button sends the same fields to a small receiver run by the
  project. The person sees exactly what is sent before the click; each report is a new decision, and
  no choice switches on later sending. The receiver accepts only the fixed fields with fixed ranges,
  answers yes or no, stores no network address, header or time of day, limits floods in memory only,
  and publishes sums, never single reports. A privacy notice with the person responsible is shown
  beside the button and is online before the first beta. Without an answer from the receiver the
  button says so and nothing is kept for later.
- **Asked once.** After 14 days without a stop the administration page asks a single time how the
  server runs, with "Send anonymously", "As a GitHub issue", "Not now" (asks once more after the next
  version) and "Never". Both ways stand side by side from the first beta. Only arriving reports are
  counted, per way and version; who saw the question and did nothing is never recorded.
- Nothing is sent without that click (ADR-0007: network access only for actions the user starts).
- **Counted without anybody's help:** the download numbers GitHub shows for each release file and
  container image. They say how many, not who, and nothing has to be added for them.
- The documentation site explains this on one page and can show a read-only demo of the browser
  client with a made-up project. Both are static pages: no account, no cookies, no counting of
  visitors, nothing stored.
- *Why not measure use in the program, even with consent:* Ferris IDEA promises no telemetry
  ([ADR-0007](0007-no-restrictions.md)). A report that people submit themselves gives the same answer
  without the project collecting personal data, so there is nothing to store, protect or delete.
  An A/B test is no use here: it would need a record of people who did not answer, and there are far
  too few servers for a reliable difference.

Reports are welcome evidence, not a condition. As long as nobody outside the project has reported a
run of 14 days, the 2.0 documentation says so next to self-hosting.

## Decided by the maintainer on 2026-12-22

| Question | Decision |
|---|---|
| Who runs the server of C3? | Nobody has to be found for it. A fresh machine and the public guide are the proof; reports from the community are voluntary (section 9). |
| How long is 1.x supported? | Six months, for security and data loss. |
| Is a paid, independent security review a condition? | No. The review is internal, and the documentation says so. |
| Is a real Android phone required? | Yes. Without one, 2.0 waits, or the Android app is taken out of C2 and stays Experimental by an explicit decision. |

## Alternatives

| Option | Verdict |
|---|---|
| Continue with 1.x and never name a 2.0 | rejected: compatible with the version rules, but nobody could tell when server, browser and phone became reliable |
| Use 2.0 to clear out old names and formats | rejected: the notices have not run out, and a team could no longer mix versions |
| Wait until M28 or M21–M27 are done | rejected: every added milestone moves the proof on real devices and servers further away |
| Go from 1.x to 2.0 without a beta | rejected: upgrade and self-hosting can only be proven with a published build |
| A separate settings folder for 2.0 | rejected as the default: settings, agent rights and trust would drift apart. A beta can use one through `FERRIS_IDEA_CONFIG_DIR` |
| Support 1.x for twelve months or longer | rejected for now: a second release line for a year is not realistic for one maintainer |

## Risks

| Risk | Answer |
|---|---|
| C1 is large and delays everything | the parts of C4 and C8 that do not depend on it start early |
| Nobody outside runs a server | C3 does not depend on it; the documentation says openly that outside reports are missing |
| Few people try the beta | the hand tests and the run on a fresh machine are the evidence, not a user count |
| Two release lines overload one maintainer | narrow classes, a fixed end date, no function carried back |
| A restore is misused to undo an audit entry | only the owner of the server's data can run it; it is itself recorded, and the replaced log is kept |
| The macOS file is built outside the hosted workflow | signed, notarized and in the attested checksum list; the documents claim no SLSA level for it |
| Rework of the settings (M25) loses a key | the test runs over all keys of the last 1.x, not over a sample |

## Consequences

- M29 in the roadmap carries the work. The release tools learn pre-releases before the first beta.
- 2.0 costs more proof than code. The largest new code is snapshot, import and restore.
- `docs/STABILITY.md` now asks for twelve months' notice instead of 90 days.

## Revision

- **v2 · 2026-12-22** — decisions of the maintainer: C3 needs no outside operator, voluntary reports
  (section 9, with and without an account), six months for 1.x, internal review, a real Android phone.
- **v1 · 2026-12-22** — first version.
