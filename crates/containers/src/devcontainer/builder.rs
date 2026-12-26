//! The contained build of a web IDE workspace's image (`SPEC-0387` v5.3 behaviour 36b): the operator's
//! builder runs in a container with the workspace's rights, network, gateway, isolation and sizes and
//! waits for the build context on its standard input. It gets the context, and with it the first line
//! of the project's code, only after the engine showed all of that. It has no secret, no folder of the
//! server and no cache, and what it leaves is checked by [`super::built_image`].

use std::collections::BTreeMap;
use std::io::{BufReader, BufWriter, Read, Write};
use std::net::Shutdown;
use std::path::Path;
use std::time::{Duration, Instant};

use ferris_idea_netguard::egress;
use serde_json::{Value, json};

use super::built_image::{Broken, rewrite, the_file};
use super::context::{build_context, query_value};
use super::private::{NAMESPACES, Ready, SERVER_LABEL, id_of, image_of, refuse};
use super::up::{UpError, tail};
use super::{CAPABILITIES, PIDS_LIMIT};
use crate::docker::{parse_response, read_upgrade_head};
use crate::stream::idle;
use crate::{DockerError, DockerHost, StopFlag};

/// Largest packed image taken from a build.
pub const RESULT_LIMIT: u64 = 4 << 30;
/// Repository of the images builds make; the tag is the workspace. No project may name it.
pub const BUILT: &str = "localhost/ferris-idea-build";

/// The program a builder's image must start.
const PROGRAM: &str = "/kaniko/executor";
/// A volume of the builder: under gVisor the engine does not see the container's own files.
const OUT: &str = "/kaniko/out";

/// The build a plan asks for.
pub(super) struct Build<'a> {
    pub dockerfile: &'a Path,
    pub context: &'a Path,
    pub args: &'a BTreeMap<String, String>,
    pub target: Option<&'a str>,
}

/// The name of the image built for `workspace`.
pub(super) fn image_name(workspace: &str) -> String {
    format!("{BUILT}:{workspace}")
}

/// Removes the image built for `workspace`, if there is one. One that a container kept for inspection
/// still uses stays until that container goes.
pub(super) fn remove_image(host: &DockerHost, workspace: &str) -> Result<(), DockerError> {
    match host.call("DELETE", &format!("/images/{}", image_name(workspace))) {
        Ok(_) | Err(DockerError::Http(404 | 409, _)) => Ok(()),
        Err(e) => Err(e),
    }
}

