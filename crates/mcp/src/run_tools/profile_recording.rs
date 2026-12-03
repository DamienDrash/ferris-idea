//! The MCP tool `profile_recording` (`SPEC-0120` v7 behaviour 17): the timeline of the last Java
//! profile over any part of the recording, as the zoomed Timeline view shows it: the CPU load and
//! per thread its execution samples and waits in equal columns, and the GC pauses. It reads
//! `.ferris-idea/profiles/last.json` and runs nothing. Its own tool router and table rows:
//! `build.rs` finds them (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_profiler::{EventKind, Profile, ProfileEvent, TimeWindow, Timeline};

use crate::effects::{Dry, ToolEffect, tool};
use crate::untrusted::Source;
use crate::{IdeServer, json_result};

/// The row of `profile_recording` in the effects table: it only reads the stored profile.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("profile_recording", &[], Dry::None, &[], &[]),
];

/// The group of this module's tool (`SPEC-0006` behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("profile_recording", crate::groups::Group::Run),
];

/// Where its untrusted text comes from: thread names of the profiled program.
#[rustfmt::skip]
pub(crate) const TOOL_CONTENT: &[(&str, &[Source])] = &[
    ("profile_recording", &[Source::Process]),
];

/// Arguments of `profile_recording`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileRecordingArgs {
    /// Start, ms.
    pub from_ms: Option<f64>,
    /// End, ms.
    pub to_ms: Option<f64>,
    /// 1–200.
    pub columns: Option<usize>,
    /// `timeline` (default), `events` or `allocations`.
    pub view: Option<String>,
    /// For `events`: a JFR event type.
    #[serde(rename = "type")]
    pub event_type: Option<String>,
    /// For `type`: 1–200 events.
    pub limit: Option<usize>,
}

fn event_json(e: &ProfileEvent) -> Value {
    let props: serde_json::Map<String, Value> = e
        .properties
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    let frames: Vec<Value> = e
        .frames
        .iter()
        .map(|f| {
            json!({
                "function": f.name,
                "file": f.location.as_ref().map(|(file, _)| file),
                "line": f.location.as_ref().map(|(_, line)| line),
                "in_project": f.in_project,
            })
        })
        .collect();
    json!({
        "thread": e.thread,
        "start_ms": (e.start_ms * 10.0).round() / 10.0,
        "duration_ms": (e.duration_ms * 10.0).round() / 10.0,
        "properties": props,
        "frames": frames,
    })
}

/// The answer: the types, or the events of `event_type`.
fn events_json(t: &Timeline, event_type: Option<&str>, limit: usize) -> Result<Value, String> {
    let Some(name) = event_type else {
        let types: Vec<Value> = t
            .types
            .iter()
            .map(|ty| {
                json!({
                    "type": ty.name,
                    "label": ty.label,
                    "category": ty.category,
                    "count": ty.count,
                    "kept": t.events_of(&ty.name).len(),
                })
            })
            .collect();
        return Ok(json!({ "types": types }));
    };
    let Some(ty) = t.types.iter().find(|ty| ty.name == name) else {
        return Err(format!("the recording has no events of type `{name}`"));
    };
    let kept = t.events_of(name);
    Ok(json!({
        "type": ty.name,
        "label": ty.label,
        "category": ty.category,
        "count": ty.count,
        "kept": kept.len(),
        "events": kept.into_iter().take(limit).map(event_json).collect::<Vec<_>>(),
    }))
}

/// The answer: total bytes, the 25 functions that allocated most themselves, the pruned tree.
fn allocations_json(a: &Profile, only_project: bool, min_percent: f64, max_depth: usize) -> Value {
    let hot: Vec<_> = ferris_idea_profiler::hot_spots(a)
        .into_iter()
        .filter(|h| !only_project || h.in_project)
        .take(25)
        .collect();
    let folded = only_project.then(|| a.project_only());
    let tree = folded.as_ref().unwrap_or(a);
    json!({
        "unit": a.unit,
        "total": a.total,
        "notes": a.notes,
        "only_project": only_project,
        "hot_spots": hot,
        "call_tree": tree.pruned(min_percent / 100.0, max_depth),
    })
}

/// Percent with one decimal.
fn pct(share: f64) -> f64 {
    (share * 1000.0).round() / 10.0
}

