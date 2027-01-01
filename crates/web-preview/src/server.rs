//! The IDE asks an allowed host for a page (`SPEC-0395` behaviour 14, `SPEC-0396` behaviours 2 and 3); the helper has no network.
//! The page sees an address of our own, `ferris-preview://host-<number>/<path>`.

use std::net::{SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use ferris_idea_http::{ExchangeLimits, Target, exchange_at};

use crate::files::MAX_FILE;
use crate::hosts::{self, Host};
use crate::rules;
use crate::session::lock;

const LIMITS: ExchangeLimits = ExchangeLimits {
    step: Duration::from_secs(10),
    whole: Duration::from_secs(30),
    bytes: MAX_FILE,
};
const MAX_REDIRECTS: usize = 5;
/// Header fields of the page's request that are passed on, besides those that begin with `x-`. No cookie: the IDE has none.
const PASSED_ON: &[&str] = &["accept", "accept-language", "authorization", "content-type"];

/// Why an address of a host was not answered.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unanswered {
    /// Not the address of one host in plain characters.
    #[error("not the address of a server")]
    Address,
    /// No person allowed this host for the project.
    #[error("{0} is not allowed")]
    NotAllowed(String),
    /// The name leads to an address it must not lead to.
    #[error("{0} leads to an address of this computer or a private network")]
    LeadsInside(String),
    /// A connection that stays open (behaviour 3).
    #[error("a live connection is not passed on")]
    Live,
    /// The server gave no answer that can be used.
    #[error("{0}")]
    Silent(String),
}

/// One request of a page.
pub(crate) struct Request<'a> {
    pub method: &'a str,
    /// `ferris-preview://host-<number>/…`
    pub address: &'a str,
    pub headers: &'a [(String, String)],
    pub body: &'a [u8],
}

/// Looks a name up.
type Resolve = fn(&str, u16) -> Vec<SocketAddr>;

fn system(name: &str, port: u16) -> Vec<SocketAddr> {
    (name, port)
        .to_socket_addrs()
        .map(Iterator::collect)
        .unwrap_or_default()
}

/// The hosts one preview has shown, by number, and where the permissions are kept.
pub(crate) struct Servers {
    root: PathBuf,
    file: Option<PathBuf>,
    shown: Mutex<Vec<Host>>,
    resolve: Resolve,
}

type Answer = ferris_idea_http::Exchanged;

impl Servers {
    pub(crate) fn new(root: &Path, file: Option<PathBuf>) -> Self {
        Self {
            root: root.to_path_buf(),
            file,
            shown: Mutex::default(),
            resolve: system,
        }
    }

    /// Asked at every request, so that a permission that is taken back ends at once.
    fn is_allowed(&self, host: &Host) -> bool {
        let hosts = self.file.as_deref().map(|f| hosts::allowed(f, &self.root));
        matches!(hosts, Some(Ok(hosts)) if hosts.contains(host))
    }

    /// Our own address for `address` of a host that is allowed.
    pub(crate) fn own_address(&self, address: &str) -> Result<String, Unanswered> {
        let (host, target) = Host::of(address).ok_or(Unanswered::Address)?;
        if !self.is_allowed(&host) {
            return Err(Unanswered::NotAllowed(host.to_string()));
        }
        let mut shown = lock(&self.shown);
        let number = shown.iter().position(|h| *h == host).unwrap_or_else(|| {
            shown.push(host);
            shown.len() - 1
        });
        let end = address.find('#').map_or("", |at| &address[at..]);
        Ok(format!("{}{number}{}{end}", rules::HOST, target.path))
    }

    /// The host and the path one of our own addresses stands for.
    fn target(&self, address: &str) -> Option<(Host, Target)> {
        let rest = address.strip_prefix(rules::HOST)?;
        let (number, path) = rest.split_at(rest.find('/')?);
        let host = lock(&self.shown)
            .get(number.parse::<usize>().ok()?)?
            .clone();
        Host::of(&format!("{host}{path}"))
    }

