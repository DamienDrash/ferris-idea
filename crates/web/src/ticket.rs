//! Single-use tickets (`SPEC-0325` v4 behaviour 11): a credential buys one at `POST /ticket`, the
//! upgrade spends it. Only the ticket's SHA-256 is kept, with the address that asked and an expiry.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use ring::digest;
use ring::rand::{SecureRandom, SystemRandom};

/// The subprotocol every upgrade asks for and the `101` selects.
pub const SUBPROTOCOL: &str = "ferris-idea-session";

/// The prefix of the subprotocol entry that carries the ticket.
pub const TICKET_PREFIX: &str = "ferris-idea-ticket.";

/// How long a ticket stays valid.
pub const LIFETIME: Duration = Duration::from_secs(10);

/// The most tickets outstanding at once.
pub const MAX_OUTSTANDING: usize = 64;

struct Pending<T> {
    what: T,
    from: IpAddr,
    until: Instant,
}

/// The outstanding tickets; `T` is what the credential admitted.
pub struct Tickets<T> {
    map: HashMap<[u8; 32], Pending<T>>,
    lifetime: Duration,
}

/// Why no ticket was issued.
#[derive(Debug, PartialEq, Eq)]
pub enum IssueError {
    /// Too many outstanding.
    Full,
    /// No randomness.
    Random,
}

fn hash(ticket: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(digest::digest(&digest::SHA256, ticket.as_bytes()).as_ref());
    out
}

impl<T> Tickets<T> {
    /// An empty store whose tickets live `lifetime`.
    pub fn new(lifetime: Duration) -> Self {
        Self {
            map: HashMap::new(),
            lifetime,
        }
    }

    /// Issues a ticket for `what`, valid only from `from`. Returns its 64 hex digits.
    pub fn issue(&mut self, what: T, from: IpAddr) -> Result<String, IssueError> {
        let now = Instant::now();
        self.map.retain(|_, p| now < p.until);
        if self.map.len() >= MAX_OUTSTANDING {
            return Err(IssueError::Full);
        }
        let mut raw = [0u8; 32];
        SystemRandom::new()
            .fill(&mut raw)
            .map_err(|_| IssueError::Random)?;
        let ticket = ferris_idea_session::hello::hex(&raw);
        self.map.insert(
            hash(&ticket),
            Pending {
                what,
                from,
                until: now + self.lifetime,
            },
        );
        Ok(ticket)
    }

    /// Spends a ticket: once, before its expiry, from the address it was issued to. A ticket
    /// shown from another address is spent too, so a stolen one is worth nothing to anybody.
    pub fn redeem(&mut self, ticket: &str, from: IpAddr) -> Option<T> {
        let pending = self.map.remove(&hash(ticket))?;
        (pending.from == from && Instant::now() < pending.until).then_some(pending.what)
    }
}

/// The ticket out of a `Sec-WebSocket-Protocol` value: the list must name [`SUBPROTOCOL`] and
/// exactly one ticket entry.
pub fn from_protocols(value: &str) -> Option<&str> {
    let entries: Vec<&str> = value.split(',').map(str::trim).collect();
    if !entries.contains(&SUBPROTOCOL) {
        return None;
    }
    let mut tickets = entries.iter().filter_map(|e| e.strip_prefix(TICKET_PREFIX));
    let ticket = tickets.next()?;
    if tickets.next().is_some() || ticket.len() != 64 {
        return None;
    }
    Some(ticket)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    const THERE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 2));

    #[test]
    fn ak16_a_ticket_is_spent_once_and_only_from_its_address() {
        let mut t = Tickets::new(LIFETIME);
        let a = t.issue("owner", HERE).unwrap();
        assert_eq!(a.len(), 64);
        assert_eq!(t.redeem(&a, HERE), Some("owner"));
        assert_eq!(t.redeem(&a, HERE), None, "used");
        let b = t.issue("owner", HERE).unwrap();
        assert_eq!(t.redeem(&b, THERE), None, "another address");
        assert_eq!(t.redeem(&b, HERE), None, "and then spent");
        assert_eq!(t.redeem(&"0".repeat(64), HERE), None, "never issued");
    }

    #[test]
    fn ak16_a_ticket_expires() {
        let mut t = Tickets::new(Duration::from_millis(20));
        let a = t.issue((), HERE).unwrap();
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(t.redeem(&a, HERE), None);
    }

    #[test]
    fn ak16_outstanding_tickets_are_capped() {
        let mut t = Tickets::new(LIFETIME);
        for _ in 0..MAX_OUTSTANDING {
            t.issue((), HERE).unwrap();
        }
        assert_eq!(t.issue((), HERE), Err(IssueError::Full));
    }

    #[test]
    fn ak16_the_protocol_list_needs_the_session_and_one_ticket() {
        let ticket = "a".repeat(64);
        let good = format!("{SUBPROTOCOL}, {TICKET_PREFIX}{ticket}");
        assert_eq!(from_protocols(&good), Some(ticket.as_str()));
        assert_eq!(from_protocols(&format!("{TICKET_PREFIX}{ticket}")), None);
        assert_eq!(from_protocols(SUBPROTOCOL), None);
        let two = format!("{good}, {TICKET_PREFIX}{ticket}");
        assert_eq!(from_protocols(&two), None);
        assert_eq!(
            from_protocols(&format!("{SUBPROTOCOL}, {TICKET_PREFIX}abc")),
            None
        );
    }
}
