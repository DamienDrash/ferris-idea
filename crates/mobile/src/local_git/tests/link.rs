//! AK-82 to AK-85: the connection, redirects, the token and the limits.

use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::server::{Platform, Reply, Request, Server, Store};
use crate::local_git::address::Address;
use crate::local_git::link::{
    CertificateCheck, CertificateError, GitTransfer, Limits, Link, Service, provider,
};
use crate::{MobileCore, MobileError, SecretVault};

const NAMES: &str = "application/x-git-upload-pack-advertisement";
const RESULT: &str = "application/x-git-upload-pack-result";

struct Phone {
    vault: Arc<Store>,
    core: Arc<MobileCore>,
    transfer: Arc<GitTransfer>,
    limits: Limits,
}

impl Phone {
    fn new() -> Self {
        let vault = Arc::new(Store::default());
        Self {
            core: MobileCore::new(vault.clone(), "test".to_owned()),
            vault,
            transfer: GitTransfer::new(),
            limits: Limits::default(),
        }
    }

    fn link(&self, address: &str, check: Arc<dyn CertificateCheck>) -> Link {
        Link::new(
            Address::parse(address).unwrap(),
            check,
            self.vault.clone() as Arc<dyn SecretVault>,
            self.transfer.clone(),
            self.limits,
        )
    }

    /// Asks for the names and reads the whole answer.
    fn names(&self, link: &mut Link) -> Result<String, MobileError> {
        let mut text = Vec::new();
        link.names(Service::Upload)?
            .read_to_end(&mut text)
            .map_err(|e| self.transfer.error("reading", &e))?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }
}

struct Failing;

impl CertificateCheck for Failing {
    fn check(&self, _: String, _: Vec<Vec<u8>>) -> Result<(), CertificateError> {
        Err(uniffi::UnexpectedUniFFICallbackError::new("the check crashed").into())
    }
}

struct Everything;

impl CertificateCheck for Everything {
    fn check(&self, _: String, _: Vec<Vec<u8>>) -> Result<(), CertificateError> {
        Ok(())
    }
}

fn message(e: Result<String, MobileError>) -> String {
    match e.unwrap_err() {
        MobileError::Git(message) => message,
        other => panic!("{other:?}"),
    }
}

#[test]
fn ak82_a_certificate_the_platform_does_not_trust_ends_the_connection() {
    let server = Server::start(|_| Reply::new(200, NAMES, "names"));
    let phone = Phone::new();
    let other = Server::start(|_| Reply::default());
    for (check, address, why) in [
        (
            Arc::new(Platform(other.root.clone())) as Arc<dyn CertificateCheck>,
            server.url("/r"),
            "not trusted",
        ),
        (Arc::new(Failing), server.url("/r"), "the check crashed"),
        // Even a platform that trusts everything does not change whom the certificate is for.
        (
            Arc::new(Everything),
            format!("https://127.0.0.1:{}/r", server.port),
            "another name",
        ),
    ] {
        let text = message(phone.names(&mut phone.link(&address, check)));
        assert!(text.contains(why), "{text}");
    }
    assert!(server.requests().is_empty());
    let mut link = phone.link(&server.url("/r"), server.trusted());
    assert_eq!(phone.names(&mut link).unwrap(), "names");
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].group,
        Some(rustls::NamedGroup::X25519MLKEM768),
        "the hybrid key exchange is taken by a server that has it"
    );
}

#[test]
fn ak95_tls_1_2_has_forward_secrecy_and_authenticated_encryption() {
    let offered = provider().cipher_suites;
    let old: Vec<String> = offered
        .iter()
        .filter(|s| s.version().version == rustls::ProtocolVersion::TLSv1_2)
        .map(|s| format!("{:?}", s.suite()))
        .collect();
    assert!(!old.is_empty());
    for suite in &old {
        assert!(suite.starts_with("TLS_ECDHE_"), "{suite}");
        assert!(
            suite.contains("_GCM_") || suite.contains("_CHACHA20_POLY1305_"),
            "{suite}"
        );
    }
    let server = Server::start_with(&[&rustls::version::TLS12], |_| {
        Reply::new(200, NAMES, "names")
    });
    let phone = Phone::new();
    let mut link = phone.link(&server.url("/r"), server.trusted());
    assert_eq!(phone.names(&mut link).unwrap(), "names");
    // The hybrid group is one of TLS 1.3 only.
    let group = server.requests()[0].group.expect("a key exchange");
    assert_ne!(group, rustls::NamedGroup::X25519MLKEM768);
}

#[test]
fn ak83_only_a_redirect_on_the_same_host_is_followed() {
    let elsewhere = Server::start(|_| Reply::new(200, NAMES, "stolen"));
    let away = elsewhere.url("/r/info/refs?service=git-upload-pack");
    let port = elsewhere.port;
    let server = Server::start(move |r: &Request| {
        let tail = "/info/refs?service=git-upload-pack";
        match r.path.strip_suffix(tail) {
            Some("/moved") => Reply::redirect(&format!("/new{tail}")),
            Some("/new") => Reply::new(200, NAMES, "names"),
            Some("/loop") => Reply::redirect(&format!("/loop{tail}")),
            Some("/away") => Reply::redirect(&away),
            Some("/slashes") => Reply::redirect(&format!("//localhost:{port}/r{tail}")),
            Some("/plain") => Reply::redirect(&format!("http://localhost/r{tail}")),
            Some("/page") => Reply::redirect("/sign-in"),
            Some("/post") => Reply::new(200, NAMES, "names"),
            None if r.method == "POST" => Reply::redirect(&away),
            _ => Reply::new(404, "text/plain", ""),
        }
    });
    let phone = Phone::new();
    phone
        .core
        .save_git_credential(server.url("/x"), "me".to_owned(), "s3cret".to_owned())
        .unwrap();
    let get = |path: &str| phone.names(&mut phone.link(&server.url(path), Arc::new(Everything)));
    assert_eq!(get("/moved").unwrap(), "names");
    assert!(message(get("/away")).contains(&format!("localhost:{port}/r")));
    assert!(message(get("/loop")).contains("from one address to the next"));
    for path in ["/plain", "/page", "/slashes"] {
        assert!(message(get(path)).contains("not followed"), "{path}");
    }
    let mut link = phone.link(&server.url("/post"), Arc::new(Everything));
    phone.names(&mut link).unwrap();
    let answer = link.call(Service::Upload, b"0000").map(|_| String::new());
    assert!(message(answer).contains("not followed"));
    assert!(elsewhere.requests().is_empty());
}

