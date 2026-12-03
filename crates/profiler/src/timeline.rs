//! The timeline and the events of a Java recording (`SPEC-0120` v6 behaviours 14 and 15,
//! `SPEC-0136` v4 behaviour 8): one lane per thread and the recording's waiting, GC and thread
//! events, read from the text of `jfr print`.

use serde::{Deserialize, Serialize};

/// Slices a lane's execution samples are counted in.
pub const SLICES: usize = 200;

/// Finer slices kept per lane for the zoomed timeline (`SPEC-0120` v7 behaviour 14): 16 times
/// [`SLICES`], so the deepest zoom still has one count per drawn column.
pub const FINE_SLICES: usize = SLICES * 16;

/// Events kept with a profile; the rest are counted (behaviour 15).
pub const MAX_EVENTS: usize = 5000;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A garbage collection (`jdk.GarbageCollection`).
    Gc,
    /// `Thread.sleep` (`jdk.ThreadSleep`).
    Sleep,
    /// `LockSupport.park` (`jdk.ThreadPark`).
    Park,
    /// `Object.wait`, also behind `Thread.join` (`jdk.JavaMonitorWait`).
    MonitorWait,
    /// Waiting to enter a `synchronized` block (`jdk.JavaMonitorEnter`).
    MonitorEnter,
    /// `jdk.FileRead`.
    FileRead,
    /// `jdk.FileWrite`.
    FileWrite,
    /// `jdk.SocketRead`.
    SocketRead,
    /// `jdk.SocketWrite`.
    SocketWrite,
    /// `jdk.ThreadStart`.
    ThreadStart,
    /// `jdk.ThreadEnd`.
    ThreadEnd,
    /// Any other event type of the recording (`SPEC-0120` v8 behaviour 18).
    Other,
}

impl EventKind {
    /// The kind of a JFR event type, if it is one of behaviour 8.
    pub fn of_jfr(event: &str) -> Option<Self> {
        Some(match event {
            "jdk.GarbageCollection" => Self::Gc,
            "jdk.ThreadSleep" => Self::Sleep,
            "jdk.ThreadPark" => Self::Park,
            "jdk.JavaMonitorWait" => Self::MonitorWait,
            "jdk.JavaMonitorEnter" => Self::MonitorEnter,
            "jdk.FileRead" => Self::FileRead,
            "jdk.FileWrite" => Self::FileWrite,
            "jdk.SocketRead" => Self::SocketRead,
            "jdk.SocketWrite" => Self::SocketWrite,
            "jdk.ThreadStart" => Self::ThreadStart,
            "jdk.ThreadEnd" => Self::ThreadEnd,
            _ => return None,
        })
    }

    /// Whether the thread waits for this long (counted in total time, behaviour 13).
    pub fn waits(self) -> bool {
        !matches!(
            self,
            Self::Gc | Self::ThreadStart | Self::ThreadEnd | Self::Other
        )
    }

    /// The name shown.
    pub fn label(self) -> &'static str {
        match self {
            Self::Gc => "GC",
            Self::Sleep => "Sleep",
            Self::Park => "Park",
            Self::MonitorWait => "Monitor wait",
            Self::MonitorEnter => "Monitor enter",
            Self::FileRead => "File read",
            Self::FileWrite => "File write",
            Self::SocketRead => "Socket read",
            Self::SocketWrite => "Socket write",
            Self::ThreadStart => "Thread start",
            Self::ThreadEnd => "Thread end",
            Self::Other => "Other",
        }
    }
}

/// One frame of an event's stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventFrame {
    /// `Class.method`.
    pub name: String,
    /// Source file as reported and 1-based line, if known.
    pub location: Option<(String, u32)>,
    /// Whether the file is in the project (`SPEC-0120` v5 behaviour 11).
    #[serde(default)]
    pub in_project: bool,
}

/// One event of the recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileEvent {
    /// What happened.
    pub kind: EventKind,
    /// The thread, if the event has one (GC has none).
    pub thread: Option<String>,
    /// Milliseconds from the recording's first record.
    pub start_ms: f64,
    /// How long it took (0 for thread start and end).
    pub duration_ms: f64,
    /// Collector and cause, the monitor's class, the file or host.
    pub detail: String,
    /// The innermost frames, innermost first (at most [`EVENT_FRAMES`]).
    pub frames: Vec<EventFrame>,
    /// The JFR event type, `jdk.ThreadSleep` (empty before v8).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its other fields as `jfr print` wrote them, values that may hold secrets hidden
    /// (v8 behaviour 18).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<(String, String)>,
}

