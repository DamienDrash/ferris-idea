//! Cookies between requests (`SPEC-0046` v7 behaviour 14): kept in memory only, per origin as
//! RFC 6265 §5 says, never written to a file and lost when the jar is dropped.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::client::Target;

/// Most bytes of one cookie's name and value together (RFC 6265 §6.1).
pub const MAX_COOKIE_BYTES: usize = 4096;
/// Most cookies of one domain (RFC 6265 §6.1).
pub const MAX_COOKIES_PER_DOMAIN: usize = 50;
/// Most cookies in a jar (RFC 6265 §6.1).
pub const MAX_COOKIES: usize = 3000;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cookie {
    name: String,
    value: String,
    /// Lowercase, without a leading dot.
    domain: String,
    /// Sent only to exactly `domain` (no `Domain` attribute).
    host_only: bool,
    path: String,
    secure: bool,
    http_only: bool,
    /// `None` for a cookie that lasts as long as the jar.
    expires: Option<SystemTime>,
    /// Order of creation, kept when a cookie is replaced (RFC 6265 §5.3 step 11).
    created: u64,
}

/// One cookie as tools show it: never its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CookieInfo {
    /// Name.
    pub name: String,
    /// Domain it is sent to.
    pub domain: String,
    /// Whether it goes to that host only, not to its subdomains.
    pub host_only: bool,
    /// Path prefix.
    pub path: String,
    /// Sent over https only.
    pub secure: bool,
    /// Marked HttpOnly (Ferris IDEA gives scripts no cookie access either way).
    pub http_only: bool,
    /// Seconds since 1970 when it expires; `None` until the jar is dropped.
    pub expires: Option<u64>,
}

#[derive(Debug, Default)]
struct Jar {
    cookies: Vec<Cookie>,
    next: u64,
}

/// The cookies of one session of the window or of one MCP server. Clones share the same jar.
#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    inner: Arc<Mutex<Jar>>,
}

impl CookieJar {
    /// An empty jar.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Jar> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stores the `Set-Cookie` headers of a response to `target` (RFC 6265 §5.2, §5.3).
    pub fn store(&self, target: &Target, headers: &[(String, String)], now: SystemTime) {
        let mut jar = self.lock();
        for (_, value) in headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
        {
            if let Some(cookie) = parse_set_cookie(value, target, now) {
                jar.put(cookie, now);
            }
        }
    }

    /// The `Cookie` header for a request to `target`, `None` when no cookie matches (RFC 6265
    /// §5.4): longer paths first, then older cookies first.
    pub fn header(&self, target: &Target, now: SystemTime) -> Option<String> {
        let mut jar = self.lock();
        jar.cookies.retain(|c| c.expires.is_none_or(|e| e > now));
        let host = target.host.to_ascii_lowercase();
        let path = path_only(&target.path);
        let mut matching: Vec<&Cookie> = jar
            .cookies
            .iter()
            .filter(|c| {
                (if c.host_only {
                    host == c.domain
                } else {
                    domain_matches(&host, &c.domain)
                }) && path_matches(path, &c.path)
                    && (!c.secure || target.tls)
            })
            .collect();
        if matching.is_empty() {
            return None;
        }
        matching.sort_by(|a, b| {
            b.path
                .len()
                .cmp(&a.path.len())
                .then(a.created.cmp(&b.created))
        });
        Some(
            matching
                .iter()
                .map(|c| format!("{}={}", c.name, c.value))
                .collect::<Vec<_>>()
                .join("; "),
        )
    }

    /// Forgets every cookie; how many there were.
    pub fn clear(&self) -> usize {
        let mut jar = self.lock();
        let n = jar.cookies.len();
        jar.cookies.clear();
        n
    }

    /// The cookies that have not expired, without their values.
    pub fn list(&self, now: SystemTime) -> Vec<CookieInfo> {
        let mut jar = self.lock();
        jar.cookies.retain(|c| c.expires.is_none_or(|e| e > now));
        jar.cookies
            .iter()
            .map(|c| CookieInfo {
                name: c.name.clone(),
                domain: c.domain.clone(),
                host_only: c.host_only,
                path: c.path.clone(),
                secure: c.secure,
                http_only: c.http_only,
                expires: c
                    .expires
                    .map(|e| e.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()),
            })
            .collect()
    }
}