#[test]
fn ak84_the_token_goes_only_to_the_host_that_asked() {
    fn guarded(token: &'static str) -> Server {
        Server::start(move |r: &Request| match r.header("authorization") {
            Some(a) if a == token && r.method == "POST" => Reply::new(200, RESULT, "done"),
            Some(a) if a == token => Reply::new(200, NAMES, "names"),
            _ => Reply::new(401, "text/plain", "who?"),
        })
    }
    // me:s3cret
    let server = guarded("Basic bWU6czNjcmV0");
    let other = guarded("nothing");
    let phone = Phone::new();
    let ask = |s: &Server| {
        let mut link = phone.link(&s.url("/r"), s.trusted());
        phone.names(&mut link).map(|names| (link, names))
    };
    // Without a sign-in the app is told to ask for one.
    assert!(matches!(ask(&server), Err(MobileError::GitSignIn(_))));
    assert!(!phone.core.has_git_credential(server.url("/r")).unwrap());
    let save = |token: &str| {
        phone
            .core
            .save_git_credential(server.url("/r"), "me".to_owned(), token.to_owned())
            .unwrap();
    };
    save("s3cret");
    assert!(phone.core.has_git_credential(server.url("/else")).unwrap());
    let (mut link, names) = ask(&server).unwrap();
    assert_eq!(names, "names");
    let mut done = String::new();
    link.call(Service::Upload, b"0000")
        .unwrap()
        .read_to_string(&mut done)
        .unwrap();
    assert_eq!(done, "done");
    // First without the token, then with it, then the rest of the operation with it.
    let sent: Vec<bool> = server
        .requests()
        .iter()
        .map(|r| r.header("authorization").is_some())
        .collect();
    assert_eq!(sent, [false, false, true, true]);
    // Another port is another host.
    assert!(matches!(ask(&other), Err(MobileError::GitSignIn(_))));
    assert!(
        other
            .requests()
            .iter()
            .all(|r| r.header("authorization").is_none())
    );
    // A refused token is sent once and not named.
    save("wr0ng");
    let before = server.requests().len();
    let Err(MobileError::GitSignIn(text)) = ask(&server) else {
        panic!("a refused token was taken");
    };
    assert!(
        text.contains("refused") && !text.contains("wr0ng"),
        "{text}"
    );
    assert_eq!(server.requests().len(), before + 2);
    phone.core.forget_git_credential(server.url("/r")).unwrap();
    assert!(!phone.core.has_git_credential(server.url("/r")).unwrap());
    for (user, token) in [("", "t"), ("u", " "), ("a:b", "t"), ("u", "t\r\nX: y")] {
        let saved =
            phone
                .core
                .save_git_credential(server.url("/r"), user.to_owned(), token.to_owned());
        assert!(saved.is_err(), "{user:?} {token:?}");
    }
}

#[test]
fn ak85_limits_and_cancel_end_an_operation() {
    let server = Server::start(|r: &Request| {
        let mut reply = Reply::new(200, NAMES, vec![b'x'; 64 * 1024]);
        reply.silent = r.path.starts_with("/silent");
        reply.endless = r.path.starts_with("/endless");
        if r.path.starts_with("/cut") {
            reply.cut = Some(1000);
        }
        if r.path.starts_with("/web") {
            reply = Reply::new(200, "text/html", "<h1>welcome</h1>");
        }
        reply
    });
    let get = |path: &str, change: fn(&mut Limits)| {
        let mut phone = Phone::new();
        change(&mut phone.limits);
        let mut link = phone.link(&server.url(path), server.trusted());
        message(phone.names(&mut link))
    };
    let text = get("/endless", |l| l.received = 3 << 20);
    assert!(text.contains("more than 3 MiB"), "{text}");
    let text = get("/silent", |l| l.idle = Duration::from_millis(100));
    assert!(text.contains("did not answer"), "{text}");
    let text = get("/endless", |l| {
        l.total = Duration::from_millis(300);
        l.received = u64::MAX;
    });
    assert!(text.contains("took longer"), "{text}");
    assert!(get("/cut", |_| ()).starts_with("reading: "));
    assert!(get("/web", |_| ()).contains("not answer like a Git server"));

    let phone = Phone::new();
    let transfer = phone.transfer.clone();
    std::thread::spawn(move || {
        while transfer.progress().received == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        transfer.cancel();
    });
    let begun = Instant::now();
    let mut link = phone.link(&server.url("/silent"), server.trusted());
    assert_eq!(message(phone.names(&mut link)), "cancelled");
    assert!(begun.elapsed() < Duration::from_secs(20));
}