/// Events of each other type kept with a profile, the first by start (v8 behaviour 18).
pub const MAX_PER_TYPE: usize = 200;

/// An event type of the recording with its category, as `jfr metadata` names it (v8
/// behaviour 18).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventType {
    /// `jdk.GarbageCollection`.
    pub name: String,
    /// `Garbage Collection`; the name where the metadata has none.
    pub label: String,
    /// `["Java Virtual Machine", "GC", "Collector"]`; `["Other"]` where the metadata has none.
    pub category: Vec<String>,
    /// Events of the type in the recording.
    pub count: usize,
}

/// A property's value as shown: values that may hold secrets are hidden — environment
/// variables, secret-looking system properties and fields, JVM and program arguments — and
/// another process's command line is cut to its program (v8 behaviour 18, IMP-0607).
pub(crate) fn shown_value(event: &str, key: &str, value: &str) -> String {
    const HIDDEN: &str = "(hidden)";
    let secretish = |k: &str| {
        let k = k.to_ascii_lowercase();
        ["pass", "secret", "token", "credential", "auth", "key"]
            .iter()
            .any(|w| k.contains(w))
    };
    match (event, key) {
        ("jdk.InitialEnvironmentVariable", "value") => HIDDEN.into(),
        ("jdk.InitialSystemProperty", "value") => HIDDEN.into(),
        ("jdk.JVMInformation", "jvmArguments" | "javaArguments" | "jvmFlags") => HIDDEN.into(),
        ("jdk.SystemProcess", "commandLine") => {
            let program = value
                .trim_matches('"')
                .split_whitespace()
                .next()
                .unwrap_or("");
            format!("\"{program}\" (arguments hidden)")
        }
        _ if secretish(key) && key != "key" => HIDDEN.into(),
        _ => value.to_owned(),
    }
}

/// Frames kept per event.
pub const EVENT_FRAMES: usize = 8;

impl ProfileEvent {
    /// Whether `file` is a standard-library frame of the JDK rather than application code.
    fn is_jdk_file(file: &str) -> bool {
        file.starts_with("java/")
            || file.starts_with("javax/")
            || file.starts_with("jdk/")
            || file.starts_with("sun/")
    }

    /// The frame a row shows and Enter opens: the innermost project frame, else the innermost
    /// non-JDK frame with a line, else the innermost frame with a line (behaviour 15).
    pub fn frame(&self) -> Option<&EventFrame> {
        self.frames
            .iter()
            .find(|f| f.in_project && f.location.is_some())
            .or_else(|| {
                self.frames.iter().find(|f| {
                    f.location
                        .as_ref()
                        .is_some_and(|(file, _)| !Self::is_jdk_file(file))
                })
            })
            .or_else(|| self.frames.iter().find(|f| f.location.is_some()))
    }

    /// Whether a frame of the stack is in the project.
    pub fn in_project(&self) -> bool {
        self.frames.iter().any(|f| f.in_project)
    }
}

/// One thread over the recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    /// The thread's name.
    pub thread: String,
    /// Start of its life, ms from the recording's first record.
    pub start_ms: f64,
    /// End of its life.
    pub end_ms: f64,
    /// Its execution samples.
    pub samples: u64,
    /// Execution samples per slice of the recording ([`SLICES`] equal slices).
    pub slices: Vec<u32>,
    /// Time in its waiting events.
    pub waited_ms: f64,
    /// Execution samples per [`FINE_SLICES`] slices (empty in profiles before v7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fine: Vec<u32>,
}

