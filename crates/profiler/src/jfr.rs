//! Java programs under JDK Flight Recorder (`SPEC-0136`): the JVM records one execution sample per
//! millisecond, and the JDK's own `jfr print` turns the recording into text, which becomes one call
//! tree per thread. The recording's waiting, GC and thread events become total time, a timeline
//! and an event list (`SPEC-0136` v4 behaviour 8, `SPEC-0120` v6 behaviours 13–15).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::model::{LineCosts, Profile, ProfileNode, Unit};
use crate::timeline::{
    CpuLoad, EVENT_FRAMES, EventFrame, EventKind, EventType, FINE_SLICES, Lane, MAX_EVENTS,
    MAX_PER_TYPE, ProfileEvent, SLICES, Timeline, bytes, duration_ms, midnight_offset, share,
    shown_value, slices, time_of_day_ms,
};

/// JVM option that records execution samples every millisecond and the CPU load every 100 ms
/// into `{out}` (JDK 17 or newer); the recorder's start-up messages are kept out of the program's
/// output.
pub const RECORDING: [&str; 2] = [
    "-Xlog:jfr+startup=error",
    "-XX:StartFlightRecording=filename={out},settings=profile,jdk.ExecutionSample#period=1ms,\
jdk.CPULoad#period=100ms",
];

/// Arguments of `jfr` that print every event of the recording with its whole stack
/// (`SPEC-0136` v6 behaviour 8).
pub const PRINT: [&str; 3] = ["print", "--stack-depth", "64"];

/// Arguments of `jfr` that print the event types with their labels and categories.
pub const METADATA: [&str; 1] = ["metadata"];

/// One frame as `jfr print` writes it: `demo.Busy.inner(long) line: 6`.
#[derive(Debug, Clone)]
struct Frame {
    /// `Busy.inner`.
    name: String,
    /// `demo`, if the class has a package.
    package: Option<String>,
    /// `demo/Busy.java` and the line, if the frame has one.
    location: Option<(String, u32)>,
}

fn frame(line: &str) -> Option<Frame> {
    let line = line.trim();
    let (method, rest) = line.split_once('(')?;
    let number = rest
        .rsplit_once("line:")
        .and_then(|(_, n)| n.trim().parse::<u32>().ok());
    let (class, method) = method.rsplit_once('.')?;
    let (package, simple) = match class.rsplit_once('.') {
        Some((p, s)) => (Some(p.to_owned()), s),
        None => (None, class),
    };
    // The source file is named after the outermost class: `Busy$Inner` lives in `Busy.java`.
    let outer = simple.split('$').next().unwrap_or(simple);
    let file = match &package {
        Some(p) => format!("{}/{outer}.java", p.replace('.', "/")),
        None => format!("{outer}.java"),
    };
    Some(Frame {
        name: format!("{simple}.{method}"),
        package,
        location: number.map(|n| (file, n)),
    })
}

/// A method in a calling context: name, package and source file (lines differ between samples).
type Key = (String, Option<String>, Option<String>);

/// A tree of methods with costs while reading.
#[derive(Default, Clone)]
struct Tree {
    count: f64,
    /// Cost per line; the busiest line is where the method's row jumps to.
    lines: BTreeMap<u32, f64>,
    children: BTreeMap<Key, Tree>,
}

impl Tree {
    /// Adds `weight` along `stack` (innermost first).
    fn add(&mut self, stack: &[Frame], weight: f64) {
        self.count += weight;
        let mut node = self;
        for f in stack.iter().rev() {
            let file = f.location.as_ref().map(|(file, _)| file.clone());
            node = node
                .children
                .entry((f.name.clone(), f.package.clone(), file))
                .or_default();
            node.count += weight;
            if let Some((_, line)) = &f.location {
                *node.lines.entry(*line).or_default() += weight;
            }
        }
    }

    /// The tree with every cost times `factor`.
    fn scaled(&self, factor: f64) -> Tree {
        Tree {
            count: self.count * factor,
            lines: self.lines.iter().map(|(l, n)| (*l, n * factor)).collect(),
            children: self
                .children
                .iter()
                .map(|(k, t)| (k.clone(), t.scaled(factor)))
                .collect(),
        }
    }

    /// Adds `other`'s costs to this tree.
    fn merge(&mut self, other: Tree) {
        self.count += other.count;
        for (l, n) in other.lines {
            *self.lines.entry(l).or_default() += n;
        }
        for (k, t) in other.children {
            self.children.entry(k).or_default().merge(t);
        }
    }

    fn node(self, (name, package, file): Key) -> ProfileNode {
        let mut node = ProfileNode::leaf(&name, self.count);
        node.module = package;
        let line = self
            .lines
            .iter()
            .max_by(|(la, a), (lb, b)| {
                a.partial_cmp(b)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(lb.cmp(la))
            })
            .map(|(line, _)| *line);
        node.location = file.zip(line);
        node.children = self.children.into_iter().map(|(k, t)| t.node(k)).collect();
        node
    }
}