impl Jar {
    fn put(&mut self, mut cookie: Cookie, now: SystemTime) {
        let same = |c: &Cookie| {
            c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path
        };
        let old = self.cookies.iter().position(same);
        let expired = cookie.expires.is_some_and(|e| e <= now);
        match old {
            Some(i) => {
                cookie.created = self.cookies[i].created;
                if expired {
                    self.cookies.remove(i);
                } else {
                    self.cookies[i] = cookie;
                }
                return;
            }
            None if expired => return,
            None => {}
        }
        cookie.created = self.next;
        self.next += 1;
        self.cookies.retain(|c| c.expires.is_none_or(|e| e > now));
        let domain = cookie.domain.clone();
        if self.cookies.iter().filter(|c| c.domain == domain).count() >= MAX_COOKIES_PER_DOMAIN
            && let Some(i) = self.cookies.iter().position(|c| c.domain == domain)
        {
            self.cookies.remove(i);
        }
        if self.cookies.len() >= MAX_COOKIES {
            self.cookies.remove(0);
        }
        self.cookies.push(cookie);
    }
}

/// The path of a request target without its query.
fn path_only(path: &str) -> &str {
    let p = path.split(['?', '#']).next().unwrap_or("/");
    if p.is_empty() { "/" } else { p }
}

/// RFC 6265 §5.1.4: the default path of a cookie set by a response to `path`.
fn default_path(path: &str) -> String {
    let p = path_only(path);
    if !p.starts_with('/') {
        return "/".into();
    }
    match p.rfind('/') {
        Some(0) | None => "/".into(),
        Some(i) => p[..i].to_owned(),
    }
}

/// RFC 6265 §5.1.4 path-match.
fn path_matches(request: &str, cookie: &str) -> bool {
    request == cookie
        || (request.starts_with(cookie)
            && (cookie.ends_with('/') || request.as_bytes().get(cookie.len()) == Some(&b'/')))
}

/// RFC 6265 §5.1.3 domain-match; an IP address matches only itself.
fn domain_matches(host: &str, domain: &str) -> bool {
    host == domain
        || (host.ends_with(domain)
            && host.as_bytes().get(host.len() - domain.len() - 1) == Some(&b'.')
            && host.parse::<std::net::IpAddr>().is_err())
}

/// RFC 6265 §5.2 and §5.3: the cookie a `Set-Cookie` value sets for a response to `target`, or
/// `None` when it is ignored.
fn parse_set_cookie(value: &str, target: &Target, now: SystemTime) -> Option<Cookie> {
    let mut parts = value.split(';');
    let pair = parts.next()?;
    let (name, value) = pair.split_once('=')?;
    let (name, value) = (name.trim(), value.trim());
    if name.is_empty()
        || name.len() + value.len() > MAX_COOKIE_BYTES
        || name.chars().chain(value.chars()).any(char::is_control)
    {
        return None;
    }
    let host = target.host.to_ascii_lowercase();
    let mut domain_attr: Option<String> = None;
    let mut path_attr: Option<String> = None;
    let mut max_age: Option<i64> = None;
    let mut expires: Option<SystemTime> = None;
    let (mut secure, mut http_only) = (false, false);
    for attribute in parts {
        let (key, val) = match attribute.split_once('=') {
            Some((k, v)) => (k.trim(), v.trim()),
            None => (attribute.trim(), ""),
        };
        match key.to_ascii_lowercase().as_str() {
            "expires" => expires = parse_cookie_date(val).or(expires),
            "max-age" => {
                let digits = val.strip_prefix('-').unwrap_or(val);
                if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                    max_age = Some(val.parse::<i64>().unwrap_or(if val.starts_with('-') {
                        i64::MIN
                    } else {
                        i64::MAX
                    }));
                }
            }
            "domain" if !val.is_empty() => {
                domain_attr = Some(val.trim_start_matches('.').to_ascii_lowercase());
            }
            "path" => path_attr = Some(val.to_owned()),
            "secure" => secure = true,
            "httponly" => http_only = true,
            _ => {}
        }
    }
    // A secure cookie only from an https response (RFC 6265bis §5.7 step 8).
    if secure && !target.tls {
        return None;
    }
    let expires = match max_age {
        Some(n) if n <= 0 => Some(UNIX_EPOCH),
        Some(n) => Some(
            now.checked_add(Duration::from_secs(n as u64))
                .unwrap_or(now + Duration::from_secs(u32::MAX as u64)),
        ),
        None => expires,
    };
    let (domain, host_only) = match domain_attr {
        None => (host.clone(), true),
        Some(d) if d == host => (host.clone(), true),
        // A domain of one label (`com`, `localhost` from another host) stands in for a public
        // suffix: refused, since the public suffix list is not consulted.
        Some(d) if !d.contains('.') => return None,
        Some(d) if domain_matches(&host, &d) => (d, false),
        Some(_) => return None,
    };
    let path = match path_attr {
        Some(p) if p.starts_with('/') => p,
        _ => default_path(&target.path),
    };
    Some(Cookie {
        name: name.to_owned(),
        value: value.to_owned(),
        domain,
        host_only,
        path,
        secure,
        http_only,
        expires,
        created: 0,
    })
}

