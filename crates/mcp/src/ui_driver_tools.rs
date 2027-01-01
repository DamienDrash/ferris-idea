//! The UI driver's tool router (`SPEC-0319`): `ui_snapshot`, `ui_find`, `ui_act`, `ui_expect`,
//! `ui_screenshot`, `ui_command`, `ui_trace`, `ui_driver_status` and `ui_driver_stop`; their
//! arguments and checks are in `ui_tools.rs`. Their own rows of the effects table, the open-files
//! list, the groups and the sources of untrusted text: `build.rs` finds them (ADR-0035). Moved
//! out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, EMERGENCY_STOP, ToolEffect, UI, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The tools of this module split into one capability per operation (`SPEC-0361` v4 behaviours
/// 25, 33): every value of `ui_command` and `ui_act` is within its tool's row, the window's own
/// actions are the `ui.action_*` capabilities of [`crate::window_actions`].
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn reads(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[], Dry::None, &[], &[UI])
    }
    const fn view(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[Change::Ide], Dry::None, &[], &[UI])
    }
    &[
        split("ui_command", "command", &[
            view("open_file"),
            view("tool_window"),
            view("settings"),
            view("close_settings"),
            view("invoke"),
            view("type_text"),
            reads("popup"),
            view("choose"),
            view("dismiss"),
            reads("list"),
        ]),
        split("ui_act", "action", &[
            view("click"),
            view("context_click"),
            view("hover"),
            view("drag"),
            view("scroll"),
            view("scroll_into_view"),
            view("press"),
            view("type"),
            view("focus"),
            view("select"),
            view("expand"),
            view("collapse"),
            view("invoke"),
            view("show_context_menu"),
            view("increment"),
            view("decrement"),
            view("set_value"),
        ]),
    ]
};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ui_act", &[Change::Ide], Dry::None, &[], &[UI]),
    tool("ui_command", &[Change::Ide], Dry::None, &[], &[UI]),
    tool("ui_driver_status", &[], Dry::None, &[], &[]),
    tool("ui_driver_stop", &[Change::Settings, Change::Ide], Dry::None, &[], &[EMERGENCY_STOP]),
    tool("ui_expect", &[], Dry::None, &[], &[UI]),
    tool("ui_find", &[], Dry::None, &[], &[UI]),
    tool("ui_screenshot", &[], Dry::None, &[], &[UI]),
    tool("ui_snapshot", &[], Dry::None, &[], &[UI]),
    tool("ui_trace", &[Change::Files, Change::Ide], Dry::None, &[], &[WRITE, UI]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[("ui_trace", "trace files in a new folder")];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("ui_act", Group::Ide),
    ("ui_command", Group::Ide),
    ("ui_driver_status", Group::Ide),
    ("ui_driver_stop", Group::Ide),
    ("ui_expect", Group::Ide),
    ("ui_find", Group::Ide),
    ("ui_screenshot", Group::Ide),
    ("ui_snapshot", Group::Ide),
    ("ui_trace", Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("ui_act", &[S::Files]),
    ("ui_command", &[S::Files]),
    ("ui_driver_status", &[]),
    ("ui_driver_stop", &[]),
    ("ui_expect", &[S::Files]),
    ("ui_find", &[S::Files]),
    ("ui_screenshot", &[S::Files]),
    ("ui_snapshot", &[S::Files]),
    ("ui_trace", &[S::Files]),
];

#[tool_router(router = ui_driver_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The semantic tree of the Ferris IDEA window with `role`, `name`, `test_id`, `value` (never of secret fields, which say only `secret` and `empty`; terminal text only with the right `terminal-read`), `states`, `bounds`, `actions` and declared `effects`, nested as `children`; `format: \"text\"` gives an indented outline `role \"name\" #test-id [states]`. `locator` limits it to one element's subtree. Needs the setting \"Allow agents and scripts to operate the window\" (only the user switches it on) and the right `ui`. Served by the window over HTTP; stdio answers `unavailable`. Experimental. Elements: every annotated element with `role`, accessible `name`, `test_id`."
    )]
    async fn ui_snapshot(
        &self,
        Parameters(args): Parameters<ui_tools::UiSnapshotArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_snapshot_impl(args).await
    }

    #[tool(
        description = "Finds elements of the Ferris IDEA window by what a user perceives: `role=button[name=\"Commit\"]`, `id=project-tree >> role=treeitem[name~=\"main\"]`, `text=\"No problems\"`, filters `[enabled]`, `[checked=false]`, `[nth=1]`, or the JSON form `{\"role\": \"button\", \"name\": \"Commit\"}`. Returns `count` and `matches` (id, role, name, test id, masked value, states, bounds, actions, effects). `wait` waits for the first match. Needs the setting and the right `ui`. Experimental."
    )]
    async fn ui_find(
        &self,
        Parameters(args): Parameters<ui_tools::UiFindArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_find_impl(args).await
    }

    #[tool(
        description = "Operate an element of the Ferris IDEA window: `click`, `context_click`, `hover`, `drag`, `scroll`, `press` (keymap keys like `cmd-shift-a`), `type`, and semantic actions. Waits until actionable; several matches fail with `ambiguous`. Input goes only to Ferris IDEA, marked as automated; user input pauses it, Esc stops it. Needs the setting, the `ui` right and the right of each effect the element declares; user-reserved elements (trust, rights, Settings, secret fields, Paste) answer `reserved`. Logged without typed text. Experimental."
    )]
    async fn ui_act(
        &self,
        Parameters(args): Parameters<ui_tools::UiActArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_act_impl(args).await
    }

    #[tool(
        description = "Asserts a state of the Ferris IDEA window, retrying until `timeout_ms`: `visible`, `hidden`, `enabled`, `disabled`, `focused`, `checked`, `selected`, `expanded`, `name`, `value`, `text` (with `text` and `compare`: exact, contains, regex), `count` (`exactly`, `at_least`, `at_most`), `absent`; `not` inverts. Needs the setting and the right `ui`. Experimental."
    )]
    async fn ui_expect(
        &self,
        Parameters(args): Parameters<ui_tools::UiExpectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_expect_impl(args).await
    }

    #[tool(
        description = "A PNG of the Ferris IDEA window, an element (`locator`) or a `region` {x, y, w, h}, drawn by the window itself: works while it is covered or minimized, never needs the screen-recording permission. Secret fields and, without `terminal-read`, the terminal are filled. Returns `width`, `height`, `scale`, `masked` and the image; `unsupported` on Linux and the test platform. Needs the setting and the right `ui`. Experimental."
    )]
    async fn ui_screenshot(
        &self,
        Parameters(args): Parameters<ui_tools::UiScreenshotArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_screenshot_impl(args).await
    }

    #[tool(
        description = "Operate the Ferris IDEA window without the screen: `open_file`, `tool_window`, `settings`, `close_settings`, `invoke` (allow-listed actions, each needing its right; never destructive, credential, permission or clipboard actions), `type_text` (editor needs `write`), `popup`, `choose`, `dismiss`, `list`. Secret-like files, `.ferris-idea/` and `.git/` cannot be opened. Needs the user's switch and the `ui` right. Logged without typed text. Experimental."
    )]
    async fn ui_command(
        &self,
        Parameters(args): Parameters<ui_tools::UiCommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_command_impl(args).await
    }

    #[tool(
        description = "Records what the UI driver does: `start`, `stop` (writes JSON Lines into `ui-traces/<time>/` of the user's settings folder, folder 0700 and file 0600, or into a folder of the workspace given as `path`), `status`. Each entry has the locator, the resolved element, every actionability check with its waiting time, the delivered input (typed text only as its length) and the tree difference. Needs the setting and the right `ui`. Experimental."
    )]
    async fn ui_trace(
        &self,
        Parameters(args): Parameters<ui_tools::UiTraceArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.ui_trace_impl(args).await
    }

    #[tool(
        description = "Whether agents and scripts may operate the Ferris IDEA window (`external`, user-only: Settings › Tools › Permissions & Access), which clients drive which windows, whether the user's input pauses them, and the last emergency stop. Needs no right. Experimental."
    )]
    async fn ui_driver_status(&self) -> Result<CallToolResult, McpError> {
        self.ui_driver_status_impl().await
    }

    #[tool(
        description = "The emergency stop of UI automation: cancels every pending UI driver call, ends every driving session, withdraws `ui` given for this session only and switches the setting off until the user switches it on again. Needs no right. Experimental."
    )]
    async fn ui_driver_stop(&self) -> Result<CallToolResult, McpError> {
        self.ui_driver_stop_impl(ferris_idea_uidriver::StopSource::Mcp)
            .await
    }
}