    pub(crate) fn answer(&self, request: &Request<'_>) -> Result<Answer, Unanswered> {
        let (mut host, mut target) = self.target(request.address).ok_or(Unanswered::Address)?;
        let asks = |name: &str, what: &str| {
            request
                .headers
                .iter()
                .any(|(n, v)| n.eq_ignore_ascii_case(name) && v.contains(what))
        };
        if asks("accept", "text/event-stream") {
            return Err(Unanswered::Live);
        }
        let mut headers: Vec<_> = request
            .headers
            .iter()
            .filter(|(n, _)| {
                let n = n.to_ascii_lowercase();
                PASSED_ON.contains(&n.as_str()) || n.starts_with("x-")
            })
            .cloned()
            .collect();
        headers.push(("Accept-Encoding".into(), "identity".into()));
        let mut method = request.method.to_owned();
        let mut body = request.body;
        for _ in 0..=MAX_REDIRECTS {
            // Judged again at every step: another host needs a permission of its own.
            if !self.is_allowed(&host) {
                return Err(Unanswered::NotAllowed(host.to_string()));
            }
            // Judged is the address that is then connected to; the name is not looked up again in between.
            let found = (self.resolve)(&target.host, target.port);
            let judged: Vec<_> = found.iter().filter(|a| host.may_lead_to(a.ip())).collect();
            if judged.is_empty() {
                return Err(if found.is_empty() {
                    Unanswered::Silent(format!("no address for {host}"))
                } else {
                    Unanswered::LeadsInside(host.to_string())
                });
            }
            let mut sent = headers.clone();
            if !matches!(method.as_str(), "GET" | "HEAD") {
                sent.push(("Origin".into(), origin(&host)));
            }
            let mut got = Err(Unanswered::Silent(format!("no answer from {host}")));
            for addr in judged {
                match exchange_at(*addr, &method, &target, &sent, body, &LIMITS) {
                    Ok(answer) => {
                        got = Ok(answer);
                        break;
                    }
                    Err(e) => got = Err(Unanswered::Silent(e.to_string())),
                }
                // Asking a second address could do a thing twice.
                if !matches!(method.as_str(), "GET" | "HEAD") {
                    break;
                }
            }
            let (status, response, bytes) = got?;
            let field = |name: &str| {
                response
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(name))
                    .map(|(_, v)| v.as_str())
            };
            let next = field("location").filter(|_| matches!(status, 301 | 302 | 303 | 307 | 308));
            let Some(next) = next else {
                let kind = field("content-type").unwrap_or("application/octet-stream");
                let kind = vec![("Content-Type".to_owned(), kind.to_owned())];
                return Ok((status, kind, bytes));
            };
            let base = format!("{host}{}", target.path);
            let next = ferris_idea_http::resolve_url(&base, next).ok_or(Unanswered::Address)?;
            let own = self.own_address(&next)?;
            // A page has to stand under the address it is redirected to, or its own links would lead elsewhere. The engine
            // follows no redirect of a protocol of ours, so the page is sent on by its text.
            if asks("accept", "text/html") {
                let text = format!(
                    "<!doctype html><meta http-equiv=\"refresh\" content=\"0;url={}\">",
                    escaped(&own)
                );
                let kind = (
                    "Content-Type".to_owned(),
                    "text/html; charset=utf-8".to_owned(),
                );
                return Ok((200, vec![kind], text.into_bytes()));
            }
            let other = Host::of(&next).ok_or(Unanswered::Address)?;
            if other.0 != host {
                // What a page gives one host is not for another.
                headers.retain(|(n, _)| !n.eq_ignore_ascii_case("authorization"));
            }
            (host, target) = other;
            if status == 303 || (matches!(status, 301 | 302) && method == "POST") {
                method = "GET".into();
                body = b"";
                headers.retain(|(n, _)| !n.eq_ignore_ascii_case("content-type"));
            }
        }
        Err(Unanswered::Silent("too many redirects".into()))
    }
}

