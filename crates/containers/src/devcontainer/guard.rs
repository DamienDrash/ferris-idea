//! What guards a running web IDE workspace after its start (`SPEC-0387` behaviours 35, 37, 39): the
//! check of network, gateway and container by the engine's answers, the gateway that ended and is
//! started again, and the way to a port through that gateway. A question the engine does not
//! answer is a failed check, and the caller then stops the workspace.

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use ferris_idea_netguard::connect::{self, CONNECTED};
use ferris_idea_netguard::egress::{
    self, check_network, container_network, member_ip, network_name,
};
use ferris_idea_netguard::gateway::{self, Egress, UPLINK, parse_gateway_image};
use ferris_idea_netguard::proxy::CONNECT_TIMEOUT;
use ferris_idea_netguard::relay::gate;
use serde_json::Value;

use super::private::{READY, check_rights, id_of, refuse};
use super::up::UpError;
use crate::channel::{Channel, ChannelError, ChannelReader, ChannelWriter, End};
use crate::{DockerHost, ExecOptions};

/// How long the engine may take to run the gateway's program, beside the connection itself.
const ENGINE: Duration = Duration::from_secs(5);

/// A running workspace and what the configuration says about its way out.
#[derive(Debug, Clone)]
pub struct Guard {
    host: DockerHost,
    workspace: String,
    container: String,
    egress: Vec<Egress>,
    gateway_image: String,
    agent: bool,
}

/// What [`Guard::keep`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// The gateway runs and everything is as it was made.
    Sound,
    /// The gateway had ended; it runs again, and everything is as it was made.
    StartedAgain,
}

/// What the engine showed of a sound workspace.
struct Seen {
    gateway: String,
    entrypoint: Vec<String>,
    range: String,
    /// The workspace's own address.
    address: Ipv4Addr,
    /// The gateway's address.
    at: IpAddr,
}

impl Guard {
    /// The workspace `workspace` in the container `container` (its whole id), with the
    /// configuration's `egress` and `gateway_image` as they are now.
    pub fn new(
        host: DockerHost,
        workspace: &str,
        container: &str,
        egress: Vec<Egress>,
        gateway_image: &str,
    ) -> Result<Self, UpError> {
        network_name(workspace).map_err(refuse)?;
        Ok(Self {
            host,
            workspace: workspace.to_owned(),
            container: container.to_owned(),
            egress,
            gateway_image: parse_gateway_image(gateway_image).map_err(refuse)?,
            agent: false,
        })
    }

    /// It is an AI agent's container, started by [`super::agent::start`], and `egress` its hosts.
    pub fn for_agent(self) -> Self {
        Self {
            agent: true,
            ..self
        }
    }

    /// Whether the workspace is as its start made it (behaviour 37): its network, its gateway with
    /// the image and entries of the configuration, its container, and the proxy it was given.
    pub fn check(&self) -> Result<(), UpError> {
        self.look().map(|_| ())
    }

