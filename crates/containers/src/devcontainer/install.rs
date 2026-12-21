//! Installing features (`SPEC-0371` v6 behaviours 37–43): each pinned feature is fetched from its
//! registry over HTTPS, its manifest and layer are checked against their `sha256` digests before
//! anything in them is read, and the image is built again with each feature's `install.sh`.
//! An anonymous pull token lives in memory for one fetch only; it never reaches a log line, an
//! error, a file, the build or `install.sh`.

use std::collections::BTreeMap;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::Feature;
use super::context::{ContextError, append_file, query_value};

/// Largest manifest read (behaviour 38).
pub const MANIFEST_LIMIT: usize = 1 << 20;
/// Largest feature layer read (behaviour 38).
pub const LAYER_LIMIT: usize = 64 << 20;
/// Largest token answer read (behaviour 39).
pub const TOKEN_LIMIT: usize = 64 << 10;
/// Most redirects followed for one request (behaviour 38).
pub const REDIRECTS: usize = 3;
/// Media type of a feature's layer (STD: dev container features distribution).
pub const LAYER_MEDIA: &str = "application/vnd.devcontainers.layer.v1+tar";
const MANIFEST_MEDIA: &str = "application/vnd.oci.image.manifest.v1+json";
const TIMEOUT: Duration = Duration::from_secs(60);
/// Where features are unpacked during the build; removed again in the same build.
pub const FEATURE_DIR: &str = "/tmp/ferris-idea-features";

/// One answer of a [`Transport`].
#[derive(Debug, Clone, Default)]
pub struct Reply {
    /// Status code.
    pub status: u16,
    /// Headers in order.
    pub headers: Vec<(String, String)>,
    /// Body, at most the limit asked for.
    pub body: Vec<u8>,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        let found = self
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name));
        found.map(|(_, v)| v.as_str())
    }
}

/// Sends one GET without following redirects; a body over `limit` bytes is an error.
pub trait Transport {
    /// The answer to `url` with `headers`.
    fn get(&self, url: &str, headers: &[(String, String)], limit: usize) -> Result<Reply, String>;
}

/// The workspace's HTTPS client with the system TLS (`ferris-idea-http`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Https;

impl Transport for Https {
    fn get(&self, url: &str, headers: &[(String, String)], limit: usize) -> Result<Reply, String> {
        let request = ferris_idea_http::ResolvedRequest {
            name: None,
            line: 0,
            method: "GET".into(),
            url: url.to_owned(),
            headers: headers.to_vec(),
            body: String::new(),
            unresolved: Vec::new(),
        };
        let (mut body, mut over) = (Vec::new(), false);
        let (status, headers) = ferris_idea_http::send_streaming(&request, TIMEOUT, &mut |b| {
            over = body.len() + b.len() > limit;
            if !over {
                body.extend_from_slice(b);
            }
            !over
        })
        .map_err(|e| e.to_string())?;
        if over {
            return Err(format!("the answer is larger than {} KiB", limit / 1024));
        }
        Ok(Reply {
            status,
            headers,
            body,
        })
    }
}

/// A fetched feature whose manifest and layer match their digests (behaviour 38).
#[derive(Debug, Clone)]
pub struct Fetched {
    /// The feature of the plan.
    pub feature: Feature,
    /// The layer, an uncompressed tar archive, as it was checked.
    pub layer: Vec<u8>,
    /// Its `devcontainer-feature.json`.
    pub metadata: Value,
}

fn sha256(b: &[u8]) -> String {
    let hex: String = Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect();
    format!("sha256:{hex}")
}

fn host_of(url: &str) -> Option<&str> {
    let host = url
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    (!host.is_empty() && !host.contains('@')).then_some(host)
}

struct Session<'a> {
    transport: &'a dyn Transport,
    registry: &'a str,
    repository: &'a str,
    token: Option<String>,
    log: &'a mut dyn FnMut(String),
}

