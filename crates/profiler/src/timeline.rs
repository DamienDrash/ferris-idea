//! The timeline and the events of a Java recording (`SPEC-0120` v6 behaviours 14 and 15,
//! `SPEC-0136` v4 behaviour 8): one lane per thread and the recording's waiting, GC and thread
//! events, read from the text of `jfr print`.

use serde::{Deserialize, Serialize};

/// Slices a lane's execution samples are counted in.
pub const SLICES: usize = 200;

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
        !matches!(self, Self::Gc | Self::ThreadStart | Self::ThreadEnd)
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

    /// Marks the project's frames of every event.
    pub(crate) fn mark_project(&mut self, in_project: &mut dyn FnMut(&str) -> bool) {
        for e in &mut self.events {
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

/// Counts sample times into [`SLICES`] slices of `span`.
pub(crate) fn slices(times: &[f64], span: f64) -> Vec<u32> {
    let mut out = vec![0u32; SLICES];
    for t in times {
        let i = if span > 0.0 {
            ((t / span) * SLICES as f64) as usize
        } else {
            0
        };
        out[i.min(SLICES - 1)] += 1;
    }
    out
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

    #[test]
    fn slices_count_samples_and_events_pick_their_frame() {
        let s = slices(&[0.0, 1.0, 99.9, 100.0], 100.0);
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