impl Ready<'_> {
    /// Builds in a container like the workspace's and answers the id of the image the engine then has.
    pub(super) fn build(&self, build: &Build, runtime: &str) -> Result<String, UpError> {
        let host = self.host;
        let context = build_context(build.context, build.dockerfile)?;
        let image = self.builder()?;
        let body = self.builder_body(&image, build, &context.dockerfile, runtime);
        let path = format!(
            "/containers/create?name=ferris-ws-{}-builder",
            self.private.workspace
        );
        let id = id_of(&host.call_json("POST", &path, &body)?)?;
        self.check(&id, &body, false)?;
        host.call("POST", &format!("/containers/{id}/start"))?;
        let checked = self
            .check(&id, &body, true)
            .and_then(|()| self.private.inner.check_limits(host, &id));
        if let Err(why) = checked {
            // A builder that did not even wait says more than what is missing of it now.
            let state = host.json(&format!("/containers/{id}/json"))?["State"].clone();
            return Err(match state["Running"] == false {
                true => self.failed(&id, "the builder ended before it got the build context"),
                false => why,
            });
        }
        let state = self.feed(&id, &context.tar)?;
        drop(context);
        if state["OOMKilled"] == true || state["ExitCode"] == 137 {
            let mib = self.private.inner.memory_mib;
            let why = format!(
                "it used up the memory of the workspace ({mib} MiB, workspaces.memory_mib)"
            );
            return Err(self.failed(&id, &why));
        }
        if state["ExitCode"] != 0 {
            let why = format!(
                "the builder ended with exit code {}; the end of its output is in the server's own \
                 log. A host that is not on workspaces.egress_allow is refused, also for the images \
                 a Dockerfile names",
                state["ExitCode"]
            );
            return Err(self.failed(&id, &why));
        }
        let built = self.take(&id)?;
        // The workspace's network may hold only the gateway when the workspace is made.
        host.call("DELETE", &format!("/containers/{id}?force=1&v=1"))?;
        Ok(built)
    }

    /// The operator's builder, fetched outside the gateway as the gateway's own image is.
    fn builder(&self) -> Result<String, UpError> {
        let image = self.private.builder.as_deref().ok_or_else(|| {
            refuse("workspaces.builder_image is not set, so no image can be built")
        })?;
        let found = match image_of(self.host, image)? {
            Some(v) => v,
            None => {
                self.host.pull(image, &StopFlag::default(), |_| {})?;
                image_of(self.host, image)?
                    .ok_or_else(|| refuse(format!("{image} was not pulled")))?
            }
        };
        if found["Config"]["Entrypoint"] != json!([PROGRAM]) {
            return Err(refuse(format!(
                "workspaces.builder_image {image} does not start {PROGRAM}, so it is no builder this \
                 server knows"
            )));
        }
        Ok(image.to_owned())
    }

    fn builder_body(&self, image: &str, build: &Build, dockerfile: &str, runtime: &str) -> Value {
        let mut command = vec![
            "--context=tar://stdin".to_owned(),
            "--no-push".into(),
            format!("--tar-path={OUT}/image.tar"),
            format!("--destination={}", image_name(&self.private.workspace)),
            "--cache=false".into(),
            format!("--dockerfile={dockerfile}"),
        ];
        command.extend(build.target.map(|t| format!("--target={t}")));
        let args = build.args.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let args = self.proxied(args);
        command.extend(args.into_iter().map(|a| format!("--build-arg={a}")));
        let mut body = json!({
            "Image": image,
            "Entrypoint": [PROGRAM],
            "Cmd": command,
            // It writes files of any owner, with no right the workspace lacks.
            "User": "0:0",
            "Env": self.proxied(Vec::new()),
            "OpenStdin": true,
            "StdinOnce": true,
            "Labels": {egress::LABEL: self.private.workspace, "dev.ferris-idea.role": "builder",
                SERVER_LABEL: self.private.inner.server},
            "NetworkingConfig": self.container["NetworkingConfig"],
            "HostConfig": {
                "Mounts": [{"Type": "volume", "Target": OUT}],
                "PortBindings": {},
                "ExtraHosts": [],
                "Privileged": false,
                "CapDrop": ["ALL"],
                "CapAdd": CAPABILITIES,
                "SecurityOpt": ["no-new-privileges:true"],
                "PidsLimit": PIDS_LIMIT,
                "NetworkMode": self.container["HostConfig"]["NetworkMode"],
                "Devices": [],
                "Runtime": runtime,
                "LogConfig": {"Type": "json-file", "Config": {"max-size": "1m", "max-file": "1"}},
            },
        });
        let limits = &mut body["HostConfig"];
        for (field, own) in NAMESPACES {
            limits[field] = json!(own);
        }
        self.private.inner.limit(limits);
        body
    }

    /// Sends the context to the waiting builder and answers its state once it ended.
    fn feed(&self, id: &str, tar: &[u8]) -> Result<Value, UpError> {
        let path = format!("/containers/{id}/attach?stream=1&stdin=1");
        let mut conn = self.host.send("POST", &path, None, true)?;
        read_upgrade_head(conn.as_mut())?;
        let (writer, end) = conn
            .handles()
            .ok_or_else(|| refuse("a build needs the engine's Unix socket"))?;
        let end = &end;
        std::thread::scope(|s| {
            s.spawn(move || {
                // A builder that ends early closes the connection; its exit code says so.
                let mut writer = BufWriter::with_capacity(1 << 16, writer);
                let _ = gzip(&mut writer, tar).and_then(|()| writer.flush());
                end(Shutdown::Write);
            });
            let state = self.wait(id);
            // Also when the builder never reads: nobody waits for it any longer.
            end(Shutdown::Both);
            state
        })
    }

    fn wait(&self, id: &str) -> Result<Value, UpError> {
        loop {
            let mut v = self.host.json(&format!("/containers/{id}/json"))?;
            if v["State"]["Running"] != true {
                return Ok(v["State"].take());
            }
            if self.time_left().is_zero() {
                return Err(self.failed(id, "it took longer than a start of the workspace may"));
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    /// A failed build with the last of its log.
    fn failed(&self, id: &str, message: &str) -> UpError {
        let log = self.host.logs(id, 20_000).unwrap_or_default();
        UpError::Build {
            message: message.to_owned(),
            output: tail(&plain(&log)),
        }
    }

    /// Takes the builder's result into the engine under the server's own name.
    fn take(&self, id: &str) -> Result<String, UpError> {
        let host = self.host;
        let refused = |why: String| refuse(format!("the build's result was refused: {why}"));
        let name = image_name(&self.private.workspace);
        let file = query_value(&format!("{OUT}/image.tar"));
        let path = format!("/containers/{id}/archive?path={file}");
        let answer = match host.open_stream("GET", &path) {
            Err(DockerError::Http(404, _)) => return Err(refused("there is none".into())),
            other => other?,
        };
        let until = Instant::now() + self.time_left();
        let mut from = BufReader::with_capacity(1 << 16, Patient(answer, until));
        let size = the_file(&mut from).map_err(|b| self.broken(b, &refused))?;
        let limit = self.private.result_limit;
        if size > limit {
            return Err(refused(format!(
                "the packed image has {} MiB, and at most {} MiB are taken",
                size.div_ceil(1 << 20),
                limit >> 20
            )));
        }

        let mut conn = host.connect()?;
        conn.read_timeout(Some(self.time_left().max(Duration::from_secs(1))));
        let head = "POST /images/load?quiet=1 HTTP/1.1\r\nHost: docker\r\nUser-Agent: FerrisIDEA\r\n\
                    Content-Type: application/x-tar\r\nTransfer-Encoding: chunked\r\n\
                    Connection: close\r\n\r\n";
        conn.write_all(head.as_bytes())
            .map_err(|e| DockerError::Connect(host.to_string(), e.to_string()))?;
        let mut out = BufWriter::with_capacity(1 << 16, Chunks(&mut conn));
        let sent = rewrite(&mut from.take(size), &mut out, &name)
            .and_then(|ids| out.flush().map(|()| ids).map_err(Broken::Engine));
        // Without the last chunk the engine drops what it got.
        let _ = out.into_parts();
        let sent = match sent {
            Err(Broken::Wrong(why)) => return Err(refused(why)),
            Ok(ids) => conn
                .write_all(b"0\r\n\r\n")
                .map(|()| ids)
                .map_err(Broken::Engine),
            engine => engine,
        };
        let mut raw = Vec::new();
        let read = conn.read_to_end(&mut raw);
        let failure = match parse_response(&raw) {
            Ok((status, body)) if status >= 300 => Some(crate::docker::message(&body)),
            Ok((_, body)) => String::from_utf8_lossy(&body).lines().find_map(|l| {
                let v: Value = serde_json::from_str(l).ok()?;
                v["error"].as_str().map(str::to_owned)
            }),
            Err(e) => Some(read.err().map_or(e.to_string(), |e| e.to_string())),
        };
        if let Some(why) = failure {
            return Err(refused(format!("the engine does not take it: {why}")));
        }
        let layers = sent.map_err(|b| self.broken(b, &refused))?;

        let Some(made) = image_of(host, &name)? else {
            return Err(refused("the engine has no image of it".into()));
        };
        if made["RootFS"]["Layers"] != json!(layers) {
            return Err(refused("the engine shows other layers".into()));
        }
        id_of(&made)
    }

    fn broken(&self, why: Broken, refused: &dyn Fn(String) -> UpError) -> UpError {
        match why {
            Broken::Wrong(why) => refused(why),
            Broken::Engine(e) => DockerError::Connect(self.host.to_string(), e.to_string()).into(),
        }
    }
}

/// An answer that is read until a moment; the pauses of its connection are waited for.
struct Patient(Box<dyn Read + Send>, Instant);

impl Read for Patient {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            match self.0.read(buf) {
                Err(e) if idle(&e) && Instant::now() < self.1 => {}
                other => return other,
            }
        }
    }
}