impl Session<'_> {
    /// An error text with the token withheld, whatever produced it (behaviour 39).
    fn clean(&self, text: String) -> String {
        match &self.token {
            Some(t) => text.replace(t.as_str(), "[withheld]"),
            None => text,
        }
    }

    fn get(&mut self, url: &str, accept: &str, limit: usize) -> Result<Vec<u8>, String> {
        let (mut url, mut asked, mut redirects) = (url.to_owned(), false, 0);
        loop {
            let Some(host) = host_of(&url).map(str::to_owned) else {
                return Err("only https:// addresses are fetched".into());
            };
            let mut headers = vec![("Accept".to_owned(), accept.to_owned())];
            // The token goes to the registry's own host only, never along a redirect.
            if let Some(t) = self.token.as_ref().filter(|_| host == self.registry) {
                headers.push(("Authorization".to_owned(), format!("Bearer {t}")));
            }
            let reply = self.transport.get(&url, &headers, limit);
            let reply = reply.map_err(|e| self.clean(format!("{host}: {e}")))?;
            match reply.status {
                200 => return Ok(reply.body),
                401 if !asked && host == self.registry && self.token.is_none() => {
                    asked = true;
                    let challenge = reply.header("www-authenticate").unwrap_or_default();
                    self.token = Some(self.anonymous_token(challenge)?);
                }
                301 | 302 | 303 | 307 | 308 => {
                    redirects += 1;
                    if redirects > REDIRECTS {
                        return Err(format!("{host}: more than {REDIRECTS} redirects"));
                    }
                    let location = reply.header("location").unwrap_or_default();
                    url = if location.starts_with('/') && !location.starts_with("//") {
                        format!("https://{host}{location}")
                    } else {
                        location.to_owned()
                    };
                    let Some(next) = host_of(&url) else {
                        return Err(format!("{host} redirected to an address that is not https"));
                    };
                    if next != host {
                        (self.log)(format!(
                            "{host} redirected to {next}, without the pull token"
                        ));
                    }
                }
                status => return Err(format!("{host} answered {status}")),
            }
        }
    }

    /// The registry's anonymous pull token for this repository (behaviour 39).
    fn anonymous_token(&mut self, challenge: &str) -> Result<String, String> {
        let params: BTreeMap<String, String> = Regex::new(r#"(\w+)="([^"]*)""#)
            .map(|re| {
                re.captures_iter(challenge)
                    .map(|c| (c[1].to_ascii_lowercase(), c[2].to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        let realm = params.get("realm").map(String::as_str).unwrap_or_default();
        let Some(realm_host) = host_of(realm).map(str::to_owned) else {
            return Err(format!(
                "{}: asks for a token at an address that is not https",
                self.registry
            ));
        };
        let mut url = format!(
            "{realm}{}scope={}",
            if realm.contains('?') { '&' } else { '?' },
            query_value(&format!("repository:{}:pull", self.repository))
        );
        if let Some(service) = params.get("service") {
            url.push_str(&format!("&service={}", query_value(service)));
        }
        let accept = [("Accept".to_owned(), "application/json".to_owned())];
        let reply = self.transport.get(&url, &accept, TOKEN_LIMIT);
        let reply = reply.map_err(|e| format!("{realm_host}: {e}"))?;
        if reply.status != 200 {
            return Err(format!(
                "{realm_host} gave no anonymous pull token ({})",
                reply.status
            ));
        }
        let answer: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
        let token = answer.get("token").or_else(|| answer.get("access_token"));
        let token = token.and_then(Value::as_str).unwrap_or_default();
        if token.is_empty() || token.len() > 8192 || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!("{realm_host} gave no usable anonymous pull token"));
        }
        (self.log)(format!(
            "anonymous pull token from {realm_host} for {}",
            self.repository
        ));
        Ok(token.to_owned())
    }
}

fn is_sha256(d: &str) -> bool {
    d.strip_prefix("sha256:").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// Fetches `feature` and checks manifest and layer against their digests before reading the layer
/// (behaviours 38–40). `log` gets each step; no line carries a token.
pub fn fetch(
    transport: &dyn Transport,
    feature: &Feature,
    log: &mut dyn FnMut(String),
) -> Result<Fetched, String> {
    let mut s = Session {
        transport,
        registry: &feature.registry,
        repository: &feature.repository,
        token: None,
        log,
    };
    let base = format!("https://{}/v2/{}", feature.registry, feature.repository);
    let manifest = s.get(
        &format!("{base}/manifests/{}", feature.digest),
        MANIFEST_MEDIA,
        MANIFEST_LIMIT,
    )?;
    if sha256(&manifest) != feature.digest {
        return Err("the manifest does not match its pinned digest".into());
    }
    let manifest: Value =
        serde_json::from_slice(&manifest).map_err(|_| "the manifest is not JSON".to_owned())?;
    let layers: Vec<&Value> = manifest
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|l| l.get("mediaType").and_then(Value::as_str) == Some(LAYER_MEDIA))
        .collect();
    let [layer] = layers.as_slice() else {
        return Err(format!(
            "the manifest needs exactly one layer of type {LAYER_MEDIA}"
        ));
    };
    let digest = layer
        .get("digest")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let size = layer
        .get("size")
        .and_then(Value::as_u64)
        .unwrap_or(u64::MAX);
    if !is_sha256(digest) {
        return Err("the layer has no sha256 digest".into());
    }
    let size = usize::try_from(size).ok().filter(|&n| n <= LAYER_LIMIT);
    let size = size.ok_or_else(|| format!("the layer is larger than {} MiB", LAYER_LIMIT >> 20))?;
    let layer = s.get(&format!("{base}/blobs/{digest}"), LAYER_MEDIA, size)?;
    if layer.len() != size || sha256(&layer) != digest {
        return Err("the layer does not match its digest".into());
    }
    (s.log)(format!(
        "{}: manifest and layer match their digests",
        feature.reference
    ));
    let metadata = read_layer(&layer)?;
    Ok(Fetched {
        feature: feature.clone(),
        layer,
        metadata,
    })
}

/// Reads the checked layer (behaviour 40): an uncompressed tar of folders and regular files with
/// relative paths, holding `install.sh` and `devcontainer-feature.json`; returns the latter.
fn read_layer(tar: &[u8]) -> Result<Value, String> {
    if tar.starts_with(&[0x1f, 0x8b]) {
        return Err("compressed feature archives are not supported".into());
    }
    let field =
        |h: &[u8]| String::from_utf8_lossy(h.split(|&b| b == 0).next().unwrap_or(h)).into_owned();
    let (mut at, mut long, mut metadata, mut install) = (0, None::<String>, None, false);
    while at + 512 <= tar.len() && tar[at..at + 512].iter().any(|&b| b != 0) {
        let h = &tar[at..at + 512];
        let size = usize::from_str_radix(field(&h[124..136]).trim(), 8)
            .map_err(|_| "the feature archive is damaged".to_owned())?;
        let data = tar
            .get(at + 512..at + 512 + size)
            .ok_or("the feature archive is cut off")?;
        at += 512 + size.div_ceil(512) * 512;
        let (prefix, base) = (field(&h[345..500]), field(&h[..100]));
        let name = long.take().unwrap_or_else(|| {
            if prefix.is_empty() {
                base
            } else {
                format!("{prefix}/{base}")
            }
        });
        match h[156] {
            b'x' => {
                // A pax header: its `path` names the next entry.
                for record in String::from_utf8_lossy(data).lines() {
                    if let Some((_, path)) = record.split_once(" path=") {
                        long = Some(path.to_owned());
                    }
                }
                continue;
            }
            b'g' => continue,
            b'0' | 0 | b'5' => {}
            _ => {
                return Err(format!(
                    "the feature archive holds {name}, which is not a file or folder"
                ));
            }
        }
        let name = name.trim_start_matches("./").trim_end_matches('/');
        if name.starts_with('/') || name.split('/').any(|c| c == "..") {
            return Err(format!("the feature archive holds the unsafe path {name}"));
        }
        match name {
            "devcontainer-feature.json" => {
                let v = serde_json::from_slice(data);
                metadata = Some(v.map_err(|_| "devcontainer-feature.json is not JSON".to_owned())?);
            }
            "install.sh" => install = true,
            _ => {}
        }
    }
    if !install {
        return Err("the feature has no install.sh".into());
    }
    metadata.ok_or_else(|| "the feature has no devcontainer-feature.json".into())
}

/// `ghcr.io/org/feature` of a reference with or without tag and digest.
fn identity(reference: &str) -> String {
    let name = reference.split('@').next().unwrap_or(reference);
    let slash = name.rfind('/').unwrap_or(0);
    match name[slash..].rfind(':') {
        Some(i) => name[..slash + i].to_owned(),
        None => name.to_owned(),
    }
}

/// The install order (behaviour 41): `dependsOn` and `installsAfter` first, else the file's order.
pub fn order(fetched: &[Fetched]) -> Result<Vec<usize>, String> {
    let ids: Vec<String> = fetched
        .iter()
        .map(|f| format!("{}/{}", f.feature.registry, f.feature.repository))
        .collect();
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); fetched.len()];
    for (i, f) in fetched.iter().enumerate() {
        let depends = f.metadata.get("dependsOn").and_then(Value::as_object);
        for d in depends.into_iter().flat_map(|o| o.keys()) {
            let at = ids
                .iter()
                .position(|id| *id == identity(d))
                .ok_or_else(|| {
                    format!(
                        "{} depends on {d}, which devcontainer.json does not name",
                        f.feature.reference
                    )
                })?;
            before[i].push(at);
        }
        let after = f.metadata.get("installsAfter").and_then(Value::as_array);
        for d in after.into_iter().flatten().filter_map(Value::as_str) {
            before[i].extend(ids.iter().position(|id| *id == identity(d)));
        }
    }
    let mut done = Vec::new();
    while done.len() < fetched.len() {
        let next = (0..fetched.len())
            .find(|i| !done.contains(i) && before[*i].iter().all(|b| done.contains(b) || b == i));
        done.push(next.ok_or("the features depend on each other in a circle")?);
    }
    Ok(done)
}