/// One record of `jfr print`: `jdk.ThreadSleep { … }`.
#[derive(Default)]
struct Record {
    event: String,
    /// Time of day in ms.
    start: Option<f64>,
    duration: Option<f64>,
    /// `sampledThread` or `eventThread`.
    event_thread: Option<String>,
    /// `thread` of thread start and end.
    thread: Option<String>,
    fields: BTreeMap<String, String>,
    stack: Vec<Frame>,
    /// A frame of the recorder itself (`jdk.jfr.`).
    own: bool,
}

/// `"main" (javaThreadId = 1)` → `main`.
fn thread_name(value: &str) -> Option<String> {
    let rest = value.trim().strip_prefix('"')?;
    Some(rest.split('"').next().unwrap_or("").to_owned())
}

/// Reads the records of `jfr print` one by one.
fn records(text: &str) -> Vec<Record> {
    let mut out = Vec::new();
    let mut current: Option<Record> = None;
    let mut in_stack = false;
    for line in text.lines() {
        let Some(r) = current.as_mut() else {
            if !line.starts_with(' ')
                && let Some(event) = line.trim_end().strip_suffix(" {")
            {
                current = Some(Record {
                    event: event.trim().to_owned(),
                    ..Record::default()
                });
                in_stack = false;
            }
            continue;
        };
        let t = line.trim();
        if in_stack {
            if t == "]" {
                in_stack = false;
            } else {
                if t.starts_with("jdk.jfr.") {
                    r.own = true;
                }
                if let Some(f) = frame(t) {
                    r.stack.push(f);
                }
            }
            continue;
        }
        if line.trim_end() == "}" {
            out.extend(current.take());
            continue;
        }
        if t == "stackTrace = [" {
            in_stack = true;
            continue;
        }
        let Some((key, value)) = t.split_once(" = ") else {
            continue;
        };
        match key {
            "startTime" => r.start = time_of_day_ms(value),
            "duration" => r.duration = duration_ms(value),
            "sampledThread" | "eventThread" => r.event_thread = thread_name(value),
            "thread" => r.thread = thread_name(value),
            _ => {
                r.fields.insert(key.to_owned(), value.trim().to_owned());
            }
        }
    }
    out
}

/// The detail a row of the event list shows (behaviour 15).
fn detail(kind: EventKind, fields: &BTreeMap<String, String>) -> String {
    let get = |k: &str| {
        fields
            .get(k)
            .map(|v| v.trim_matches('"').to_owned())
            .filter(|v| !v.is_empty() && v != "N/A")
    };
    // `java.lang.Thread (classLoader = bootstrap)` → `java.lang.Thread`.
    let class = |k: &str| get(k).map(|v| v.split(" (").next().unwrap_or("").to_owned());
    let joined = |parts: Vec<Option<String>>, sep: &str| {
        parts.into_iter().flatten().collect::<Vec<_>>().join(sep)
    };
    match kind {
        EventKind::Gc => joined(vec![get("name"), get("cause")], " · "),
        // The JDK writes the time in its own locale (`1,50 s`); the detail uses one form.
        EventKind::Sleep => get("time")
            .and_then(|t| duration_ms(&t))
            .map(|ms| {
                if ms >= 1000.0 {
                    format!("for {:.2} s", ms / 1000.0)
                } else {
                    format!("for {ms:.0} ms")
                }
            })
            .unwrap_or_default(),
        EventKind::Park => class("parkedClass").unwrap_or_default(),
        EventKind::MonitorWait | EventKind::MonitorEnter => {
            class("monitorClass").unwrap_or_default()
        }
        EventKind::FileRead | EventKind::FileWrite => get("path").unwrap_or_default(),
        EventKind::SocketRead | EventKind::SocketWrite => joined(
            vec![get("host").or_else(|| get("address")), get("port")],
            ":",
        ),
        EventKind::ThreadStart => get("parentThread")
            .and_then(|p| thread_name(&format!("\"{p}")))
            .map(|p| format!("from {p}"))
            .unwrap_or_default(),
        EventKind::ThreadEnd | EventKind::Other => String::new(),
    }
}

/// One event of the list: its kind, thread, start, duration, detail, innermost frames, JFR type
/// and the other fields as properties, secrets hidden (v6 behaviour 15, v8 behaviour 18).
fn event(r: &Record, kind: EventKind, thread: Option<String>, start: f64) -> ProfileEvent {
    ProfileEvent {
        kind,
        thread,
        start_ms: start,
        duration_ms: r.duration.unwrap_or(0.0).max(0.0),
        detail: detail(kind, &r.fields),
        frames: r
            .stack
            .iter()
            .take(EVENT_FRAMES)
            .map(|f| EventFrame {
                name: f.name.clone(),
                location: f.location.clone(),
                in_project: false,
            })
            .collect(),
        name: r.event.clone(),
        properties: r
            .fields
            .iter()
            .map(|(k, v)| (k.clone(), shown_value(&r.event, k, v)))
            .collect(),
    }
}

