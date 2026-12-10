//! `subscriptions/listen` of MCP revision `2026-07-28` (`SPEC-0221` v6 behaviours 21–24): a client
//! without a session opens a stream of its project's `notifications/tools/list_changed`.
//!
//! The listeners live on the served project (one HTTP route; one stdio connection), not on the
//! per-request server, in memory only. Each stream belongs to the credential that opened it, one
//! credential holds at most [`MAX_STREAMS`] per project, and a stream ends after
//! [`STREAM_LIFETIME`], when the project is no longer served or when the server stops.

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rmcp::ErrorData as McpError;
use tokio_util::sync::CancellationToken;

use crate::tasks::Owner;

/// Most open streams of one credential on one project (behaviour 23).
pub(crate) const MAX_STREAMS: usize = 8;
/// How long a stream stays open before the server ends it (behaviour 24).
pub(crate) const STREAM_LIFETIME: Duration = Duration::from_secs(60 * 60);

/// Tells one stream that the tool list changed.
pub(crate) type Notify = Arc<dyn Fn() + Send + Sync>;

struct Stream {
    id: u64,
    owner: Owner,
    notify: Notify,
}

/// The open streams of one served project.
pub(crate) struct Listeners {
    /// Cancelled when the project is no longer served: every stream ends.
    root: CancellationToken,
    max: usize,
    lifetime: Duration,
    /// Whether the tool list of the listeners follows the server's offer: a stdio connection's
    /// does, an HTTP route's does not (behaviour 22: groups count per request there).
    follows_offer: bool,
    open: Mutex<Vec<Stream>>,
    next: AtomicU64,
}

/// The place of one open stream; dropping it frees the place (behaviour 23).
pub(crate) struct Place {
    listeners: Arc<Listeners>,
    id: u64,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.listeners.lock().retain(|s| s.id != self.id);
    }
}

impl Listeners {
    /// The listeners of a stdio connection: told when `find_tools` widens its offer.
    pub(crate) fn for_connection() -> Arc<Self> {
        Self::with_limits(MAX_STREAMS, STREAM_LIFETIME, true)
    }

    /// The listeners of an HTTP route, whose requests' tool lists do not change.
    pub(crate) fn for_route() -> Arc<Self> {
        Self::with_limits(MAX_STREAMS, STREAM_LIFETIME, false)
    }

    fn with_limits(max: usize, lifetime: Duration, follows_offer: bool) -> Arc<Self> {
        Arc::new(Self {
            root: CancellationToken::new(),
            max,
            lifetime,
            follows_offer,
            open: Mutex::default(),
            next: AtomicU64::new(0),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Stream>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Opens a stream of `owner`; refused while `owner` holds [`MAX_STREAMS`] (behaviour 23).
    pub(crate) fn open(self: &Arc<Self>, owner: &Owner, notify: Notify) -> Result<Place, McpError> {
        let mut open = self.lock();
        if open.iter().filter(|s| s.owner == *owner).count() >= self.max {
            return Err(McpError::invalid_request(
                format!(
                    "too many listen streams: at most {} per token and project; close one first",
                    self.max
                ),
                None,
            ));
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        open.push(Stream {
            id,
            owner: owner.clone(),
            notify,
        });
        Ok(Place {
            listeners: self.clone(),
            id,
        })
    }

    /// Waits until the stream ends: `closed` (the client went away or cancelled), the lifetime, or
    /// [`Self::shutdown`] (behaviour 24).
    pub(crate) async fn hold(&self, closed: impl Future<Output = ()>) {
        tokio::select! {
            () = closed => {}
            () = self.root.cancelled() => {}
            () = tokio::time::sleep(self.lifetime) => {}
        }
    }

    /// The tools offered changed: every listener of a connection hears of it (behaviour 22).
    pub(crate) fn tools_changed(&self) {
        if !self.follows_offer {
            return;
        }
        let notify: Vec<Notify> = self.lock().iter().map(|s| s.notify.clone()).collect();
        for n in notify {
            n();
        }
    }

    /// Ends every stream (the project is no longer served, behaviour 24).
    pub(crate) fn shutdown(&self) {
        self.root.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn counter() -> (Arc<AtomicUsize>, Notify) {
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        (
            count,
            Arc::new(move || {
                c.fetch_add(1, Ordering::Relaxed);
            }),
        )
    }

    /// SPEC-0221 v6 AK-16: the limit is per credential, and a closed stream frees its place.
    #[test]
    fn streams_are_bounded_per_credential() {
        let listeners = Listeners::with_limits(2, STREAM_LIFETIME, true);
        let (a, b) = (Owner::from_credential(b"a"), Owner::from_credential(b"b"));
        let (_, n) = counter();
        let first = listeners.open(&a, n.clone()).unwrap();
        let _second = listeners.open(&a, n.clone()).unwrap();
        let refused = listeners.open(&a, n.clone()).err().unwrap();
        assert_eq!(refused.code, rmcp::model::ErrorCode::INVALID_REQUEST);
        assert!(refused.message.contains("at most 2"), "{}", refused.message);
        // Another credential is not counted against them.
        let _other = listeners.open(&b, n.clone()).unwrap();
        drop(first);
        assert!(listeners.open(&a, n).is_ok());
    }

    /// SPEC-0221 v6 AK-16: a stream ends at its lifetime and at shutdown.
    #[tokio::test]
    async fn streams_end_at_their_lifetime_and_at_shutdown() {
        let short = Listeners::with_limits(8, Duration::from_millis(50), true);
        tokio::time::timeout(Duration::from_secs(5), short.hold(std::future::pending()))
            .await
            .expect("ended at its lifetime");
        let long = Listeners::for_route();
        let held = {
            let long = long.clone();
            tokio::spawn(async move { long.hold(std::future::pending()).await })
        };
        long.shutdown();
        tokio::time::timeout(Duration::from_secs(5), held)
            .await
            .expect("ended at shutdown")
            .unwrap();
    }

    /// SPEC-0221 v6 AK-16: a changed list reaches a connection's listeners, none of a route's.
    #[test]
    fn a_changed_list_reaches_connection_listeners_only() {
        let owner = Owner::from_credential(b"");
        let connection = Listeners::for_connection();
        let (count, n) = counter();
        let place = connection.open(&owner, n).unwrap();
        connection.tools_changed();
        assert_eq!(count.load(Ordering::Relaxed), 1);
        drop(place);
        connection.tools_changed();
        assert_eq!(count.load(Ordering::Relaxed), 1);

        let route = Listeners::for_route();
        let (count, n) = counter();
        let _place = route.open(&owner, n).unwrap();
        route.tools_changed();
        assert_eq!(count.load(Ordering::Relaxed), 0);
    }
}