impl Lane {
    /// Execution samples in `columns` equal parts of `from..to` (ms of a recording of `span` ms),
    /// counted from the finest slices the lane has (v7 behaviour 14).
    pub fn counts(&self, span: f64, (from, to): (f64, f64), columns: usize) -> Vec<u32> {
        let src = if self.fine.is_empty() {
            &self.slices
        } else {
            &self.fine
        };
        let mut out = vec![0u32; columns];
        if src.is_empty() || columns == 0 || span <= 0.0 || to <= from {
            return out;
        }
        let width = span / src.len() as f64;
        for (i, n) in src.iter().enumerate().filter(|(_, n)| **n > 0) {
            let mid = (i as f64 + 0.5) * width;
            if mid >= from && mid < to {
                out[(((mid - from) / (to - from)) * columns as f64) as usize % columns] += n;
            }
        }
        out
    }
}

/// The CPU load at one moment (`jdk.CPULoad`, v7 behaviour 14): shares from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CpuLoad {
    /// Milliseconds from the recording's first record.
    pub at_ms: f64,
    /// The JVM's user and system time.
    pub jvm: f64,
    /// The whole machine's.
    pub machine: f64,
}

/// The part of a recording the timeline shows (v7 behaviour 14): the whole recording, or a
/// part of it down to 1/16 after zooming.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeWindow {
    /// Start, ms from the recording's first record.
    pub from_ms: f64,
    /// End.
    pub to_ms: f64,
}

impl TimeWindow {
    /// The whole recording.
    pub fn whole(span: f64) -> Self {
        Self {
            from_ms: 0.0,
            to_ms: span,
        }
    }

    /// Zoomed by `factor` (2 in, 0.5 out) around its middle, at most 16 times and never beyond
    /// the recording.
    pub fn zoomed(self, factor: f64, span: f64) -> Self {
        let width = ((self.to_ms - self.from_ms) / factor).clamp(span / 16.0, span);
        let mid = (self.from_ms + self.to_ms) / 2.0;
        Self::placed(mid - width / 2.0, width, span)
    }

    /// Moved by `share` of its width (negative to the left), never beyond the recording.
    pub fn panned(self, share: f64, span: f64) -> Self {
        let width = self.to_ms - self.from_ms;
        Self::placed(self.from_ms + width * share, width, span)
    }

    fn placed(from: f64, width: f64, span: f64) -> Self {
        let from = from.clamp(0.0, (span - width).max(0.0));
        Self {
            from_ms: from,
            to_ms: from + width,
        }
    }

    /// How many times the recording is wider than the window.
    pub fn zoom(&self, span: f64) -> f64 {
        let w = self.to_ms - self.from_ms;
        if w > 0.0 { span / w } else { 1.0 }
    }
}

/// Lanes and events of a recording (behaviours 14 and 15).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    /// From the first to the last record, in ms.
    pub span_ms: f64,
    /// Threads by start.
    pub lanes: Vec<Lane>,
    /// Events by start, at most [`MAX_EVENTS`].
    pub events: Vec<ProfileEvent>,
    /// Events left out beyond the cap.
    #[serde(default)]
    pub dropped: usize,
    /// Every event type of the recording with its count, by category and label (empty before v8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<EventType>,
    /// Events of the types not in [`events`](Self::events), at most [`MAX_PER_TYPE`] each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other: Vec<ProfileEvent>,
    /// The memory allocated during the run, in bytes, from the recording's allocation samples
    /// (`SPEC-0120` v9 behaviour 13); `None` before v9 and when the JDK recorded none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allocations: Option<Box<crate::model::Profile>>,
    /// The recording's CPU load by time (empty before v7 and when the JDK recorded none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cpu: Vec<CpuLoad>,
}

impl Timeline {
    /// The lane's share of all execution samples.
    pub fn sample_share(&self, lane: &Lane) -> f64 {
        let all: u64 = self.lanes.iter().map(|l| l.samples).sum();
        if all == 0 {
            0.0
        } else {
            lane.samples as f64 / all as f64
        }
    }

