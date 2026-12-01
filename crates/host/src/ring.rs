//! Output kept for a window that reattaches (`SPEC-0318` behaviours 19 and 23): the last 1 MiB of
//! a terminal's or a run's output, and the stream it currently goes to. Offsets count the bytes
//! produced since the start, so a window can reattach where it stopped (v2 protocol detail 5).
//! Other members of a project room watch it on streams of their own, each behind a queue, so a
//! watcher that stops reading never slows the producer (`SPEC-0323` v11 behaviour 72).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex};

use ferris_idea_session::StreamOut;

/// Bytes kept per output.
pub const KEPT: usize = 1 << 20;
/// Chunks queued per watcher before it counts as too slow.
pub const WATCH_QUEUE: usize = 64;

/// What a watcher's thread gets.
enum Watch {
    Data(Vec<u8>),
    Close(String),
}

/// A watcher's queue; one place more than [`WATCH_QUEUE`], so the closing word always fits.
struct Watcher {
    tx: SyncSender<Watch>,
    pending: Arc<AtomicUsize>,
}

impl Watcher {
    /// Queues `bytes`; `false` (and the watcher told `too slow`) when its queue is full.
    fn send(&self, bytes: &[u8]) -> bool {
        if self.pending.load(Ordering::SeqCst) >= WATCH_QUEUE {
            self.close("too slow");
            return false;
        }
        self.pending.fetch_add(1, Ordering::SeqCst);
        self.tx.try_send(Watch::Data(bytes.to_vec())).is_ok()
    }

    fn close(&self, reason: &str) {
        let _ = self.tx.try_send(Watch::Close(reason.to_owned()));
    }
}

#[derive(Default)]
struct Inner {
    kept: VecDeque<u8>,
    /// Bytes produced since the start; `kept` holds the last of them.
    total: u64,
    out: Option<Arc<StreamOut>>,
    ended: Option<String>,
    watchers: Vec<Watcher>,
}

impl Inner {
    /// Offset of the oldest kept byte.
    fn first(&self) -> u64 {
        self.total - self.kept.len() as u64
    }
}

/// One output: what was produced lately and where it goes now.
#[derive(Clone, Default)]
pub struct Output(Arc<Mutex<Inner>>);