    /// [`Guard::check`], after starting the gateway again when it had ended. An error means that the
    /// workspace has to stop.
    pub fn keep(&self) -> Result<Kept, UpError> {
        let gateway = self.gateway()?;
        if gateway["State"]["Running"] == true {
            self.look()?;
            return Ok(Kept::Sound);
        }
        let id = id_of(&gateway)?;
        self.host
            .call("POST", &format!("/containers/{id}/start"))
            .map_err(|e| refuse(format!("its egress gateway ended and does not start: {e}")))?;
        let seen = self.look()?;
        let command: Vec<String> = seen
            .entrypoint
            .into_iter()
            .chain(gateway::check_command(&seen.range))
            .collect();
        let started = Instant::now();
        loop {
            let out = self
                .host
                .exec(&id, &command, &ExecOptions::default(), READY)?;
            if out.exit_code == Some(0) {
                break;
            }
            if started.elapsed() > READY {
                return Err(refuse("its egress gateway started again and is not ready"));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        self.look()?;
        Ok(Kept::StartedAgain)
    }

    /// The engine's answer for the gateway's container, which carries this workspace's labels.
    fn gateway(&self) -> Result<Value, UpError> {
        let name = gateway::container_name(&self.workspace).map_err(refuse)?;
        let gateway = self.host.json(&format!("/containers/{name}/json"))?;
        let labels = &gateway["Config"]["Labels"];
        if labels[egress::LABEL] != self.workspace.as_str() || !gateway::is_gateway(labels) {
            return Err(UpError::Foreign(name));
        }
        Ok(gateway)
    }

    fn look(&self) -> Result<Seen, UpError> {
        let ws = self.workspace.as_str();
        let name = network_name(ws).map_err(refuse)?;
        let network = self.host.json(&format!("/networks/{name}"))?;
        let network_id = id_of(&network)?;
        let uplink = self.host.json(&format!("/networks/{UPLINK}"))?;
        let uplink_id = gateway::check_uplink(&uplink).map_err(refuse)?;
        let gateway = self.gateway()?;
        let gateway_id = id_of(&gateway)?;
        gateway::check_container(ws, &network_id, &uplink_id, &gateway).map_err(refuse)?;
        let members = [gateway_id.as_str(), self.container.as_str()];
        check_network(ws, &network, &members).map_err(refuse)?;

        let range = gateway::subnet(&network)
            .ok_or_else(|| refuse("the engine names no private IPv4 range"))?;
        let asked = gateway::container_create(ws, &self.gateway_image, &range, &self.egress)
            .map_err(refuse)?;
        let config = &gateway["Config"];
        if config["Image"] != asked["Image"] || config["Cmd"] != asked["Cmd"] {
            return Err(refuse(
                "its egress gateway runs another image or other entries than the configuration has now",
            ));
        }

        let container = self
            .host
            .json(&format!("/containers/{}/json", self.container))?;
        let labels = &container["Config"]["Labels"];
        if container["Id"] != self.container.as_str()
            || labels[egress::LABEL] != ws
            || gateway::is_gateway(labels)
            || container["State"]["Running"] != true
        {
            return Err(refuse("its container is gone or does not run"));
        }
        egress::check_container(ws, &network_id, &container).map_err(refuse)?;
        check_rights(&container, self.agent)?;

        // The variables of a running container cannot be changed, so the gateway keeps its address.
        let at = member_ip(&network, &gateway_id)
            .ok_or_else(|| refuse("the engine names no address of the egress gateway"))?;
        let given = container_network(ws, (at, gateway::PORT).into()).map_err(refuse)?;
        let has = container["Config"]["Env"].as_array();
        let mut given = given["Env"].as_array().into_iter().flatten();
        if !given.all(|v| has.is_some_and(|h| h.contains(v))) {
            return Err(refuse(
                "its egress gateway has another address than the one the workspace was given",
            ));
        }
        let Some(IpAddr::V4(address)) = member_ip(&network, &self.container) else {
            return Err(refuse("the engine names no address of the workspace"));
        };
        let entrypoint = serde_json::from_value(config["Entrypoint"].clone())
            .ok()
            .filter(|e: &Vec<String>| !e.is_empty())
            .ok_or_else(|| refuse("its egress gateway has no entrypoint"))?;
        Ok(Seen {
            gateway: gateway_id,
            entrypoint,
            range,
            address,
            at,
        })
    }

    /// Starts the relay's end in the gateway (`SPEC-0386` behaviour 68a) after checking the workspace
    /// again; with it the gateway's address in the private network.
    pub fn relay(&self) -> Result<(Channel, IpAddr), PortError> {
        let seen = self.look()?;
        let command: Vec<String> = seen
            .entrypoint
            .into_iter()
            .chain(gate::command(&seen.range))
            .collect();
        let options = ExecOptions::default();
        let channel = self.host.open_channel(&seen.gateway, &command, &options)?;
        Ok((channel, seen.at))
    }
}

/// Why there is no connection to a port of a workspace. The text is for the operator's log, never
/// for a visitor.
#[derive(Debug, thiserror::Error)]
pub enum PortError {
    /// [`connect::MOST`] connections are open.
    #[error("the workspace has {} connections open already", connect::MOST)]
    Busy,
    /// The workspace is not as its start made it.
    #[error(transparent)]
    Unsound(#[from] UpError),
    /// The engine did not run the gateway's program.
    #[error(transparent)]
    Channel(#[from] ChannelError),
    /// The program has no connection; its own words.
    #[error("port {0} of the workspace does not answer: {1}")]
    Silent(u16, String),
}

/// The way to the ports of a running workspace. Which port may be asked for is the caller's to
/// decide: only one that is registered (behaviour 39).
pub struct Ports {
    guard: Guard,
    open: Arc<AtomicUsize>,
}

/// One connection to a port of the workspace.
pub struct PortConnection {
    /// What the application sends. Dropping it ends the connection.
    pub reader: PortReader,
    /// What goes to the application; dropping it says that nothing more comes.
    pub writer: ChannelWriter,
    /// Ends the connection from any thread.
    pub end: End,
}

/// The reading half, which holds the connection's place among the [`connect::MOST`].
pub struct PortReader {
    inner: ChannelReader,
    _place: Place,
}

impl Read for PortReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

struct Place(Arc<AtomicUsize>);

impl Place {
    fn take(open: &Arc<AtomicUsize>) -> Option<Self> {
        let place = Self(Arc::clone(open));
        (open.fetch_add(1, Ordering::SeqCst) < connect::MOST).then_some(place)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Ports {
    /// The ports of the workspace that `guard` guards.
    pub fn new(guard: Guard) -> Self {
        Self {
            guard,
            open: Arc::default(),
        }
    }

    /// Connects to `port` of the workspace after checking it again: answers when the application
    /// has taken the connection.
    pub fn connect(&self, port: u16) -> Result<PortConnection, PortError> {
        let place = Place::take(&self.open).ok_or(PortError::Busy)?;
        let seen = self.guard.look()?;
        let command: Vec<String> = seen
            .entrypoint
            .into_iter()
            .chain(connect::command(&seen.range, seen.address, port))
            .collect();
        let mut channel =
            self.guard
                .host
                .open_channel(&seen.gateway, &command, &ExecOptions::default())?;
        let (done, waiting) = std::sync::mpsc::channel::<()>();
        let end = channel.end.clone();
        std::thread::spawn(move || {
            if waiting.recv_timeout(CONNECT_TIMEOUT + ENGINE) == Err(RecvTimeoutError::Timeout) {
                end.end();
            }
        });
        let mut line = [0u8; CONNECTED.len()];
        let said = channel.reader.read_exact(&mut line);
        drop(done);
        if said.is_err() || line != *CONNECTED {
            let why = channel.errors.tail().trim().to_owned();
            return Err(PortError::Silent(port, why));
        }
        Ok(PortConnection {
            reader: PortReader {
                inner: channel.reader,
                _place: place,
            },
            writer: channel.writer,
            end: channel.end,
        })
    }
}
