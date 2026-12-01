//! What requests of one session share (`SPEC-0046` v7 behaviours 13 and 14): the cookie jar and
//! the global variables that approved response handler scripts set. Both live in memory only and
//! are lost with the session.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::cookies::CookieJar;

/// The cookies and script globals of one window or one MCP server. Clones share them.
#[derive(Debug, Clone, Default)]
pub struct HttpSession {
    /// Cookies between requests (behaviour 14).
    pub cookies: CookieJar,
    globals: Arc<Mutex<BTreeMap<String, String>>>,
}

impl HttpSession {
    /// An empty session.
    pub fn new() -> Self {
        Self::default()
    }

    /// The globals scripts have set.
    pub fn globals(&self) -> BTreeMap<String, String> {
        self.globals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Replaces the globals with what a script left.
    pub fn set_globals(&self, globals: BTreeMap<String, String>) {
        *self.globals.lock().unwrap_or_else(|e| e.into_inner()) = globals;
    }

    /// Forgets the globals; how many there were.
    pub fn clear_globals(&self) -> usize {
        let mut g = self.globals.lock().unwrap_or_else(|e| e.into_inner());
        let n = g.len();
        g.clear();
        n
    }

    /// `env` with the globals added for names it does not define: the request file's variables
    /// come first, then the environment, then the globals (behaviour 13).
    pub fn variables(&self, env: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut out = env.clone();
        for (k, v) in self.globals() {
            out.entry(k).or_insert(v);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0046` v7 behaviour 13: globals fill names the file and the environment leave open.
    #[test]
    fn globals_come_after_file_and_environment() {
        let session = HttpSession::new();
        session.set_globals(BTreeMap::from([
            ("seen".to_owned(), "/login".to_owned()),
            ("host".to_owned(), "from-script".to_owned()),
        ]));
        let env = BTreeMap::from([("host".to_owned(), "127.0.0.1:8765".to_owned())]);
        let file = crate::parse("@base = /v1\nGET http://{{host}}{{base}}/me?seen={{seen}}\n");
        let resolved = crate::resolve(&file, &session.variables(&env));
        assert_eq!(resolved[0].url, "http://127.0.0.1:8765/v1/me?seen=/login");
        assert!(resolved[0].unresolved.is_empty());
        assert_eq!(session.clone().clear_globals(), 2);
        assert!(session.globals().is_empty(), "clones share the globals");
    }
}