/// The answer for `window` in `columns` columns.
fn timeline_json(t: &Timeline, window: TimeWindow, columns: usize) -> Value {
    let (from, to) = (window.from_ms, window.to_ms);
    let overlap = |start: f64, duration: f64| (start + duration).min(to) - start.max(from);
    let cpu: Vec<Value> = t
        .cpu_curve(window, columns)
        .into_iter()
        .map(|v| {
            v.map_or(
                Value::Null,
                |(jvm, all)| json!({"jvm": pct(jvm), "machine": pct(all)}),
            )
        })
        .collect();
    let lanes: Vec<Value> = t
        .lanes
        .iter()
        .map(|l| {
            let counts = l.counts(t.span_ms, (from, to), columns);
            let waited: f64 = t
                .events
                .iter()
                .filter(|e| e.kind.waits() && e.thread.as_deref() == Some(l.thread.as_str()))
                .map(|e| overlap(e.start_ms, e.duration_ms).max(0.0))
                .sum();
            json!({
                "thread": l.thread,
                "samples": counts.iter().sum::<u32>(),
                "waited_ms": waited.round(),
                "counts": counts,
            })
        })
        .collect();
    let gc: Vec<Value> = t
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Gc && overlap(e.start_ms, e.duration_ms) >= 0.0)
        .map(|e| json!({"start_ms": e.start_ms.round(), "duration_ms": (e.duration_ms * 10.0).round() / 10.0}))
        .collect();
    json!({
        "span_ms": t.span_ms.round(),
        "from_ms": from.round(),
        "to_ms": to.round(),
        "columns": columns,
        "cpu": cpu,
        "lanes": lanes,
        "gc": gc,
    })
}