    /// The CPU curve over `columns` equal parts of `window` (v7 behaviour 14): per part the
    /// highest JVM and machine load measured in it, else the last one before it; `None` where the
    /// recording has no load yet.
    pub fn cpu_curve(&self, window: TimeWindow, columns: usize) -> Vec<Option<(f64, f64)>> {
        let width = (window.to_ms - window.from_ms) / columns.max(1) as f64;
        (0..columns)
            .map(|i| {
                let (a, b) = (
                    window.from_ms + width * i as f64,
                    window.from_ms + width * (i + 1) as f64,
                );
                let inside = self.cpu.iter().filter(|c| c.at_ms >= a && c.at_ms < b);
                let most = inside.fold(None, |m: Option<(f64, f64)>, c| {
                    Some(m.map_or((c.jvm, c.machine), |(j, m)| {
                        (j.max(c.jvm), m.max(c.machine))
                    }))
                });
                most.or_else(|| {
                    self.cpu
                        .iter()
                        .rev()
                        .find(|c| c.at_ms < a)
                        .map(|c| (c.jvm, c.machine))
                })
            })
            .collect()
    }

    /// The kept events of one type, by start.
    pub fn events_of(&self, name: &str) -> Vec<&ProfileEvent> {
        self.events
            .iter()
            .chain(&self.other)
            .filter(|e| e.name == name)
            .collect()
    }

    /// Takes category and label of each type from the text of `jfr metadata` (v8 behaviour 18):
    /// the annotations `@Name`, `@Label` and `@Category` in front of each event class.
    pub fn set_metadata(&mut self, metadata: &str) {
        let (mut name, mut label, mut category) = (None, None, None);
        let quoted = |t: &str| {
            t.split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let mut known = std::collections::HashMap::new();
        for line in metadata.lines() {
            if let Some(r) = line.strip_prefix("@Name(") {
                name = quoted(r).into_iter().next();
            } else if let Some(r) = line.strip_prefix("@Label(") {
                label = quoted(r).into_iter().next();
            } else if let Some(r) = line.strip_prefix("@Category(") {
                category = Some(quoted(r));
            } else if line.starts_with("class ") {
                if let (Some(n), true) = (name.take(), line.contains("extends jdk.jfr.Event")) {
                    known.insert(n, (label.take(), category.take()));
                }
                (label, category) = (None, None);
            }
        }
        for t in &mut self.types {
            if let Some((l, c)) = known.remove(&t.name) {
                t.label = l.unwrap_or_else(|| t.name.clone());
                t.category = c
                    .filter(|c| !c.is_empty())
                    .unwrap_or_else(|| vec!["Other".into()]);
            }
        }
        self.types
            .sort_by(|a, b| (&a.category, &a.label).cmp(&(&b.category, &b.label)));
    }

    /// Marks the project's frames of every event.
    pub(crate) fn mark_project(&mut self, in_project: &mut dyn FnMut(&str) -> bool) {
        if let Some(a) = &mut self.allocations {
            a.mark_project(in_project);
        }
        for e in self.events.iter_mut().chain(&mut self.other) {
            for f in &mut e.frames {
                f.in_project = f
                    .location
                    .as_ref()
                    .is_some_and(|(file, _)| in_project(file));
            }
        }
    }
}

/// Milliseconds of the day of a JFR time stamp: `07:55:26.051`, with a date before
/// (`2026-11-24 07:55:26,051`) or after in parentheses (`14:48:40.930 (2026-11-28)`, JDK 21).
pub(crate) fn time_of_day_ms(text: &str) -> Option<f64> {
    let mut tokens = text.split_whitespace();
    let t = tokens.find(|tok| tok.contains(':'))?;
    let meridiem = tokens.next();
    let mut parts = t.split(':');
    let mut h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.replace(',', ".").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    match meridiem {
        Some("AM") if (h - 12.0).abs() < f64::EPSILON => h = 0.0,
        Some("PM") if h < 12.0 => h += 12.0,
        _ => {}
    }
    Some(((h * 60.0 + m) * 60.0 + s) * 1000.0)
}

/// Milliseconds of a JFR duration: `3,70 ms`, `301 ms`, `2.05 s`, `51.3 us`, `1 min 3 s`; `None`
/// for `N/A` and the like.
pub(crate) fn duration_ms(text: &str) -> Option<f64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || !words.len().is_multiple_of(2) {
        return None;
    }
    let mut ms = 0.0;
    for pair in words.chunks(2) {
        // A decimal comma (German and other locales); no grouping separators in these values.
        let n: f64 = pair[0].replace(',', ".").parse().ok()?;
        ms += match pair[1] {
            "ns" => n / 1e6,
            "us" | "µs" => n / 1e3,
            "ms" => n,
            "s" => n * 1000.0,
            "min" => n * 60_000.0,
            "h" => n * 3_600_000.0,
            "d" => n * 86_400_000.0,
            _ => return None,
        };
    }
    Some(ms)
}

