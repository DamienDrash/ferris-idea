# ADR-0019: Accessibility path for the GPUI windows

- **Status:** accepted · 2026-11-26 (proposed 2026-11-04) · **Decision of the Project Owner,
  2026-11-26** (PO-STATUS question 22): Ferris IDEA switches to upstream GPUI (option 2), as a Git
  dependency pinned to one commit, in a series of pull requests that each build alone. Plan, pin,
  licence check and the fate of each vendored change:
  [GPUI_UPSTREAM_MIGRATION.md](../architecture/GPUI_UPSTREAM_MIGRATION.md). History: on
  2026-11-04 the Project Owner chose a time-boxed spike first ("Spike auf Branch"); the spike (#277,
  pinned to `c7bea343`) built, passed every headless check and was closed on 2026-11-09 without
  window measurements; those now run after the switch (plan, step 4).
- **Context:** IMP-0005 asks that every window and dialog be exposed through the platform
  accessibility API (role, title, actionable buttons). Ferris IDEA uses GPUI 0.2.2 from crates.io
  (ADR-0003). That release has no accessibility tree: a screen reader or an accessibility client
  sees a Ferris IDEA window as one opaque view. Only native alerts drawn by macOS (quit question,
  SPEC-0261; trust question, SPEC-0278) are readable and pressable. State of the toolkit on
  2026-11-04, checked against public sources:
  - **crates.io `gpui`:** newest release 0.2.2 (2025-10-22); no AccessKit dependency.
  - **Upstream Zed repository:** AccessKit support in GPUI was merged on 2026-05-27
    (zed-industries/zed PR #56065, "gpui: Accesskit support", +2781 lines, GPUI only, Zed's own
    components not annotated yet); stable accessibility identifiers followed on 2026-08-07
    (PR #61926, `accessibility_id(...)`, mapped to `AXIdentifier` on macOS); a retain cycle that
    kept every closed macOS window alive through the accessibility adapter was fixed on
    2026-09-20 (PR #64143). The Windows screen-reader issue (#41138) is still open. Upstream GPUI
    is not published to crates.io; it is only available as a Git dependency, and the platform code
    has moved into separate crates (`gpui_macos`, `gpui_windows`, `gpui_linux`, `gpui_platform`).
  - **GPUI Community Edition (`gpui-ce`, Apache-2.0):** version 0.3.0 published 2026-10-20,
    split into about 30 crates (`gpui_ce_macos`, `gpui_ce_linux`, …); it depends on
    `accesskit 0.24` and, on macOS, `accesskit_macos 0.26`. It is a fork with its own crate names
    and API changes since 0.2.
- **Options:**
  1. **Stay on GPUI 0.2.2** (no tree); make every dialog decision reachable through MCP and the
     command line; draw simple confirmations as native alerts. Low risk, no screen-reader access
     to drawn dialogs, tool windows or the editor.
  2. **Upstream GPUI as a Git dependency** at a pinned commit after PR #64143. Gives AccessKit with
     the code Zed itself ships, but crosses the 0.2 → main API break (platform crates,
     renamed APIs), pins Ferris IDEA to an unreleased commit, and `cargo deny` must allow a Git
     source. Every view then needs roles, labels and actions added by hand.
  3. **Switch to `gpui-ce` 0.3.** A published crate with AccessKit, but a fork maintained by a
     community team, with a breaking rename of every GPUI import and the same per-view annotation
     work as option 2.
  4. **Bridge only Ferris IDEA's own dialogs** by attaching an AccessKit subtree to the GPUI 0.2.2
     `NSView` (via `accesskit_macos` directly). Rejected: GPUI 0.2.2 owns the view and its
     `accessibility*` methods; a second adapter on the same view would fight GPUI's focus and hit
     testing, and would not exist on Linux or Windows.
- **Decision (interim, now):** option 1. Simple yes/no confirmations become native alerts
  (SPEC-0281); every decision of a drawn dialog has an MCP tool and, through `ferris-idea call`, a
  command line (SPEC-0281); the inventory of dialogs is machine-readable (MCP
  `dialog_decisions`). No toolkit upgrade without the project owner.
- **Proposed next step (for the project owner):** a time-boxed spike of option 2 on a branch, pinned to an
  upstream commit after PR #64143: build, run the window self-test, measure the M3 spike criteria
  (ADR-0003), annotate the trust and delete dialogs and one tool window, and check them with the
  macOS Accessibility Inspector. Option 3 is the fallback if upstream stays unpublished. The
  crate boundary of ADR-0003 (toolkit only in `crates/ui`, `crates/workbench`, `crates/app`)
  keeps either switch local.
- **Follow-up (2026-11-07):** [ADR-0027](0027-ui-driver-and-semantic-tree.md) makes the
  accessibility tree the source of truth for Ferris IDEA's UI driver as well. Its phases 1 and 2 run on
  GPUI 0.2.2 with a bridge producer of AccessKit nodes; its phase 3 (one tree for screen readers
  and the driver) needs the adoption decided here, after the spike's pending window measurements.
- **Decision (2026-11-26):** option 2. Upstream GPUI at the pinned commit
  `cd585371e8bf275664f4ae3434bb1e0a7fe6b7e9` (2026-11-25), raised only by deliberate pull requests.
  Unpatched toolkit crates come from the Git dependency; the crates Ferris IDEA must change are
  vendored as pin plus a queue of small, upstreamable patch files, not as a fork. `cargo deny`
  keeps `unknown-git = "deny"` and allows exactly the Git repositories the lock file reaches.
  Option 3 (`gpui-ce`) stays the fallback if upstream stops building as a Git dependency. The
  interim rules above stay in force until the drawn dialogs are accessible (plan, step 5).
- **Decision (2026-12-14, Project Owner, relayed by the coordinator):** the switch targets
  **gpui 0.3.0 from crates.io** (published 2026-12-09, together with `gpui_platform` and its web
  platform) instead of a Git pin. The crates come from the registry with crates.io's checksums;
  raising the version stays a deliberate pull request; the vendored-patch approach above is unchanged.
  gpui 0.3.0 needs Rust 1.100, which is decided separately (after stage 2 of the M18.2 spike). Evidence
  and the web side: [`M18_2_RENDERING_SPIKE.md`](../research/M18_2_RENDERING_SPIKE.md). The migration
  plan's pin section ([GPUI_UPSTREAM_MIGRATION.md](../architecture/GPUI_UPSTREAM_MIGRATION.md),
  section 1) is to be updated accordingly.
- **Consequences:** IMP-0005 stays "partly implemented": decisions are reachable for automation and
  native alerts are accessible; drawn dialogs, tool windows and the editor stay invisible to
  screen readers until a toolkit with an accessibility tree is adopted.