/// The host as a browser names it in `Origin`: without the scheme's own port.
fn origin(host: &Host) -> String {
    let full = host.to_string();
    let own = if full.starts_with("https:") {
        ":443"
    } else {
        ":80"
    };
    full.strip_suffix(own).unwrap_or(&full).to_owned()
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::Arc;

    /// A server that answers by path and remembers what it was asked.
    fn server(answers: &'static [(&'static str, &'static str)]) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let to = asked.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut bytes = [0; 4096];
                let n = stream.read(&mut bytes).unwrap_or(0);
                let text = String::from_utf8_lossy(&bytes[..n]).into_owned();
                let path = text.split(' ').nth(1).unwrap_or_default().to_owned();
                lock(&to).push(text);
                let answer = answers.iter().find(|(p, _)| *p == path);
                let answer = answer.map_or("HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n", |a| a.1);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (port, asked)
    }

    struct Set {
        dir: tempfile::TempDir,
        servers: Servers,
    }

    impl Set {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("settings").join(hosts::FILE);
            let root = dir.path().join("project");
            std::fs::create_dir(&root).unwrap();
            let servers = Servers::new(&root, Some(file));
            Self { dir, servers }
        }

        fn file(&self) -> PathBuf {
            self.dir.path().join("settings").join(hosts::FILE)
        }

        fn allow(&self, address: &str) {
            let host = Host::of(address).unwrap().0;
            hosts::allow(&self.file(), &self.servers.root, &host).unwrap();
        }

        fn get(&self, address: &str, headers: &[(&str, &str)]) -> Result<Answer, Unanswered> {
            let headers: Vec<_> = headers
                .iter()
                .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
                .collect();
            self.servers.answer(&Request {
                method: "GET",
                address,
                headers: &headers,
                body: b"",
            })
        }
    }

    /// `SPEC-0395` AK-6, `SPEC-0396` AK-4: without the permission nothing reaches the server, with it the answer arrives,
    /// taken back it ends at once.
    #[test]
    fn only_an_allowed_host_is_asked() {
        let ok = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nSet-Cookie: a=b\r\nContent-Length: 2\r\n\r\nok";
        let (port, asked) = server(Box::leak(Box::new([("/a?b=c", ok)])));
        let set = Set::new();
        let there = format!("http://127.0.0.1:{port}/a?b=c#d");
        let refused = Unanswered::NotAllowed(format!("http://127.0.0.1:{port}"));
        assert_eq!(set.servers.own_address(&there), Err(refused.clone()));
        assert_eq!(
            set.get("ferris-preview://host-0/a?b=c", &[]),
            Err(Unanswered::Address)
        );
        assert!(lock(&asked).is_empty());
        set.allow(&there);
        let own = set.servers.own_address(&there).unwrap();
        assert_eq!(own, "ferris-preview://host-0/a?b=c#d");
        let own = own.trim_end_matches("#d");
        let (status, headers, body) = set
            .get(
                own,
                &[
                    ("Cookie", "x=y"),
                    ("Accept", "*/*"),
                    ("X-Own", "1"),
                    ("Referer", "r"),
                ],
            )
            .unwrap();
        assert_eq!((status, body.as_slice()), (200, &b"ok"[..]));
        assert_eq!(
            headers,
            [("Content-Type".to_owned(), "text/plain".to_owned())]
        );
        let text = lock(&asked).pop().unwrap();
        assert!(
            text.contains(&format!("Host: 127.0.0.1:{port}\r\n")),
            "{text}"
        );
        assert!(text.contains("X-Own: 1\r\n"), "{text}");
        assert!(
            !text.contains("Cookie") && !text.contains("Referer"),
            "{text}"
        );
        assert_eq!(
            set.get(own, &[("Accept", "text/event-stream")]),
            Err(Unanswered::Live)
        );
        let host = Host::of(&there).unwrap().0;
        hosts::take_back(&set.file(), &set.servers.root, &host).unwrap();
        assert_eq!(set.get(own, &[]), Err(refused));
        assert!(lock(&asked).is_empty());
    }

    /// `SPEC-0395` AK-6: a redirect is judged like the first address.
    #[test]
    fn a_redirect_leads_only_to_what_is_allowed() {
        let (other, reached) = server(&[]);
        let to_other: &'static str = Box::leak(
            format!("HTTP/1.1 302 F\r\nLocation: http://127.0.0.1:{other}/x\r\nContent-Length: 0\r\n\r\n")
                .into_boxed_str(),
        );
        let (port, _) = server(Box::leak(Box::new([
            ("/port", to_other),
            (
                "/meta",
                "HTTP/1.1 302 F\r\nLocation: http://169.254.169.254/x\r\nContent-Length: 0\r\n\r\n",
            ),
            (
                "/file",
                "HTTP/1.1 302 F\r\nLocation: file:///etc/hosts\r\nContent-Length: 0\r\n\r\n",
            ),
            (
                "/own",
                "HTTP/1.1 302 F\r\nLocation: app/\r\nContent-Length: 0\r\n\r\n",
            ),
            (
                "/round",
                "HTTP/1.1 302 F\r\nLocation: /round\r\nContent-Length: 0\r\n\r\n",
            ),
            ("/app/", "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\napp"),
        ])));
        let set = Set::new();
        let there = format!("http://127.0.0.1:{port}/");
        set.allow(&there);
        set.servers.own_address(&there).unwrap();
        let get = |path: &str| set.get(&format!("ferris-preview://host-0{path}"), &[]);
        assert_eq!(get("/own").unwrap().2, b"app");
        let html = [("Accept", "text/html,*/*")];
        let page = set.get("ferris-preview://host-0/own", &html).unwrap().2;
        let page = String::from_utf8(page).unwrap();
        assert!(
            page.contains("0;url=ferris-preview://host-0/app/\""),
            "{page}"
        );
        assert_eq!(
            get("/port"),
            Err(Unanswered::NotAllowed(format!("http://127.0.0.1:{other}")))
        );
        assert!(matches!(get("/meta"), Err(Unanswered::NotAllowed(_))));
        assert_eq!(get("/file"), Err(Unanswered::Address));
        assert!(matches!(get("/round"), Err(Unanswered::Silent(_))));
        assert!(lock(&reached).is_empty());
        // The control: once allowed the same redirect arrives.
        set.allow(&format!("http://127.0.0.1:{other}/"));
        assert_eq!(get("/port").unwrap().0, 404);
        assert_eq!(lock(&reached).len(), 1);
    }

    /// `SPEC-0395` AK-6: a public name that leads to this computer is refused although it is allowed, and the address judged is
    /// the one connected to.
    #[test]
    fn a_name_that_leads_inside_is_refused() {
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
        let (port, asked) = server(Box::leak(Box::new([("/", ok)])));
        let mut set = Set::new();
        set.servers.resolve = |_, port| vec![SocketAddr::from(([127, 0, 0, 1], port))];
        let there = format!("http://changes.example:{port}/");
        set.allow(&there);
        let own = set.servers.own_address(&there).unwrap();
        assert!(matches!(
            set.get(&own, &[]),
            Err(Unanswered::LeadsInside(_))
        ));
        assert!(lock(&asked).is_empty());
        let here = format!("http://localhost:{port}/");
        set.allow(&here);
        let own = set.servers.own_address(&here).unwrap();
        assert_eq!(set.get(&own, &[]).unwrap().2, b"ok");
    }
}