fn env_name(option: &str) -> String {
    let name: String = option
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{name}")
    } else {
        name
    }
}

/// The environment file `install.sh` reads (behaviour 42): the users, each option's default from
/// `devcontainer-feature.json` and the value from `devcontainer.json`, quoted for `sh`.
pub fn env_file(f: &Fetched, remote_user: &str, container_user: &str) -> String {
    let mut values = BTreeMap::new();
    let declared = f.metadata.get("options").and_then(Value::as_object);
    for (k, o) in declared.into_iter().flatten() {
        match o.get("default") {
            Some(Value::String(s)) => drop(values.insert(env_name(k), s.clone())),
            Some(Value::Bool(b)) => drop(values.insert(env_name(k), b.to_string())),
            _ => {}
        }
    }
    for (k, v) in &f.feature.options {
        values.insert(env_name(k), v.clone());
    }
    values.insert("_REMOTE_USER".into(), remote_user.to_owned());
    values.insert("_CONTAINER_USER".into(), container_user.to_owned());
    values
        .iter()
        .map(|(k, v)| format!("{k}='{}'\n", v.replace('\'', r"'\''")))
        .collect()
}

/// Refusals in a feature's own `devcontainer-feature.json` (behaviour 43).
fn metadata_refusal(m: &Value) -> Option<&'static str> {
    let set = |k: &str| match m.get(k) {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    };
    if set("privileged") || set("capAdd") || set("securityOpt") {
        return Some(
            "asks for privileges the hardening does not give (privileged, capAdd or securityOpt)",
        );
    }
    if set("mounts") || set("entrypoint") {
        return Some("mounts and entrypoints of features are not supported");
    }
    None
}

