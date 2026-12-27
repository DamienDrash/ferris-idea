//! The project's file tree events (`SPEC-0026`) from a listing that is made beneath the project's
//! open folder (`SPEC-0317` behaviour 18b); comparing and pairing are the desktop's.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_core::{EXCLUDED_DIRS, FileChange, FileState, Snapshot, diff, settle};

use crate::beneath::{Entry, Meta};

/// Ends the watching when dropped.
pub struct WatchHandle(#[expect(dead_code, reason = "only its end counts")] Arc<()>);

/// Every file of the project without [`EXCLUDED_DIRS`], and the files `extra` in them.
pub fn snapshot(root: &Path, extra: &[PathBuf]) -> std::io::Result<Snapshot> {
    let excluded = |name: &std::ffi::OsStr| EXCLUDED_DIRS.iter().any(|d| name == *d);
    let mut files = Entry::inside(root, Path::new(""), false)?.files(&excluded)?;
    for place in extra {
        let meta = Entry::inside(root, place, false).and_then(|e| e.stat());
        files.extend(meta.ok().filter(|m| m.regular).map(|m| (place.clone(), m)));
    }
    let state = |m: Meta| FileState {
        len: m.len,
        modified: m.modified,
        inode: m.inode,
    };
    Ok(Snapshot {
        files: files.into_iter().map(|(p, m)| (p, state(m))).collect(),
    })
}

/// How long to wait after a look that took `took`.
pub fn pause(interval: Duration, took: Duration, rest: u32) -> Duration {
    interval.max(took.saturating_mul(rest))
}

/// Sends non-empty batches of changes below `root` until the handle is dropped. Between two looks it
/// rests `interval`, and at least `rest` times as long as the last look took.
pub fn watch(
    root: &Path,
    interval: Duration,
    rest: u32,
    extra: Vec<PathBuf>,
) -> std::io::Result<(WatchHandle, mpsc::Receiver<Vec<FileChange>>)> {
    // What the receiver has been told, and the snapshot of the previous tick.
    let mut reported = snapshot(root, &extra)?;
    let mut previous = reported.clone();
    let (alive, root) = (Arc::new(()), root.to_owned());
    let watched = Arc::downgrade(&alive);
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("ferris-idea-watch".into())
        .spawn(move || {
            let mut took = Duration::ZERO;
            loop {
                std::thread::sleep(pause(interval, took, rest));
                if watched.strong_count() == 0 {
                    break;
                }
                // A folder that goes or is swapped during the listing: again at the next tick.
                let began = Instant::now();
                let next = snapshot(&root, &extra);
                took = began.elapsed();
                let Ok(next) = next else {
                    continue;
                };
                let settled = settle(&reported, &previous, &next);
                let changes = diff(&reported, &settled);
                reported = settled;
                previous = next;
                if !changes.is_empty() && tx.send(changes).is_err() {
                    break;
                }
            }
        })?;
    Ok((WatchHandle(alive), rx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_look_is_followed_by_a_long_rest() {
        let ms = Duration::from_millis;
        assert_eq!(pause(ms(100), ms(900), 0), ms(100));
        assert_eq!(pause(ms(2000), ms(5), 200), ms(2000));
        assert_eq!(pause(ms(2000), ms(300), 200), ms(60_000));
    }
}
