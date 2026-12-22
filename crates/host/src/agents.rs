//! What a paired device needs to conduct hosted agents beyond the tools of `mcp.*` (`SPEC-0324` v11
//! behaviours 9c and 9d): `agent.changes`, `agent.answer` bound to the request as it was shown, and
//! orders that run at most once.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use ferris_idea_session::{Backend, Call, ErrorCode, Right, RpcError};
use serde_json::{Value, json};

use crate::{McpBridge, add, invalid, text};

/// Keys kept per project; the oldest goes first.
const KEPT_ORDERS: usize = 256;

enum Fate {
    Running,
    Ended(Result<Value, RpcError>),
    /// Asked for before it arrived: it does not run any more.
    Burned,
}

struct Order {
    /// The device and its key.
    who: (String, String),
    fate: Fate,
}

/// The orders of the devices of one project.
#[derive(Default)]
pub(crate) struct Orders(Mutex<VecDeque<Order>>);

fn key_of(call: &Call) -> Result<Option<(String, String)>, RpcError> {
    match &call.params["once"] {
        Value::Null => Ok(None),
        Value::String(k) if (1..=64).contains(&k.chars().count()) => {
            Ok(Some((call.peer.clone(), k.clone())))
        }
        _ => Err(invalid("`once` must be a text of 1 to 64 characters")),
    }
}

impl Orders {
    fn with<T>(&self, f: impl FnOnce(&mut VecDeque<Order>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Runs `f` unless a request with the same key of the same device came before (behaviour 9d);
    /// without a key it always runs.
    pub(crate) fn once(
        &self,
        call: &Call,
        f: impl FnOnce() -> Result<Value, RpcError>,
    ) -> Result<Value, RpcError> {
        let Some(who) = key_of(call)?.filter(|_| call.device) else {
            return f();
        };
        let before = self.with(|all| {
            if let Some(o) = all.iter().find(|o| o.who == who) {
                return Some(match &o.fate {
                    Fate::Ended(r) => r.clone(),
                    Fate::Running => Err(RpcError::new(
                        ErrorCode::Conflict,
                        "this order is still running",
                    )),
                    Fate::Burned => Err(RpcError::new(
                        ErrorCode::Conflict,
                        "this order was given up before it arrived; nothing was done",
                    )),
                });
            }
            keep(all, who.clone(), Fate::Running);
            None
        });
        if let Some(answer) = before {
            return answer;
        }
        let ended = EndsOrder { orders: self, who };
        let answer = f();
        ended.end(answer.clone());
        answer
    }

    /// The outcome of a key; a key that never arrived is burned.
    fn fate(&self, who: (String, String)) -> Value {
        self.with(|all| {
            let Some(o) = all.iter().find(|o| o.who == who) else {
                keep(all, who, Fate::Burned);
                return json!({ "state": "never_arrived" });
            };
            match &o.fate {
                Fate::Running => json!({ "state": "running" }),
                Fate::Ended(Ok(_)) => json!({ "state": "done" }),
                Fate::Ended(Err(e)) => json!({ "state": "refused", "reason": e.message }),
                Fate::Burned => json!({ "state": "never_arrived" }),
            }
        })
    }
}

fn keep(all: &mut VecDeque<Order>, who: (String, String), fate: Fate) {
    if all.len() >= KEPT_ORDERS {
        // A running one stays: its key must keep a second request out.
        if let Some(i) = all.iter().position(|o| !matches!(o.fate, Fate::Running)) {
            all.remove(i);
        }
    }
    all.push_back(Order { who, fate });
}

/// Ends the order also when its handler panics, so that it is not "running" for ever.
struct EndsOrder<'a> {
    orders: &'a Orders,
    who: (String, String),
}

impl EndsOrder<'_> {
    fn end(&self, answer: Result<Value, RpcError>) {
        self.orders.with(|all| {
            if let Some(o) = all.iter_mut().find(|o| o.who == self.who)
                && matches!(o.fate, Fate::Running)
            {
                o.fate = Fate::Ended(answer);
            }
        });
    }
}

impl Drop for EndsOrder<'_> {
    fn drop(&mut self) {
        self.end(Err(RpcError::new(
            ErrorCode::Internal,
            "the order failed on the host; its effect is unknown",
        )));
    }
}

fn devices_only(call: &Call, method: &str) -> Result<(), RpcError> {
    if call.device {
        return Ok(());
    }
    Err(RpcError::new(
        ErrorCode::Denied,
        format!("denied: {method} is for paired devices"),
    )
    .hint("the window answers its agents itself"))
}

/// Binds the family `agent`.
pub(crate) fn bind(backend: &Backend, bridge: &Arc<dyn McpBridge>, orders: &Arc<Orders>) {
    let b = bridge.clone();
    add(
        backend,
        "agent",
        "agent.changes",
        Right::Agents,
        true,
        move |call| {
            devices_only(call, "agent.changes")?;
            let mut arguments =
                json!({ "id": text(&call.params, "id")?, "diff": true, "per_file": true });
            if let Some(turn) = call.params["turn"].as_u64() {
                arguments["turn"] = json!(turn);
            }
            b.call_as(&call.root, &call.peer, "agent_host_changes", arguments)
                .map_err(|e| RpcError::new(ErrorCode::Denied, e))
        },
    );
    let (b, o) = (bridge.clone(), orders.clone());
    add(
        backend,
        "agent",
        "agent.answer",
        Right::Agents,
        true,
        move |call| {
            devices_only(call, "agent.answer")?;
            let id = text(&call.params, "id")?;
            let seen = text(&call.params, "seen")?;
            let request = call.params["request"]
                .as_u64()
                .ok_or_else(|| invalid("`request` is missing"))?;
            let approve = call.params["approve"]
                .as_bool()
                .ok_or_else(|| invalid("`approve` is missing"))?;
            // Whatever the agent calls its request: with these two the device may do it itself.
            if approve
                && let Some(r) = [Right::Edit, Right::Run]
                    .iter()
                    .find(|r| !call.rights.contains(r))
            {
                return Err(RpcError::new(
                    ErrorCode::NotGranted,
                    format!(
                        "not granted: approving an agent's request needs the device right `{}`",
                        r.name()
                    ),
                )
                .hint("refusing it needs `agents` only (SPEC-0324 behaviour 9c)"));
            }
            o.once(call, || {
                b.answer_agent(&call.root, &call.peer, id, request, seen, approve)
                    .map_err(|e| RpcError::new(ErrorCode::Denied, e))
            })
        },
    );
    let o = orders.clone();
    add(
        backend,
        "agent",
        "agent.order",
        Right::Agents,
        false,
        move |call| {
            devices_only(call, "agent.order")?;
            let who = key_of(call)?.ok_or_else(|| invalid("`once` is missing"))?;
            Ok(o.fate(who))
        },
    );
}