/// Builds the profile from the text of `jfr print` ([`PRINT`]). Every sample counts one
/// millisecond of its thread; samples of the recorder itself (`jdk.jfr.` frames, while it starts)
/// are left out. With time stamps, the events give total time and the timeline
/// (`SPEC-0120` v6 behaviours 13–15).
pub fn parse_jfr(text: &str) -> Profile {
    let mut threads: BTreeMap<String, Tree> = BTreeMap::new();
    let mut total = 0u64;
    // Every line of a sample's stack, once per sample (SPEC-0136 v3 behaviour 7).
    let mut lines = LineCosts::default();
    // The same per thread, and the lines of each thread's waits, for total time.
    let mut thread_lines: BTreeMap<String, LineCosts> = BTreeMap::new();
    let mut wait_lines: BTreeMap<String, LineCosts> = BTreeMap::new();
    // Times of each thread's samples, the waiting time per thread, life events.
    let mut sample_times: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut waits: BTreeMap<String, Tree> = BTreeMap::new();
    let mut waited: BTreeMap<String, f64> = BTreeMap::new();
    let mut started: BTreeMap<String, f64> = BTreeMap::new();
    let mut ended: BTreeMap<String, f64> = BTreeMap::new();
    let mut events: Vec<ProfileEvent> = Vec::new();
    let mut cpu: Vec<CpuLoad> = Vec::new();
    // Every type's count and the events of the other types (v8 behaviour 18).
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut other: Vec<ProfileEvent> = Vec::new();
    // Allocated bytes per thread at the allocating stacks (v9 behaviour 13).
    let mut allocs: BTreeMap<String, Tree> = BTreeMap::new();
    let all = records(text);
    let offset = midnight_offset(all.iter().filter_map(|r| r.start));
    let at = |t: f64| if t < 43_200_000.0 { t + offset } else { t };
    for r in all {
        let start = r.start.map(at);
        *counts.entry(r.event.clone()).or_default() += 1;
        if r.event == "jdk.ExecutionSample" {
            if r.stack.is_empty() || r.own {
                continue;
            }
            let thread = r.event_thread.unwrap_or_default();
            total += 1;
            let frames = || {
                r.stack
                    .iter()
                    .rev()
                    .map(|f| (f.name.as_str(), f.location.as_ref()))
            };
            lines.add(frames(), 1.0);
            thread_lines
                .entry(thread.clone())
                .or_default()
                .add(frames(), 1.0);
            threads
                .entry(thread.clone())
                .or_default()
                .add(&r.stack, 1.0);
            if let Some(t) = start {
                sample_times.entry(thread).or_default().push(t);
            }
            continue;
        }
        if r.event == "jdk.CPULoad" {
            let get = |k: &str| r.fields.get(k).and_then(|v| share(v));
            if let (Some(at), Some(machine)) = (start, get("machineTotal")) {
                let jvm = get("jvmUser").unwrap_or(0.0) + get("jvmSystem").unwrap_or(0.0);
                cpu.push(CpuLoad {
                    at_ms: at,
                    jvm: jvm.min(1.0),
                    machine,
                });
            }
        }
        if r.event == "jdk.ObjectAllocationSample"
            && !r.own
            && let Some(weight) = r.fields.get("weight").and_then(|w| bytes(w))
        {
            allocs
                .entry(r.event_thread.clone().unwrap_or_default())
                .or_default()
                .add(&r.stack, weight);
        }
        let Some(kind) = EventKind::of_jfr(&r.event) else {
            if let Some(start) = start {
                other.push(event(
                    &r,
                    EventKind::Other,
                    r.event_thread.clone().or(r.thread.clone()),
                    start,
                ));
            }
            continue;
        };
        let Some(start) = start else {
            continue;
        };
        let thread = match kind {
            EventKind::ThreadStart | EventKind::ThreadEnd => {
                r.thread.clone().or(r.event_thread.clone())
            }
            EventKind::Gc => None,
            _ => r.event_thread.clone(),
        };
        let duration = r.duration.unwrap_or(0.0).max(0.0);
        if let Some(name) = &thread {
            match kind {
                EventKind::ThreadStart => {
                    started.insert(name.clone(), start);
                }
                EventKind::ThreadEnd => {
                    ended.insert(name.clone(), start);
                }
                k if k.waits() => {
                    waits
                        .entry(name.clone())
                        .or_default()
                        .add(&r.stack, duration);
                    wait_lines.entry(name.clone()).or_default().add(
                        r.stack
                            .iter()
                            .rev()
                            .map(|f| (f.name.as_str(), f.location.as_ref())),
                        duration / 1000.0,
                    );
                    *waited.entry(name.clone()).or_default() += duration;
                }
                _ => {}
            }
        }
        events.push(event(&r, kind, thread, start));
    }
    let first = sample_times
        .values()
        .flatten()
        .copied()
        .chain(events.iter().map(|e| e.start_ms))
        .fold(f64::INFINITY, f64::min);
    let timeline_and_total = first.is_finite().then(|| {
        for c in &mut cpu {
            c.at_ms -= first;
        }
        let last = sample_times
            .values()
            .flatten()
            .copied()
            .chain(events.iter().map(|e| e.start_ms + e.duration_ms))
            .fold(first, f64::max);
        total_and_timeline(
            &threads,
            (&thread_lines, &mut wait_lines),
            (waits, &waited),
            &sample_times,
            (&started, &ended),
            (events, cpu),
            (first, last),
        )
    });
    let mut roots: Vec<ProfileNode> = threads
        .into_iter()
        .map(|(name, t)| {
            let mut n = t.node((format!("Thread {name}"), None, None));
            n.finish();
            n
        })
        .collect();
    sort_roots(&mut roots);
    let (total_time, timeline) = match timeline_and_total {
        Some((p, mut t)) => {
            for e in &mut other {
                e.start_ms -= first;
            }
            other.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
            let mut kept: BTreeMap<String, usize> = BTreeMap::new();
            other.retain(|e| {
                let n = kept.entry(e.name.clone()).or_default();
                *n += 1;
                *n <= MAX_PER_TYPE
            });
            t.other = other;
            t.allocations = allocations(allocs).map(Box::new);
            t.types = counts
                .into_iter()
                .map(|(name, count)| EventType {
                    label: name.clone(),
                    category: vec!["Other".into()],
                    name,
                    count,
                })
                .collect();
            (Some(Box::new(p)), Some(t))
        }
        None => (None, None),
    };
    Profile {
        engine: "JFR".into(),
        unit: Unit::Samples,
        total: total as f64,
        roots,
        notes: Vec::new(),
        lines: lines.finish(),
        total_time,
        timeline,
    }
}