/// A request body in chunks; each write is one.
struct Chunks<W>(W);

impl<W: Write> Write for Chunks<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // An empty chunk would end the body.
        if !buf.is_empty() {
            write!(self.0, "{:x}\r\n", buf.len())?;
            self.0.write_all(buf)?;
            self.0.write_all(b"\r\n")?;
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// Writes `data`, which is not empty, as a gzip file of stored blocks: the builder takes no plain
/// archive on its input, and the socket needs no smaller one.
fn gzip(out: &mut impl Write, data: &[u8]) -> std::io::Result<()> {
    out.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff])?;
    let mut blocks = data.chunks(usize::from(u16::MAX)).peekable();
    while let Some(block) = blocks.next() {
        let len = u16::try_from(block.len()).unwrap_or(u16::MAX);
        out.write_all(&[u8::from(blocks.peek().is_none())])?;
        out.write_all(&len.to_le_bytes())?;
        out.write_all(&(!len).to_le_bytes())?;
        out.write_all(block)?;
    }
    let table: [u32; 256] =
        std::array::from_fn(|n| (0..8).fold(n as u32, |c, _| (c >> 1) ^ (0xedb8_8320 * (c & 1))));
    let crc = data.iter().fold(!0u32, |c, b| {
        table[usize::from(c.to_le_bytes()[0] ^ b)] ^ (c >> 8)
    });
    out.write_all(&(!crc).to_le_bytes())?;
    // The length modulo 2^32, as the format has it.
    out.write_all(&(data.len() as u32).to_le_bytes())
}