/// RFC 6265 §5.1.1: a cookie date such as `Wed, 21 Oct 2026 07:28:00 GMT`, read token by token.
fn parse_cookie_date(text: &str) -> Option<SystemTime> {
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    for token in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == ':'))
        .filter(|t| !t.is_empty())
    {
        if time.is_none() && token.contains(':') {
            let mut f = token.split(':').map(|p| p.parse::<u64>().ok());
            if let (Some(Some(h)), Some(Some(m)), Some(Some(s)), None) =
                (f.next(), f.next(), f.next(), f.next())
            {
                time = Some((h, m, s));
                continue;
            }
        }
        let digits = token.bytes().take_while(u8::is_ascii_digit).count();
        if day.is_none() && (1..=2).contains(&digits) {
            day = token[..digits].parse::<u64>().ok();
            continue;
        }
        if month.is_none() && token.len() >= 3 {
            const MONTHS: [&str; 12] = [
                "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
            ];
            let head = token[..3].to_ascii_lowercase();
            if let Some(m) = MONTHS.iter().position(|m| *m == head) {
                month = Some(m as u64 + 1);
                continue;
            }
        }
        if year.is_none() && (2..=4).contains(&digits) {
            let y = token[..digits].parse::<u64>().ok()?;
            year = Some(match y {
                70..=99 => y + 1900,
                0..=69 => y + 2000,
                _ => y,
            });
        }
    }
    let ((h, mi, s), d, mo, y) = (time?, day?, month?, year?);
    if !(1..=31).contains(&d) || y < 1601 || h > 23 || mi > 59 || s > 59 {
        return None;
    }
    // Days since 1970-01-01 (proleptic Gregorian calendar).
    let (y, mo) = (y as i64, mo as i64);
    let (yy, mm) = if mo <= 2 {
        (y - 1, mo + 9)
    } else {
        (y, mo - 3)
    };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + (h * 3600 + mi * 60 + s) as i64;
    if secs <= 0 {
        return Some(UNIX_EPOCH);
    }
    UNIX_EPOCH.checked_add(Duration::from_secs(secs as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(url: &str) -> Target {
        crate::client::parse_url(url).unwrap()
    }

    fn set(jar: &CookieJar, url: &str, values: &[&str], now: SystemTime) {
        let headers: Vec<(String, String)> = values
            .iter()
            .map(|v| ("Set-Cookie".to_owned(), (*v).to_owned()))
            .collect();
        jar.store(&target(url), &headers, now);
    }

    /// `SPEC-0046` v7 behaviour 14: domain, path, secure and host-only rules of RFC 6265.
    #[test]
    fn cookies_follow_rfc_6265() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let jar = CookieJar::new();
        set(
            &jar,
            "http://api.example.test/login",
            &[
                "session=abc; Path=/",
                "wide=1; Domain=.example.test; Path=/",
                "scoped=2; Path=/admin",
                "here=3",
                "tls=4; Secure",
                "tld=5; Domain=test",
                "other=6; Domain=elsewhere.test",
            ],
            now,
        );
        assert_eq!(
            jar.header(&target("http://api.example.test/me"), now)
                .as_deref(),
            Some("session=abc; wide=1; here=3"),
            "the secure cookie from http, the one-label domain and the foreign domain are refused; \
             /admin does not match /me"
        );
        assert_eq!(
            jar.header(&target("http://api.example.test/admin/x?q=1"), now)
                .as_deref(),
            Some("scoped=2; session=abc; wide=1; here=3"),
            "the longer path first"
        );
        assert_eq!(
            jar.header(&target("http://www.example.test/"), now)
                .as_deref(),
            Some("wide=1"),
            "only the domain cookie reaches a sibling host"
        );
        assert_eq!(
            jar.header(&target("http://api.example.test.evil/"), now),
            None
        );
        assert!(
            jar.header(&target("http://api.example.test/adminx"), now)
                .is_some_and(|h| !h.contains("scoped")),
            "/admin does not match /adminx"
        );
        set(
            &jar,
            "https://secure.test/",
            &["s=1; Secure; HttpOnly"],
            now,
        );
        assert_eq!(jar.header(&target("http://secure.test/"), now), None);
        assert_eq!(
            jar.header(&target("https://secure.test/"), now).as_deref(),
            Some("s=1")
        );
        let listed = jar.list(now);
        assert!(
            listed
                .iter()
                .any(|c| c.name == "s" && c.secure && c.http_only)
        );
        assert!(
            serde_json::to_string(&listed).is_ok_and(|j| !j.contains("abc")),
            "a listing never shows values"
        );
        assert_eq!(jar.clear(), 5);
        assert_eq!(jar.header(&target("http://api.example.test/"), now), None);
    }

    /// `SPEC-0046` v7 behaviour 14: Max-Age and Expires, replacing and deleting.
    #[test]
    fn cookies_expire_and_are_replaced() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let jar = CookieJar::new();
        let url = "http://127.0.0.1:8765/login";
        set(
            &jar,
            url,
            &[
                "a=1; Max-Age=60; Path=/",
                "b=2; Expires=Wed, 21 Oct 2015 07:28:00 GMT; Path=/",
                "c=3; Expires=Fri, 01 Jan 2100 00:00:00 GMT; Path=/",
                "d=4; Domain=0.0.1; Path=/",
            ],
            now,
        );
        let t = target("http://127.0.0.1:8765/me");
        assert_eq!(jar.header(&t, now).as_deref(), Some("a=1; c=3"));
        assert_eq!(
            jar.header(&t, now + Duration::from_secs(61)).as_deref(),
            Some("c=3"),
            "Max-Age ran out"
        );
        set(&jar, url, &["c=new; Path=/"], now);
        assert_eq!(jar.header(&t, now).as_deref(), Some("c=new"));
        set(&jar, url, &["c=gone; Max-Age=0; Path=/"], now);
        assert_eq!(jar.header(&t, now), None, "Max-Age=0 deletes");
        assert_eq!(
            parse_cookie_date("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(UNIX_EPOCH + Duration::from_secs(784_111_777))
        );
        assert_eq!(
            parse_cookie_date("Sunday, 06-Nov-94 08:49:37 GMT"),
            Some(UNIX_EPOCH + Duration::from_secs(784_111_777))
        );
        assert_eq!(parse_cookie_date("not a date"), None);
    }

    /// `SPEC-0046` v7 behaviour 14: the limits of RFC 6265 §6.1.
    #[test]
    fn cookies_are_limited() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let jar = CookieJar::new();
        let big = format!("big={}", "x".repeat(MAX_COOKIE_BYTES));
        set(&jar, "http://h.test/", &[big.as_str()], now);
        assert!(jar.list(now).is_empty());
        let many: Vec<String> = (0..MAX_COOKIES_PER_DOMAIN + 5)
            .map(|i| format!("c{i}=v; Path=/"))
            .collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        set(&jar, "http://h.test/", &refs, now);
        let list = jar.list(now);
        assert_eq!(list.len(), MAX_COOKIES_PER_DOMAIN);
        assert!(
            !list.iter().any(|c| c.name == "c0"),
            "the oldest went first"
        );
    }
}