#[tool_router(router = profile_recording_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The last Java profile's recording; runs nothing. `view: timeline` (default): `from_ms`..`to_ms` in `columns` (40): `cpu` %, per thread `counts`, `samples`, `waited_ms`, `gc`. `view: events`: types with `count`; with `type`, its events (`limit` 50) with `properties` (secrets hidden), `frames`. `view: allocations`: bytes allocated, `hot_spots`, `call_tree`."
    )]
    async fn profile_recording(
        &self,
        Parameters(args): Parameters<ProfileRecordingArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dir = self
            .workspace
            .root()
            .join(ferris_idea_profiler::PROFILES_DIR);
        let Some(run) = ferris_idea_profiler::last_profile(&dir) else {
            return Err(McpError::invalid_params(
                "no profile yet: run `profile_run` or Profile in the IDE first",
                None,
            ));
        };
        let Some(t) = run.profile.timeline.as_ref() else {
            return Err(McpError::invalid_params(
                format!(
                    "the last profile ({}) has no timeline: only Java (JFR) profiles have one",
                    run.profile.engine
                ),
                None,
            ));
        };
        match args.view.as_deref().unwrap_or("timeline") {
            "timeline" => {}
            "events" => {
                let limit = args.limit.unwrap_or(50).clamp(1, 200);
                return events_json(t, args.event_type.as_deref(), limit)
                    .map_err(|e| McpError::invalid_params(e, None))
                    .and_then(json_result);
            }
            "allocations" => {
                let Some(a) = run.profile.allocations() else {
                    return Err(McpError::invalid_params(
                        format!(
                            "the last profile ({}) has no allocations",
                            run.profile.engine
                        ),
                        None,
                    ));
                };
                return json_result(allocations_json(a, false, 1.0, 16));
            }
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown view `{other}` (timeline, events, allocations)"),
                    None,
                ));
            }
        }
        let from = args.from_ms.unwrap_or(0.0).clamp(0.0, t.span_ms);
        let to = args.to_ms.unwrap_or(t.span_ms).clamp(0.0, t.span_ms);
        if to <= from {
            return Err(McpError::invalid_params(
                "`to_ms` must lie after `from_ms`",
                None,
            ));
        }
        let columns = args.columns.unwrap_or(40).clamp(1, 200);
        json_result(timeline_json(
            t,
            TimeWindow {
                from_ms: from,
                to_ms: to,
            },
            columns,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0120 v7 AK-14 (tool part): the part's columns, CPU load, waits and GC pauses.
    #[test]
    fn a_part_of_the_recording_in_columns() {
        let text = "jdk.ThreadStart {\n  startTime = 10:00:00.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n\
jdk.ExecutionSample {\n  startTime = 10:00:00.050\n  sampledThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.Busy.inner(long) line: 6\n  ]\n}\n\n\
jdk.CPULoad {\n  startTime = 10:00:00.100\n  jvmUser = 20.00%\n  jvmSystem = 5.00%\n  machineTotal = 50.00%\n}\n\n\
jdk.GarbageCollection {\n  startTime = 10:00:00.200\n  duration = 4 ms\n  name = \"G1New\"\n  cause = \"G1 Evacuation Pause\"\n}\n\n\
jdk.ThreadSleep {\n  startTime = 10:00:00.300\n  duration = 600 ms\n  eventThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.Busy.nap() line: 10\n  ]\n}\n\n\
jdk.ThreadEnd {\n  startTime = 10:00:01.000\n  thread = \"main\" (javaThreadId = 1)\n}\n";
        let p = ferris_idea_profiler::parse_jfr(text);
        let t = p.timeline.as_ref().unwrap();
        let all = timeline_json(t, TimeWindow::whole(t.span_ms), 4);
        assert_eq!(
            all["cpu"],
            json!([{"jvm": 25.0, "machine": 50.0}, {"jvm": 25.0, "machine": 50.0}, {"jvm": 25.0, "machine": 50.0}, {"jvm": 25.0, "machine": 50.0}])
        );
        assert_eq!(all["lanes"][0]["counts"], json!([1, 0, 0, 0]));
        assert_eq!(all["lanes"][0]["waited_ms"], 600.0);
        assert_eq!(all["gc"][0]["start_ms"], 200.0);
        let part = timeline_json(
            t,
            TimeWindow {
                from_ms: 500.0,
                to_ms: 1000.0,
            },
            2,
        );
        assert_eq!(part["lanes"][0]["samples"], 0);
        assert_eq!(
            part["lanes"][0]["waited_ms"], 400.0,
            "only the wait inside the part"
        );
        assert_eq!(part["gc"], json!([]));
        let early = timeline_json(
            t,
            TimeWindow {
                from_ms: 0.0,
                to_ms: 100.0,
            },
            2,
        );
        assert_eq!(early["cpu"][0], Value::Null, "no load measured yet");
    }

    /// SPEC-0120 v8 AK-15 (tool part): types with counts, one type's events with properties,
    /// secrets hidden, an unknown type refused.
    #[test]
    fn types_and_the_events_of_one_type() {
        let text = "jdk.ThreadStart {\n  startTime = 10:00:00.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n\
jdk.InitialEnvironmentVariable {\n  startTime = 10:00:00.001\n  key = \"API_TOKEN\"\n  value = \"s3cr3t\"\n}\n\n\
jdk.ObjectAllocationSample {\n  startTime = 10:00:00.020\n  objectClass = int[] (classLoader = bootstrap)\n  weight = 12,0 kB\n  eventThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.Busy.fill() line: 18\n  ]\n}\n";
        let p = ferris_idea_profiler::parse_jfr(text);
        let t = p.timeline.as_ref().unwrap();
        let all = events_json(t, None, 50).unwrap();
        let names: Vec<&str> = all["types"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["type"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"jdk.ObjectAllocationSample"), "{names:?}");
        let env = events_json(t, Some("jdk.InitialEnvironmentVariable"), 50).unwrap();
        assert_eq!(env["events"][0]["properties"]["value"], "(hidden)");
        assert_eq!(env["events"][0]["properties"]["key"], "\"API_TOKEN\"");
        let alloc = events_json(t, Some("jdk.ObjectAllocationSample"), 50).unwrap();
        assert_eq!(alloc["count"], 1);
        assert_eq!(alloc["events"][0]["thread"], "main");
        assert_eq!(alloc["events"][0]["properties"]["weight"], "12,0 kB");
        assert_eq!(alloc["events"][0]["frames"][0]["line"], 18);
        assert!(events_json(t, Some("jdk.Nothing"), 50).is_err());
    }

    /// SPEC-0120 v9 AK-16 (tool part): bytes per function and the tree.
    #[test]
    fn allocated_bytes_by_function() {
        let text = "jdk.ThreadStart {\n  startTime = 10:00:00.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n\
jdk.ObjectAllocationSample {\n  startTime = 10:00:00.100\n  objectClass = int[] (classLoader = bootstrap)\n  weight = 2,0 MB\n  eventThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.Busy.fill() line: 18\n    demo.Busy.main(String[]) line: 16\n  ]\n}\n";
        let p = ferris_idea_profiler::parse_jfr(text);
        let a = p.allocations().unwrap();
        let v = allocations_json(a, false, 1.0, 16);
        assert_eq!(v["unit"], "bytes");
        assert_eq!(v["total"], 2.0 * 1024.0 * 1024.0);
        assert_eq!(v["hot_spots"][0]["name"], "Busy.fill");
        assert_eq!(v["call_tree"][0]["name"], "Thread main");
        let only = allocations_json(a, true, 1.0, 16);
        assert_eq!(
            only["hot_spots"],
            json!([]),
            "nothing is marked as the project's"
        );
    }
}