/// The allocations profile: bytes per thread at the allocating stacks, `None` without any.
fn allocations(threads: BTreeMap<String, Tree>) -> Option<Profile> {
    let mut roots: Vec<ProfileNode> = threads
        .into_iter()
        .map(|(name, t)| {
            let mut n = t.node((format!("Thread {name}"), None, None));
            n.finish();
            n
        })
        .collect();
    sort_roots(&mut roots);
    let total: f64 = roots.iter().map(|r| r.total).sum();
    (total > 0.0).then(|| Profile {
        engine: "JFR".into(),
        unit: Unit::Bytes,
        total,
        roots,
        notes: vec![
            "Allocations are sampled by the JDK: each sample stands for the bytes allocated since the one before.".into(),
        ],
        lines: Vec::new(),
        total_time: None,
        timeline: None,
    })
}

fn sort_roots(roots: &mut [ProfileNode]) {
    roots.sort_by(|a, b| {
        b.total
            .partial_cmp(&a.total)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// Total time in seconds and the timeline (`SPEC-0120` v6 behaviours 13–15): each thread's life
/// is its waits at their stacks plus the rest shared equally among its execution samples.
fn total_and_timeline(
    cpu: &BTreeMap<String, Tree>,
    (cpu_lines, wait_lines): (
        &BTreeMap<String, LineCosts>,
        &mut BTreeMap<String, LineCosts>,
    ),
    (mut waits, waited): (BTreeMap<String, Tree>, &BTreeMap<String, f64>),
    sample_times: &BTreeMap<String, Vec<f64>>,
    (started, ended): (&BTreeMap<String, f64>, &BTreeMap<String, f64>),
    (mut events, mut loads): (Vec<ProfileEvent>, Vec<CpuLoad>),
    (first, last): (f64, f64),
) -> (Profile, Timeline) {
    let span = (last - first).max(0.0);
    let mut names: Vec<String> = cpu.keys().chain(waits.keys()).cloned().collect();
    names.sort();
    names.dedup();
    let mut roots = Vec::new();
    let mut lanes = Vec::new();
    let mut lines = LineCosts::default();
    for name in &names {
        let start = started.get(name).copied().unwrap_or(first).max(first);
        let end = ended
            .get(name)
            .copied()
            .unwrap_or(last)
            .min(last)
            .max(start);
        let wait = waited.get(name).copied().unwrap_or(0.0);
        let samples = cpu.get(name).map(|t| t.count).unwrap_or(0.0);
        let mut tree = Tree::default();
        if samples > 0.0 {
            let rest = (end - start - wait).max(0.0);
            let factor = rest / samples / 1000.0;
            tree.merge(cpu[name].scaled(factor));
            if let Some(l) = cpu_lines.get(name) {
                lines.merge(l.scaled(factor));
            }
        }
        if let Some(w) = waits.remove(name) {
            tree.merge(w.scaled(1.0 / 1000.0));
        }
        if let Some(l) = wait_lines.remove(name) {
            lines.merge(l);
        }
        let mut node = tree.node((format!("Thread {name}"), None, None));
        node.finish();
        roots.push(node);
        let times: Vec<f64> = sample_times
            .get(name)
            .map(|v| v.iter().map(|t| t - first).collect())
            .unwrap_or_default();
        lanes.push(Lane {
            thread: name.clone(),
            start_ms: start - first,
            end_ms: end - first,
            samples: samples as u64,
            slices: slices(&times, span, SLICES),
            waited_ms: wait,
            fine: slices(&times, span, FINE_SLICES),
        });
    }
    sort_roots(&mut roots);
    lanes.sort_by(|a, b| {
        a.start_ms
            .partial_cmp(&b.start_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.thread.cmp(&b.thread))
    });
    for e in &mut events {
        e.start_ms -= first;
    }
    events.sort_by(|a, b| {
        a.start_ms
            .partial_cmp(&b.start_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let dropped = events.len().saturating_sub(MAX_EVENTS);
    events.truncate(MAX_EVENTS);
    let total = roots.iter().map(|r| r.total).sum();
    (
        Profile {
            engine: "JFR".into(),
            unit: Unit::Seconds,
            total,
            roots,
            notes: Vec::new(),
            lines: lines.finish(),
            total_time: None,
            timeline: None,
        },
        Timeline {
            span_ms: span,
            lanes,
            events,
            dropped,
            types: Vec::new(),
            other: Vec::new(),
            allocations: None,
            cpu: {
                loads.retain(|c| c.at_ms >= 0.0 && c.at_ms <= span);
                loads.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));
                loads
            },
        },
    )
}

/// Whether `program` starts a JVM directly.
pub fn is_java(program: &str) -> bool {
    Path::new(program)
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "java" || n == "java.exe")
}

/// The `jfr` tool of the JDK that runs `java`: next to it (following links), else in `JAVA_HOME`
/// (the configuration's, then the environment's), else the macOS default JDK, else on `PATH`.
pub fn jfr_tool(java: &str, env: &BTreeMap<String, String>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    let java = Path::new(java);
    if java.components().count() > 1 {
        let real = java.canonicalize().unwrap_or_else(|_| java.to_path_buf());
        if let Some(dir) = real.parent() {
            candidates.push(dir.join("jfr"));
        }
    }
    let home = env
        .get("JAVA_HOME")
        .cloned()
        .or_else(|| std::env::var("JAVA_HOME").ok());
    if let Some(home) = home {
        candidates.push(Path::new(&home).join("bin/jfr"));
    }
    if cfg!(target_os = "macos")
        && let Ok(out) = std::process::Command::new("/usr/libexec/java_home").output()
        && out.status.success()
    {
        let home = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        candidates.push(Path::new(&home).join("bin/jfr"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|d| d.join("jfr")));
    }
    candidates.into_iter().find(|c| c.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::EventKind;

    const PRINTED: &str = "jdk.ExecutionSample {
  startTime = 15:17:40.299
  sampledThread = \"main\" (javaThreadId = 1)
  state = \"STATE_RUNNABLE\"
  stackTrace = [
    jdk.jfr.internal.Utils.isSettingVisible(Control, boolean) line: 617
    jdk.jfr.Recording.start() line: 184
  ]
}

jdk.ExecutionSample {
  startTime = 15:17:40.304
  sampledThread = \"main\" (javaThreadId = 1)
  state = \"STATE_RUNNABLE\"
  stackTrace = [
    demo.Busy.inner(long) line: 6
    demo.Busy.outer() line: 11
    demo.Busy.main(String[]) line: 15
  ]
}

jdk.ExecutionSample {
  sampledThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    demo.Busy.inner(long) line: 6
    demo.Busy.outer() line: 11
    demo.Busy.main(String[]) line: 15
  ]
}

jdk.ExecutionSample {
  sampledThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    demo.Busy$Cache.get(Object) line: 30
    demo.Busy.main(String[]) line: 16
  ]
}

jdk.ExecutionSample {
  sampledThread = \"pool-1-thread-1\" (javaThreadId = 21)
  stackTrace = [
    java.lang.Thread.sleep(long)
    Plain.run() line: 3
  ]
}
";

    #[test]
    fn samples_become_a_tree_per_thread_without_the_recorder() {
        let p = parse_jfr(PRINTED);
        assert_eq!(p.total, 4.0);
        assert_eq!(p.roots[0].name, "Thread main");
        let main = &p.roots[0].children[0];
        assert_eq!(main.name, "Busy.main");
        assert_eq!(main.module.as_deref(), Some("demo"));
        assert_eq!(main.location, Some(("demo/Busy.java".into(), 15)));
        assert_eq!(main.total, 3.0);
        let outer = &main.children[0];
        assert_eq!((outer.name.as_str(), outer.total), ("Busy.outer", 2.0));
        assert_eq!(outer.children[0].self_cost, 2.0);
        // Nested classes live in the outer class's file; a native frame has no line.
        let cache = &main.children[1];
        assert_eq!(cache.location, Some(("demo/Busy.java".into(), 30)));
        let worker = &p.roots[1];
        assert_eq!(worker.name, "Thread pool-1-thread-1");
        assert_eq!(worker.children[0].location, Some(("Plain.java".into(), 3)));
        assert_eq!(worker.children[0].children[0].location, None);
        let hot = crate::hot_spots(&p);
        assert_eq!(hot[0].name, "Busy.inner");
        assert_eq!(hot[0].self_cost, 2.0);
    }

    /// Two threads over 1 s: `main` runs 2 samples and waits 400 ms in `Thread.join`; `worker`
    /// starts at 100 ms, sleeps 300 ms and runs 1 sample; one GC (SPEC-0120 v6, SPEC-0136 v4).
    const EVENTS: &str = "jdk.ThreadStart {
  startTime = 10:00:00.000
  thread = \"main\" (javaThreadId = 1)
  parentThread = N/A
  eventThread = \"main\" (javaThreadId = 1)
}

jdk.ExecutionSample {
  startTime = 10:00:00.050
  sampledThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    demo.Busy.inner(long) line: 6
    demo.Busy.main(String[]) line: 15
  ]
}