/// The build of the features on top of `base` (behaviours 41–43): the Dockerfile, the checked
/// layers as they are and one environment file each, as a tar archive. `user` is the base image's
/// user, restored at the end.
pub fn feature_context(
    base: &str,
    user: &str,
    fetched: &[Fetched],
    remote_user: &str,
    container_user: &str,
) -> Result<Vec<u8>, String> {
    let env_key = Regex::new("^[A-Za-z_][A-Za-z0-9_]*$").map_err(|e| e.to_string())?;
    let mut docker = format!("FROM {base}\nUSER root\n");
    let mut tar = Vec::new();
    let tar_err = |e: ContextError| e.to_string();
    for i in order(fetched)? {
        let f = &fetched[i];
        if let Some(reason) = metadata_refusal(&f.metadata) {
            return Err(format!("{} {reason}", f.feature.reference));
        }
        let dir = format!("{FEATURE_DIR}/{i}");
        docker.push_str(&format!(
            "ADD features/{i}.tar {dir}/\nCOPY features/{i}.env {dir}.env\n\
             RUN cd {dir} && set -a && . {dir}.env && set +a && chmod +x install.sh && ./install.sh\n"
        ));
        let env = f.metadata.get("containerEnv").and_then(Value::as_object);
        for (k, v) in env.into_iter().flatten() {
            let v = v.as_str().unwrap_or_default();
            if !env_key.is_match(k) || v.contains(['\n', '\r']) {
                return Err(format!(
                    "{}: containerEnv {k} cannot be set",
                    f.feature.reference
                ));
            }
            let v = v.replace('\\', r"\\").replace('"', "\\\"");
            docker.push_str(&format!("ENV {k}=\"{v}\"\n"));
        }
        append_file(&mut tar, &format!("features/{i}.tar"), 0o644, &f.layer).map_err(tar_err)?;
        let env = env_file(f, remote_user, container_user);
        append_file(
            &mut tar,
            &format!("features/{i}.env"),
            0o644,
            env.as_bytes(),
        )
        .map_err(tar_err)?;
    }
    let user = if user.is_empty() { "root" } else { user };
    docker.push_str(&format!("RUN rm -rf {FEATURE_DIR}\nUSER {user}\n"));
    append_file(&mut tar, "Dockerfile", 0o644, docker.as_bytes()).map_err(tar_err)?;
    tar.resize(tar.len() + 1024, 0);
    Ok(tar)
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