impl Output {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keeps `bytes` and sends them to the current stream; a stream that fails is dropped (the
    /// window reattaches later).
    pub fn push(&self, bytes: &[u8]) {
        let out = {
            let mut g = self.lock();
            g.kept.extend(bytes);
            g.total += bytes.len() as u64;
            let over = g.kept.len().saturating_sub(KEPT);
            g.kept.drain(..over);
            // A full queue: the watcher stopped reading; it is closed, never waited for.
            g.watchers.retain(|w| w.send(bytes));
            g.out.clone()
        };
        if let Some(out) = out
            && !out.write(bytes)
        {
            let mut g = self.lock();
            if g.out.as_ref().is_some_and(|o| Arc::ptr_eq(o, &out)) {
                g.out = None;
            }
        }
    }

    /// Where a stream attached at `from` starts: `from` when it is still kept, else the oldest kept
    /// byte (`None`: everything kept).
    pub fn start_for(&self, from: Option<u64>) -> u64 {
        let g = self.lock();
        let first = g.first();
        from.map_or(first, |f| f.clamp(first, g.total))
    }

    /// Sends the output from offset `start` (see [`Output::start_for`]) to `out`, then everything
    /// new; replaces an earlier stream. Output produced while the kept part is sent is sent too:
    /// the stream takes over under the lock only once it has caught up.
    pub fn attach(&self, out: StreamOut, start: u64) {
        let out = Arc::new(out);
        let mut sent = {
            let mut g = self.lock();
            if let Some(old) = g.out.take() {
                old.close("replaced");
            }
            start.clamp(g.first(), g.total)
        };
        loop {
            let chunk = {
                let mut g = self.lock();
                if sent < g.first() {
                    // More than the kept size arrived meanwhile: go on from the oldest kept byte.
                    sent = g.first();
                }
                if sent == g.total {
                    match g.ended.clone() {
                        Some(reason) => {
                            drop(g);
                            out.close(&reason);
                        }
                        None => g.out = Some(Arc::clone(&out)),
                    }
                    return;
                }
                let skip = (sent - g.first()) as usize;
                let chunk: Vec<u8> = g.kept.iter().skip(skip).copied().collect();
                sent = g.total;
                chunk
            };
            if !out.write(&chunk) {
                return;
            }
        }
    }

    /// Sends the output from offset `start` to `out` for a watcher that is not the owner: read
    /// only, behind a queue of its own (`SPEC-0323` v11 behaviour 72). Returns at once.
    pub fn watch(&self, out: StreamOut, start: u64) {
        let (tx, rx) = sync_channel::<Watch>(WATCH_QUEUE + 1);
        let pending = Arc::new(AtomicUsize::new(0));
        let w = Watcher {
            tx,
            pending: Arc::clone(&pending),
        };
        {
            let mut g = self.lock();
            let from = start.clamp(g.first(), g.total);
            let skip = (from - g.first()) as usize;
            let kept: Vec<u8> = g.kept.iter().skip(skip).copied().collect();
            if !kept.is_empty() {
                w.send(&kept);
            }
            match g.ended.clone() {
                Some(reason) => w.close(&reason),
                None => g.watchers.push(w),
            }
        }
        std::thread::spawn(move || {
            let reason = loop {
                match rx.recv() {
                    Ok(Watch::Data(bytes)) => {
                        pending.fetch_sub(1, Ordering::SeqCst);
                        if !out.write(&bytes) {
                            return;
                        }
                    }
                    Ok(Watch::Close(reason)) => break reason,
                    Err(_) => break "ended".to_owned(),
                }
            };
            out.close(&reason);
        });
    }

    /// Closes every watcher's stream with `reason` (sharing ended); the owner's stays.
    pub fn unwatch(&self, reason: &str) {
        let watchers = std::mem::take(&mut self.lock().watchers);
        for w in watchers {
            w.close(reason);
        }
    }

    /// The producer ended: the stream is closed with `reason`.
    pub fn end(&self, reason: &str) {
        let (out, watchers) = {
            let mut g = self.lock();
            g.ended = Some(reason.to_owned());
            (g.out.take(), std::mem::take(&mut g.watchers))
        };
        for w in watchers {
            w.close(reason);
        }
        if let Some(out) = out {
            out.close(reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_count_everything_produced_and_start_inside_what_is_kept() {
        let o = Output::default();
        o.push(b"hello ");
        o.push(b"world");
        assert_eq!(o.lock().total, 11);
        assert_eq!(o.start_for(None), 0);
        assert_eq!(o.start_for(Some(6)), 6);
        assert_eq!(o.start_for(Some(99)), 11);
        let big = vec![b'x'; KEPT];
        o.push(&big);
        assert_eq!(o.start_for(Some(3)), 11, "the oldest kept byte");
    }

    /// SPEC-0323 v11 AK-44 (queue part): a watcher that stops reading is dropped at a full queue
    /// and told `too slow`; pushing never waits for it.
    #[test]
    fn a_full_watcher_queue_drops_the_watcher_without_waiting() {
        let (tx, rx) = sync_channel::<Watch>(WATCH_QUEUE + 1);
        let pending = Arc::new(AtomicUsize::new(0));
        let o = Output::default();
        o.lock().watchers.push(Watcher { tx, pending });
        let t0 = std::time::Instant::now();
        for _ in 0..(WATCH_QUEUE + 10) {
            o.push(b"line\n");
        }
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        assert!(o.lock().watchers.is_empty());
        let got: Vec<Watch> = rx.try_iter().collect();
        assert_eq!(got.len(), WATCH_QUEUE + 1);
        assert!(matches!(got.last(), Some(Watch::Close(r)) if r == "too slow"));
    }
}