jdk.ThreadStart {
  startTime = 10:00:00.100
  thread = \"worker\" (javaThreadId = 17)
  parentThread = \"main\" (javaThreadId = 1)
  eventThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    java.lang.Thread.start() line: 800
    demo.Busy.main(String[]) line: 13
  ]
}

jdk.ThreadSleep {
  startTime = 10:00:00.100
  duration = 300 ms
  time = 300 ms
  eventThread = \"worker\" (javaThreadId = 17)
  stackTrace = [
    java.lang.Thread.sleep(long)
    demo.Busy.lambda$main$0() line: 10
    java.lang.Thread.run() line: 840
  ]
}

jdk.CPULoad {
  startTime = 10:00:00.250
  jvmUser = 40,00%
  jvmSystem = 5,00%
  machineTotal = 60,50%
}

jdk.GarbageCollection {
  startTime = 10:00:00.200
  duration = 3,70 ms
  gcId = 0
  name = \"G1New\"
  cause = \"G1 Evacuation Pause\"
  sumOfPauses = 3,70 ms
}

jdk.JavaMonitorWait {
  startTime = 10:00:00.500
  duration = 0,4 s
  monitorClass = java.lang.Thread (classLoader = bootstrap)
  eventThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    java.lang.Object.wait(long)
    java.lang.Thread.join(long) line: 1313
    demo.Busy.main(String[]) line: 19
    ...
  ]
}