/// Brings a recording's times of day onto one axis: a recording that runs past midnight
/// continues on the next day. Returns the offset to add to times before noon.
pub(crate) fn midnight_offset(times: impl Iterator<Item = f64>) -> f64 {
    const DAY: f64 = 86_400_000.0;
    let (mut early, mut late) = (false, false);
    for t in times {
        early |= t < DAY / 4.0;
        late |= t > DAY * 3.0 / 4.0;
    }
    if early && late { DAY } else { 0.0 }
}

/// Counts sample times into `n` slices of `span` ([`SLICES`] or [`FINE_SLICES`]).
pub(crate) fn slices(times: &[f64], span: f64, n: usize) -> Vec<u32> {
    let mut out = vec![0u32; n];
    for t in times {
        let i = if span > 0.0 {
            ((t / span) * n as f64) as usize
        } else {
            0
        };
        out[i.min(n - 1)] += 1;
    }
    out
}

/// Bytes of a data amount as `jfr print` writes it: `12,0 kB`, `18.1 MB`, `512 bytes`
/// (units of 1024).
pub(crate) fn bytes(text: &str) -> Option<f64> {
    let mut words = text.split_whitespace();
    let n: f64 = words.next()?.replace(',', ".").parse().ok()?;
    let k = 1024.0_f64;
    let unit = match words.next()? {
        "byte" | "bytes" => 1.0,
        "kB" | "KB" => k,
        "MB" => k * k,
        "GB" => k * k * k,
        "TB" => k * k * k * k,
        _ => return None,
    };
    Some(n * unit)
}