/// A builder's log as text and nothing else: no terminal sequence, no control character, and none that
/// turns or hides what follows it.
fn plain(log: &str) -> String {
    let mut out = String::new();
    let mut chars = log.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' if chars.peek() == Some(&'[') => {
                chars.next();
                while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {}
            }
            '\n' | '\t' => out.push(c),
            '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0387 AK-20: the context as the system's own `gzip` reads it, over several blocks.
    #[cfg(unix)]
    #[test]
    fn the_context_is_a_gzip_file() {
        for size in [1, 512, 65_535, 65_536, 200_000] {
            let data: Vec<u8> = (0..size).map(|n: u32| (n * 7 % 251) as u8).collect();
            let mut packed = Vec::new();
            gzip(&mut packed, &data).unwrap();
            let mut child = std::process::Command::new("gzip")
                .arg("-dc")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let mut input = child.stdin.take().unwrap();
            let writer = std::thread::spawn(move || input.write_all(&packed).unwrap());
            let out = child.wait_with_output().unwrap();
            writer.join().unwrap();
            assert!(out.status.success() && out.stdout == data, "{size}");
        }
    }

    #[test]
    fn a_log_is_only_text() {
        let log = "\u{1b}[36mINFO\u{1b}[0m[0000]\r\n\ta\u{7}\u{202e}b\u{9b}31m\u{1b}]0;t\u{7}ü\n";
        assert_eq!(plain(log), "INFO[0000]\n\tab31m]0;tü\n");
        assert_eq!(plain("\u{1b}[31"), "");
    }
}