jdk.ExecutionSample {
  startTime = 10:00:00.450
  sampledThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    demo.Busy.inner(long) line: 6
    demo.Busy.main(String[]) line: 15
  ]
}

jdk.ExecutionSample {
  startTime = 10:00:00.500
  sampledThread = \"worker\" (javaThreadId = 17)
  stackTrace = [
    demo.Busy.inner(long) line: 6
    demo.Busy.lambda$main$0() line: 11
  ]
}

jdk.ThreadEnd {
  startTime = 10:00:00.900
  thread = \"worker\" (javaThreadId = 17)
  eventThread = \"worker\" (javaThreadId = 17)
}

jdk.ThreadEnd {
  startTime = 10:00:01.000
  thread = \"main\" (javaThreadId = 1)
  eventThread = \"main\" (javaThreadId = 1)
}
";

    #[test]
    fn events_give_total_time_a_timeline_and_an_event_list() {
        let mut p = parse_jfr(EVENTS);
        // CPU time as before: three samples.
        assert_eq!(p.total, 3.0);
        assert_eq!(p.unit, Unit::Samples);
        let total = p.total_time.as_deref().expect("total time");
        assert_eq!(total.unit, Unit::Seconds);
        let thread = |name: &str| total.roots.iter().find(|r| r.name == name).unwrap();
        // Each thread's total is its life: main 0–1000 ms, worker 100–900 ms.
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(thread("Thread main").total, 1.0));
        assert!(close(thread("Thread worker").total, 0.8));
        assert!(close(total.total, 1.8));
        // main waited 400 ms in join; the other 600 ms go to its two samples in `inner`.
        let main = &thread("Thread main").children[0];
        assert_eq!(main.name, "Busy.main");
        let join = main
            .children
            .iter()
            .find(|c| c.name == "Thread.join")
            .unwrap();
        assert!(close(join.total, 0.4));
        let inner = main
            .children
            .iter()
            .find(|c| c.name == "Busy.inner")
            .unwrap();
        assert!(close(inner.total, 0.6));
        // worker slept 300 ms; its one sample carries the rest, 500 ms.
        let hot = crate::hot_spots(total);
        let sleep = hot.iter().find(|h| h.name == "Thread.sleep").unwrap();
        assert!(close(sleep.self_cost, 0.3));
        assert_eq!(hot[0].name, "Busy.inner");
        assert!(close(hot[0].self_cost, 1.1));
        // Lines in total time: the sleeping and the joining line carry their waits, the loop
        // its share of the rest (main 600 ms, worker 500 ms).
        let lines = total.line_costs();
        let line = |l: u32| {
            lines
                .iter()
                .find(|c| c.file == "demo/Busy.java" && c.line == l)
                .map(|c| c.total)
                .unwrap_or(0.0)
        };
        assert!(close(line(10), 0.3), "{lines:?}");
        assert!(close(line(19), 0.4), "{lines:?}");
        assert!(close(line(6), 1.1), "{lines:?}");
        assert!(close(line(11), 0.5), "{lines:?}");

        let t = p.timeline.as_ref().expect("timeline");
        assert!(close(t.span_ms, 1000.0));
        let lanes: Vec<_> = t
            .lanes
            .iter()
            .map(|l| {
                (
                    l.thread.as_str(),
                    l.start_ms,
                    l.end_ms,
                    l.samples,
                    l.waited_ms,
                )
            })
            .collect();
        assert_eq!(
            lanes,
            [
                ("main", 0.0, 1000.0, 2, 400.0),
                ("worker", 100.0, 900.0, 1, 300.0)
            ]
        );
        assert_eq!(t.lanes[0].slices.iter().sum::<u32>(), 2);
        // v7: the finer slices and the CPU load from the same recording.
        assert_eq!(t.lanes[0].fine.len(), crate::timeline::FINE_SLICES);
        assert_eq!(t.lanes[0].fine.iter().sum::<u32>(), 2);
        assert_eq!(t.cpu.len(), 1);
        assert!(close(t.cpu[0].at_ms, 250.0) && close(t.cpu[0].jvm, 0.45));
        assert!(close(t.cpu[0].machine, 0.605));
        // v8: every type counted, the other types' events kept with their properties.
        let count = |n: &str| t.types.iter().find(|x| x.name == n).map(|x| x.count);
        assert_eq!(count("jdk.ExecutionSample"), Some(3));
        assert_eq!(count("jdk.CPULoad"), Some(1));
        let load = t.events_of("jdk.CPULoad");
        assert_eq!(load.len(), 1);
        assert_eq!(load[0].kind, EventKind::Other);
        assert!(
            load[0]
                .properties
                .contains(&("machineTotal".into(), "60,50%".into())),
            "{:?}",
            load[0].properties
        );
        assert_eq!(t.events_of("jdk.GarbageCollection").len(), 1);
        assert!(t.allocations.is_none(), "no allocation samples");
        assert_eq!(t.lanes[0].slices[10], 1, "the sample at 50 ms");
        assert!((t.sample_share(&t.lanes[0]) - 2.0 / 3.0).abs() < 1e-9);
        let rows: Vec<_> = t
            .events
            .iter()
            .map(|e| {
                (
                    e.kind,
                    e.thread.as_deref(),
                    e.start_ms,
                    e.duration_ms,
                    e.detail.as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (EventKind::ThreadStart, Some("main"), 0.0, 0.0, ""),
                (
                    EventKind::ThreadStart,
                    Some("worker"),
                    100.0,
                    0.0,
                    "from main"
                ),
                (EventKind::Sleep, Some("worker"), 100.0, 300.0, "for 300 ms"),
                (
                    EventKind::Gc,
                    None,
                    200.0,
                    3.7,
                    "G1New · G1 Evacuation Pause"
                ),
                (
                    EventKind::MonitorWait,
                    Some("main"),
                    500.0,
                    400.0,
                    "java.lang.Thread"
                ),
                (EventKind::ThreadEnd, Some("worker"), 900.0, 0.0, ""),
                (EventKind::ThreadEnd, Some("main"), 1000.0, 0.0, ""),
            ]
        );
        // The frame of a row: the project's frame once marked, else the innermost with a line.
        let sleep = &t.events[2];
        assert_eq!(sleep.frame().unwrap().name, "Busy.lambda$main$0");
        let root =
            crate::project::tests::workspace("jfr-events", &["src/main/java/demo/Busy.java"]);
        let mut index = crate::SourceIndex::new(&root);
        p.mark_project(&mut |f| index.in_project(f));
        let t = p.timeline.as_ref().unwrap();
        assert!(t.events[4].in_project());
        assert_eq!(
            t.events[4].frame().unwrap().location,
            Some(("demo/Busy.java".into(), 19))
        );
        assert!(!t.events[3].in_project(), "GC has no stack");
        let total = p.total_time.as_deref().unwrap();
        assert!(total.roots[0].children[0].in_project);
        let _ = std::fs::remove_dir_all(&root);
        // Stored and read back as it was; an older profile without the fields reads as before.
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Profile>(&json).unwrap(), p);
        let old = parse_jfr(PRINTED);
        let mut plain = serde_json::to_value(&old).unwrap();
        plain.as_object_mut().unwrap().remove("total_time");
        plain.as_object_mut().unwrap().remove("timeline");
        let read: Profile = serde_json::from_value(plain).unwrap();
        assert!(read.total_time.is_none() && read.timeline.is_none());
    }

    #[test]
    fn a_recording_past_midnight_and_the_event_cap() {
        let mut text = String::from(
            "jdk.ExecutionSample {\n  startTime = 23:59:59.900\n  sampledThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.A.run() line: 3\n  ]\n}\n\n",
        );
        for i in 0..(crate::timeline::MAX_EVENTS + 3) {
            text.push_str(&format!(
                "jdk.ThreadPark {{\n  startTime = 00:00:00.{:03}\n  duration = 10 us\n  parkedClass = java.util.concurrent.locks.ReentrantLock$NonfairSync (classLoader = bootstrap)\n  eventThread = \"main\" (javaThreadId = 1)\n}}\n\n",
                i % 1000
            ));
        }
        let p = parse_jfr(&text);
        let t = p.timeline.unwrap();
        assert_eq!(t.events.len(), crate::timeline::MAX_EVENTS);
        assert_eq!(t.dropped, 3);
        // The park events after midnight come after the sample before it.
        assert!((t.events[0].start_ms - 100.0).abs() < 1e-6);
        assert_eq!(
            t.events[0].detail,
            "java.util.concurrent.locks.ReentrantLock$NonfairSync"
        );
        assert!((t.span_ms - 1099.01).abs() < 1e-6);
    }

    /// SPEC-0120 v9 AK-16 (model part): allocation samples become bytes per thread and stack.
    #[test]
    fn allocation_samples_become_an_allocations_profile() {
        let sample = |t: &str, thread: &str, weight: &str, frame: &str| {
            format!(
                "jdk.ObjectAllocationSample {{\n  startTime = 10:00:00.{t}\n  objectClass = int[] (classLoader = bootstrap)\n  weight = {weight}\n  eventThread = \"{thread}\" (javaThreadId = 1)\n  stackTrace = [\n    {frame}\n    demo.Waits.main(String[]) line: 16\n  ]\n}}\n\n"
            )
        };
        let text = [
            "jdk.ThreadStart {\n  startTime = 10:00:00.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n".to_owned(),
            sample("100", "main", "3,0 MB", "demo.Waits.fill() line: 18"),
            sample("200", "main", "1,0 MB", "demo.Waits.fill() line: 18"),
            sample("300", "main", "512 kB", "demo.Waits.small() line: 22"),
        ]
        .concat();
        let p = parse_jfr(&text);
        let a = p.allocations().expect("allocations");
        assert_eq!(a.unit, Unit::Bytes);
        assert_eq!(a.total, 4.5 * 1024.0 * 1024.0);
        let hot = crate::model::hot_spots(a);
        assert_eq!(hot[0].name, "Waits.fill");
        assert_eq!(hot[0].self_cost, 4.0 * 1024.0 * 1024.0);
        assert_eq!(a.roots[0].name, "Thread main");
        let events = &p.timeline.as_ref().unwrap();
        assert_eq!(events.events_of("jdk.ObjectAllocationSample").len(), 3);
    }

    #[test]
    fn the_sleep_detail_has_one_form_whatever_the_locale() {
        let fields = |t: &str| BTreeMap::from([("time".to_owned(), t.to_owned())]);
        assert_eq!(detail(EventKind::Sleep, &fields("1,50 s")), "for 1.50 s");
        assert_eq!(detail(EventKind::Sleep, &fields("300 ms")), "for 300 ms");
        assert_eq!(detail(EventKind::Sleep, &fields("N/A")), "");
    }

    #[test]
    fn java_programs_are_recognised() {
        assert!(is_java("java"));
        assert!(is_java("/opt/jdk/bin/java"));
        assert!(!is_java("javac"));
        assert!(!is_java("kotlin"));
    }

    // SPEC-0136 v3 behaviour 7: every line of a sample once, self at the innermost line; the JDK's
    // frames are outside the project.
    #[test]
    fn lines_count_once_per_sample_and_jdk_frames_are_outside() {
        let text = "jdk.ExecutionSample {
  sampledThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    java.util.Objects.equals(Object, Object) line: 64
    demo.Tree.walk(Node) line: 9
    demo.Tree.walk(Node) line: 9
    demo.Tree.main(String[]) line: 20
  ]
}