/// A share as `jfr print` writes it: `12,50%` or `12.50%` → 0.125.
pub(crate) fn share(text: &str) -> Option<f64> {
    let n: f64 = text
        .trim()
        .strip_suffix('%')?
        .trim()
        .replace(',', ".")
        .parse()
        .ok()?;
    Some((n / 100.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_times_read_in_either_locale() {
        assert_eq!(duration_ms("3,70 ms"), Some(3.7));
        assert_eq!(duration_ms("3.70 ms"), Some(3.7));
        assert_eq!(duration_ms("301 ms"), Some(301.0));
        assert_eq!(duration_ms("2,05 s"), Some(2050.0));
        assert_eq!(duration_ms("51 us"), Some(0.051));
        assert_eq!(duration_ms("500 ns"), Some(0.0005));
        assert_eq!(duration_ms("1 min 3 s"), Some(63_000.0));
        assert_eq!(duration_ms("N/A"), None);
        assert_eq!(duration_ms("12 parsecs"), None);
        assert_eq!(time_of_day_ms("07:55:26.051"), Some(28_526_051.0));
        assert_eq!(
            time_of_day_ms("2026-11-24 07:55:26,051"),
            Some(28_526_051.0)
        );
        assert_eq!(
            time_of_day_ms("14:48:40.930 (2026-11-28)"),
            Some(53_320_930.0)
        );
        assert_eq!(
            time_of_day_ms("2:48:40.930 PM (2026-11-28)"),
            Some(53_320_930.0)
        );
        assert_eq!(time_of_day_ms("12:00:01.000 AM"), Some(1_000.0));
        assert_eq!(time_of_day_ms("soon"), None);
        let day = 86_400_000.0;
        assert_eq!(midnight_offset([day - 10.0, 5.0].into_iter()), day);
        assert_eq!(midnight_offset([1000.0, 5000.0].into_iter()), 0.0);
    }

    /// SPEC-0120 v7 AK-14: the window zooms and pans within the recording, lanes count their
    /// samples in it, the CPU curve takes the loads measured in each part.
    #[test]
    fn the_timeline_zooms_pans_and_draws_the_cpu_curve() {
        let span = 1600.0;
        let w = TimeWindow::whole(span);
        let z = w.zoomed(2.0, span);
        assert_eq!((z.from_ms, z.to_ms), (400.0, 1200.0));
        assert_eq!(z.zoom(span), 2.0);
        let deepest = (0..10).fold(w, |w, _| w.zoomed(2.0, span));
        assert_eq!(deepest.to_ms - deepest.from_ms, 100.0, "at most 16 times");
        let left = z.panned(-1.0, span);
        assert_eq!(
            (left.from_ms, left.to_ms),
            (0.0, 800.0),
            "never before the start"
        );
        assert_eq!(z.panned(5.0, span).to_ms, span, "never after the end");
        assert_eq!(z.zoomed(0.25, span), w, "never wider than the recording");
        let times: Vec<f64> = vec![10.0, 20.0, 450.0, 1590.0];
        let lane = Lane {
            thread: "main".into(),
            start_ms: 0.0,
            end_ms: span,
            samples: 4,
            slices: slices(&times, span, SLICES),
            waited_ms: 0.0,
            fine: slices(&times, span, FINE_SLICES),
        };
        assert_eq!(lane.counts(span, (0.0, span), 4), vec![2, 1, 0, 1]);
        assert_eq!(
            lane.counts(span, (0.0, 100.0), 10),
            vec![0, 1, 1, 0, 0, 0, 0, 0, 0, 0]
        );
        let old = Lane {
            fine: Vec::new(),
            ..lane.clone()
        };
        assert_eq!(
            old.counts(span, (0.0, 100.0), 2),
            vec![2, 0],
            "coarse before v7"
        );
        let t = Timeline {
            span_ms: span,
            lanes: vec![lane],
            events: Vec::new(),
            dropped: 0,
            types: Vec::new(),
            other: Vec::new(),
            allocations: None,
            cpu: vec![
                CpuLoad {
                    at_ms: 100.0,
                    jvm: 0.25,
                    machine: 0.5,
                },
                CpuLoad {
                    at_ms: 300.0,
                    jvm: 0.75,
                    machine: 0.8,
                },
            ],
        };
        let curve = t.cpu_curve(
            TimeWindow {
                from_ms: 0.0,
                to_ms: 800.0,
            },
            4,
        );
        let (low, high) = (Some((0.25, 0.5)), Some((0.75, 0.8)));
        assert_eq!(
            curve,
            vec![low, high, high, high],
            "the last load carries on"
        );
        let fine = t.cpu_curve(
            TimeWindow {
                from_ms: 0.0,
                to_ms: 800.0,
            },
            16,
        );
        assert_eq!(fine[0], None, "no load measured yet");
        assert_eq!(share("12,50%"), Some(0.125));
        assert_eq!(share("100.00 %"), Some(1.0));
        assert_eq!(share("N/A"), None);
        // v9: allocation weights.
        assert_eq!(bytes("12,0 kB"), Some(12.0 * 1024.0));
        assert_eq!(bytes("1.5 MB"), Some(1.5 * 1024.0 * 1024.0));
        assert_eq!(bytes("512 bytes"), Some(512.0));
        assert_eq!(bytes("N/A"), None);
    }

    /// SPEC-0120 v8 AK-15 (model part): categories and labels from `jfr metadata`, types without
    /// metadata under "Other", secrets hidden.
    #[test]
    fn event_types_take_their_category_and_secrets_stay_hidden() {
        let meta = "@Name(\"java.lang.Class\")\n@Label(\"Java Class\")\nclass Class {\n  @Label(\"Name\")\n  String name;\n}\n\n\
@Name(\"jdk.CPULoad\")\n@Category({\"Operating System\", \"Processor\"})\n@Label(\"CPU Load\")\nclass CPULoad extends jdk.jfr.Event {\n}\n\n\
@Name(\"jdk.ActiveSetting\")\n@Label(\"Recording Setting\")\n@Category(\"Flight Recorder\")\nclass ActiveSetting extends jdk.jfr.Event {\n}\n";
        let ty = |name: &str| EventType {
            name: name.into(),
            label: name.into(),
            category: vec!["Other".into()],
            count: 1,
        };
        let mut t = Timeline {
            span_ms: 1.0,
            lanes: Vec::new(),
            events: Vec::new(),
            dropped: 0,
            types: vec![ty("jdk.CPULoad"), ty("my.Event"), ty("jdk.ActiveSetting")],
            other: Vec::new(),
            allocations: None,
            cpu: Vec::new(),
        };
        t.set_metadata(meta);
        let shown: Vec<(&str, String)> = t
            .types
            .iter()
            .map(|t| (t.label.as_str(), t.category.join(" › ")))
            .collect();
        assert_eq!(
            shown,
            [
                ("Recording Setting", "Flight Recorder".to_owned()),
                ("CPU Load", "Operating System › Processor".to_owned()),
                ("my.Event", "Other".to_owned()),
            ]
        );
        let v = |e: &str, k: &str, val: &str| shown_value(e, k, val);
        assert_eq!(
            v("jdk.InitialEnvironmentVariable", "value", "\"abc\""),
            "(hidden)"
        );
        assert_eq!(
            v("jdk.InitialEnvironmentVariable", "key", "\"HOME\""),
            "\"HOME\""
        );
        assert_eq!(v("jdk.InitialSystemProperty", "value", "\"x\""), "(hidden)");
        assert_eq!(
            v("jdk.JVMInformation", "javaArguments", "\"Main --pw x\""),
            "(hidden)"
        );
        assert_eq!(
            v(
                "jdk.SystemProcess",
                "commandLine",
                "\"/usr/bin/tool --token abc\""
            ),
            "\"/usr/bin/tool\" (arguments hidden)"
        );
        assert_eq!(v("my.Login", "password", "\"x\""), "(hidden)");
        assert_eq!(v("jdk.CPULoad", "machineTotal", "50,00%"), "50,00%");
        assert!(!EventKind::Other.waits());
    }

    #[test]
    fn slices_count_samples_and_events_pick_their_frame() {
        let s = slices(&[0.0, 1.0, 99.9, 100.0], 100.0, SLICES);
        assert_eq!(s.len(), SLICES);
        assert_eq!((s[0], s[2]), (1, 1));
        assert_eq!(s[SLICES - 1], 2, "the last slice takes the end");
        let frame = |name: &str, line: Option<u32>, in_project| EventFrame {
            name: name.into(),
            location: line.map(|l| (format!("{name}.java"), l)),
            in_project,
        };
        let mut e = ProfileEvent {
            kind: EventKind::Sleep,
            thread: Some("worker".into()),
            start_ms: 0.0,
            duration_ms: 300.0,
            detail: String::new(),
            name: String::new(),
            properties: Vec::new(),
            frames: vec![
                frame("Thread.sleep", None, false),
                frame("Helper.pause", Some(4), false),
                frame("Busy.run", Some(10), true),
            ],
        };
        assert_eq!(e.frame().unwrap().name, "Busy.run");
        assert!(e.in_project());
        e.frames[2].in_project = false;
        assert_eq!(e.frame().unwrap().name, "Helper.pause");
        assert!(!e.in_project());
        // JDK 21 Thread.afterSleep/Thread.sleep carry java/lang/Thread.java line numbers;
        // without project marks, the caller frame outside the JDK is preferred.
        let jdk21 = ProfileEvent {
            kind: EventKind::Sleep,
            thread: Some("napper".into()),
            start_ms: 0.0,
            duration_ms: 400.0,
            detail: String::new(),
            name: String::new(),
            properties: Vec::new(),
            frames: vec![
                EventFrame {
                    name: "Thread.afterSleep".into(),
                    location: Some(("java/lang/Thread.java".into(), 474)),
                    in_project: false,
                },
                EventFrame {
                    name: "Thread.sleep".into(),
                    location: Some(("java/lang/Thread.java".into(), 512)),
                    in_project: false,
                },
                EventFrame {
                    name: "Waits.nap".into(),
                    location: Some(("demo/Waits.java".into(), 10)),
                    in_project: false,
                },
            ],
        };
        assert_eq!(
            jdk21.frame().and_then(|f| f.location.clone()),
            Some(("demo/Waits.java".into(), 10))
        );
        assert!(EventKind::Sleep.waits() && !EventKind::Gc.waits());
        assert_eq!(
            EventKind::of_jfr("jdk.JavaMonitorWait"),
            Some(EventKind::MonitorWait)
        );
        assert_eq!(EventKind::of_jfr("jdk.ExecutionSample"), None);
    }
}
