//! Ferris IDEA's UI driver (`ADR-0027`, `SPEC-0319`), toolkit-free.
//!
//! - [`tree`]: the semantic tree in AccessKit's schema, the annotation description
//!   ([`tree::Semantics`]) and the bridge producer's builder for GPUI 0.2.2.
//! - [`locator`]: role and accessible name, test id, text and label locators, strict and lazy.
//! - [`action`]: actions on three input levels, planned as input events for the window.
//! - [`expect`]: assertions that retry until their deadline.
//! - [`engine`]: waits on presented frames, never on a timer; checks rights before input.
//! - [`security`]: who acts, effects and reserved elements, the emergency stop.
//! - [`trace`]: traces and audit entries without content.
//! - [`driver`]: the async Rust API for the self-test.
//! - [`command`]: window commands with declared effects (open a file, tool windows, Settings
//!   pages, allowed actions, typing, popups).
//! - [`shot`]: what screenshots fill and cut before they leave the process.
//!
//! The window (`crates/app`) feeds the engine with the tree of each presented frame and delivers
//! the input it plans; the MCP server (`crates/mcp`) and `ferris-idea drive` reach it only through the
//! window's loopback MCP server, so the driver opens no listener of its own.

pub mod action;
pub mod command;
pub mod driver;
pub mod engine;
pub mod error;
pub mod expect;
pub mod locator;
pub mod security;
pub mod shot;
pub mod standing;
pub mod text;
pub mod trace;
pub mod tree;

pub use accesskit::{Action as AxAction, Live, Role};
pub use action::{Action, Button, Check, Input, KeyPress, Level, Modifier, parse_keys};
pub use command::{ToolWindowOp, UiCommand};
pub use driver::{Driver, UiLocator, expect};
pub use engine::{
    CancelHandle, Command, Done, Engine, FrameOutput, Keys, NoKeys, Op, Reply, Request, Target,
};
pub use error::{ErrorCode, UiError};
pub use expect::Matcher;
pub use locator::Locator;
pub use security::{Actor, Grants, StopSource};
pub use text::{Place, ShownLine, ShownPlace, ShownSelection, ShownText};
pub use tree::{
    Effect, ElementId, ElementInfo, KeyDoes, KeysAt, LastFrame, Rect, Reserved, Said, Semantics,
    TextClass, Tree, TreeBuilder, View,
};

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::engine::{Command, Engine, NoKeys, Op, Request, Target};
    use crate::{Action, Actor, Effect, ErrorCode, Grants, Locator, Rect, Role, Semantics};

    /// A window with Allow once focused (effect `trust`) and a text field beside it.
    fn window(frame: u64) -> crate::Tree {
        let mut b = crate::TreeBuilder::new();
        let area = Rect::new(0., 0., 800., 600.);
        b.push(
            Semantics::new(Role::Window).name("Ferris IDEA"),
            area,
            Some(area),
        );
        let at = Rect::new(100., 100., 120., 24.);
        b.push(
            Semantics::new(Role::Button)
                .name("Allow once — only you can approve; click")
                .test_id("ai-allow-1")
                .action(crate::AxAction::Click)
                .effects(&[Effect::Trust])
                .focused(true),
            at,
            Some(at),
        );
        b.finish(frame)
    }

    /// `SPEC-0319` v13 behaviour 56e, AK-28: a press of Space or Enter by an external client with
    /// the focus on a control with the effect `trust` answers `reserved` with every right and
    /// delivers nothing, with and without a locator.
    #[test]
    fn synthetic_keys_are_refused_on_trust() {
        let all = [
            "ui",
            "write",
            "vcs-write",
            "run",
            "remote",
            "trust",
            "agents",
        ];
        for (target, keys) in [
            (Target::Window, "space"),
            (Target::Window, "space space"),
            (Target::Window, "enter"),
            (
                Target::Locator(Locator::parse("id=ai-allow-1").unwrap()),
                "space",
            ),
        ] {
            let mut engine = Engine::new();
            let start = Instant::now();
            let request = Request {
                op: Op::Act {
                    target,
                    action: Action::Press { keys: keys.into() },
                    level: None,
                    force: false,
                },
                actor: Actor::External {
                    client: "test-agent".into(),
                    session: "s".into(),
                },
                grants: Grants::of(&all),
                timeout: Duration::from_secs(5),
                cancel: None,
            };
            let op = engine.submit(1, request, start).unwrap();
            let mut answer = None;
            let mut delivered = 0;
            for f in 1..200u64 {
                let out = engine.frame(
                    1,
                    &window(f),
                    start + Duration::from_millis(16 * f),
                    &NoKeys,
                );
                delivered += out
                    .commands
                    .iter()
                    .filter(|c| matches!(c, Command::Deliver { .. }))
                    .count();
                if let Some(d) = out.done.into_iter().find(|d| d.op == op) {
                    answer = Some(d.reply.result);
                    break;
                }
            }
            let err = answer.expect("answered").expect_err("refused");
            assert_eq!(err.code, ErrorCode::Reserved, "{keys}: {}", err.message);
            assert_eq!(delivered, 0, "{keys}: nothing delivered");
        }
    }
}