jdk.ExecutionSample {
  sampledThread = \"main\" (javaThreadId = 1)
  stackTrace = [
    demo.Tree.walk(Node) line: 7
    demo.Tree.main(String[]) line: 20
  ]
}
";
        let mut p = parse_jfr(text);
        let lines = p.line_costs();
        let get = |f: &str, l: u32| {
            lines
                .iter()
                .find(|c| c.file == f && c.line == l)
                .map(|c| (c.total, c.self_cost))
        };
        assert_eq!(get("demo/Tree.java", 9), Some((1.0, 0.0)), "recursion once");
        assert_eq!(get("demo/Tree.java", 7), Some((1.0, 1.0)));
        assert_eq!(get("demo/Tree.java", 20), Some((2.0, 0.0)));
        assert_eq!(get("java/util/Objects.java", 64), Some((1.0, 1.0)));
        // The method's row keeps its busiest line; the lines keep all of them.
        let root = crate::project::tests::workspace("jfr-lines", &["src/main/java/demo/Tree.java"]);
        let mut index = crate::SourceIndex::new(&root);
        p.mark_project(&mut |f| index.in_project(f));
        let hot = crate::hot_spots(&p);
        let equals = hot.iter().find(|h| h.name == "Objects.equals").unwrap();
        let walk = hot.iter().find(|h| h.name == "Tree.walk").unwrap();
        assert!(!equals.in_project && walk.in_project);
        assert!(p.roots[0].is_thread());
        let _ = std::fs::remove_dir_all(&root);
    }
}
