//! The egress gateway as a container of its own (`SPEC-0387` behaviour 34): the program that runs
//! in it ([`run`], the server's `gateway` command), the engine's requests that make it with nothing
//! it does not need, and the check of what the engine made.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

use ferris_idea_operations::selfhost::parse_egress;
pub use ferris_idea_operations::selfhost::{Egress, parse_gateway_image};
use serde_json::{Value, json};

use crate::connect;
use crate::egress::{BadWorkspace, Gateway, LABEL, network_name};
use crate::relay::gate;

/// The port the gateway listens on in the private network.
pub const PORT: u16 = 3128;
/// The network through which gateways reach the outside; no workspace is ever in it.
pub const UPLINK: &str = "ferris-gateways";
/// The label of a gateway's container and of the outside network.
const ROLE: &str = "dev.ferris-idea.role";
/// Most processes and threads: two for each open tunnel and one for each waiting client.
const PIDS: i64 = 512;
const MEMORY: i64 = 256 << 20;

/// The gateway container's name.
pub fn container_name(workspace: &str) -> Result<String, BadWorkspace> {
    Ok(format!("{}-gateway", network_name(workspace)?))
}

/// The engine's `networks/create` body of the outside network: gateways cannot reach each other
/// over it, and it has no IPv6 (an IPv6 destination is not reachable so far).
pub fn uplink_create() -> Value {
    json!({
        "Name": UPLINK,
        "Driver": "bridge",
        "Internal": false,
        "Attachable": false,
        "EnableIPv6": false,
        "Options": { "com.docker.network.bridge.enable_icc": "false" },
        "Labels": { ROLE: "uplink" }
    })
}

/// Checks that the network called [`UPLINK`] is the one of [`uplink_create`]; answers its id.
pub fn check_uplink(network: &Value) -> Result<String, String> {
    let made = network["Name"] == UPLINK
        && network["Driver"] == "bridge"
        && network["Labels"][ROLE] == "uplink"
        && network["Options"]["com.docker.network.bridge.enable_icc"] == "false";
    match network["Id"].as_str() {
        Some(id) if made && !id.is_empty() => Ok(id.to_owned()),
        _ => Err(format!(
            "network {UPLINK} exists but is not the one gateways use; remove or rename it"
        )),
    }
}

/// The IPv4 range of a workspace's network, from the engine's `networks/{id}` answer.
pub fn subnet(network: &Value) -> Option<String> {
    let range = network["IPAM"]["Config"].get(0)?["Subnet"].as_str()?;
    parse_subnet(range).map(|_| range.to_owned())
}

/// The gateway container's `containers/create` body: `image` with the server's program as its
/// entrypoint and only the allowlist as its input. It starts in the private network; the caller
/// joins it to [`UPLINK`] before the start.
pub fn container_create(
    workspace: &str,
    image: &str,
    subnet: &str,
    entries: &[Egress],
) -> Result<Value, BadWorkspace> {
    let name = network_name(workspace)?;
    let mut command = arguments(subnet);
    for e in entries {
        command.push("--allow".into());
        command.push(if e.host.contains(':') {
            format!("[{}]:{}", e.host.trim_matches(['[', ']']), e.port)
        } else {
            format!("{}:{}", e.host, e.port)
        });
    }
    Ok(json!({
        "Image": image,
        "Cmd": command,
        "Env": [],
        "User": "65532:65532",
        "Labels": { LABEL: workspace, ROLE: "gateway" },
        "HostConfig": {
            "NetworkMode": name.clone(),
            "ReadonlyRootfs": true,
            "Privileged": false,
            "CapDrop": ["ALL"],
            "SecurityOpt": ["no-new-privileges:true"],
            "PidsLimit": PIDS,
            "Memory": MEMORY,
            "Devices": []
        },
        "NetworkingConfig": { "EndpointsConfig": { name: {} } }
    }))
}

/// Whether `labels` are those of a gateway's container.
pub fn is_gateway(labels: &Value) -> bool {
    labels[ROLE] == "gateway"
}

fn arguments(subnet: &str) -> Vec<String> {
    ["gateway", "--within", subnet, "--port", &PORT.to_string()]
        .map(str::to_owned)
        .to_vec()
}

/// The arguments after the image's entrypoint that ask, inside the gateway's container, whether
/// the gateway refuses a tunnel to a metadata address (behaviour 32d).
pub fn check_command(subnet: &str) -> Vec<String> {
    let mut c = arguments(subnet);
    c.push("--check".into());
    c
}

/// Checks the engine's `containers/{id}/json` answer for a gateway (behaviours 34, 35): running,
/// in its workspace's network and the outside one only, and with nothing it does not need.
pub fn check_container(
    workspace: &str,
    network_id: &str,
    uplink_id: &str,
    container: &Value,
) -> Result<(), String> {
    let name = network_name(workspace).map_err(|e| e.to_string())?;
    let wrong = |what: &str| Err(format!("the egress gateway of {workspace}: {what}"));
    if container["State"]["Running"] != true {
        return wrong("is not running");
    }
    let Some(networks) = container["NetworkSettings"]["Networks"].as_object() else {
        return wrong("does not name its networks");
    };
    let on = |name: &str, id: &str| networks.get(name).is_some_and(|n| n["NetworkID"] == id);
    if networks.len() != 2 || !on(&name, network_id) || !on(UPLINK, uplink_id) {
        return wrong("is not on exactly its two networks");
    }
    let host = &container["HostConfig"];
    let empty = |v: &Value| match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    };
    let bare = host["ReadonlyRootfs"] == true
        && host["Privileged"] == false
        && host["CapDrop"] == json!(["ALL"])
        && empty(&host["CapAdd"])
        && empty(&host["Devices"])
        && host["SecurityOpt"] == json!(["no-new-privileges:true"])
        && empty(&host["PortBindings"])
        && empty(&host["Binds"])
        && empty(&host["Mounts"])
        && empty(&container["Mounts"])
        && container["Config"]["User"] == "65532:65532";
    if !bare {
        return wrong("has rights or mounts it must not have");
    }
    Ok(())
}

pub(crate) fn parse_subnet(s: &str) -> Option<(Ipv4Addr, u32)> {
    let (base, bits) = s.split_once('/')?;
    let base: Ipv4Addr = base.parse().ok()?;
    let bits: u32 = bits.parse().ok().filter(|b| (8..=30).contains(b))?;
    let mask = u32::MAX << (32 - bits);
    (base.is_private() && u32::from(base) & !mask == 0).then_some((base, mask))
}

/// This container's own address in `subnet`: the one the system would use to reach another
/// address there. No packet is sent.
fn own_address(subnet: &str) -> Result<IpAddr, String> {
    let (base, mask) =
        parse_subnet(subnet).ok_or_else(|| format!("{subnet:?} is no private IPv4 range"))?;
    let other = Ipv4Addr::from((u32::from(base) | !mask) - 1);
    let own = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|s| s.connect((other, 9)).and_then(|()| s.local_addr()))
        .map_err(|e| format!("no address in {subnet}: {e}"))?;
    match own.ip() {
        IpAddr::V4(v4) if u32::from(v4) & mask == u32::from(base) => Ok(own.ip()),
        _ => Err(format!("this container has no address in {subnet}")),
    }
}

/// Whether the gateway at `addr` answers and refuses a metadata address.
fn refuses_metadata(addr: SocketAddr) -> Result<(), String> {
    use std::io::{Read, Write};
    let wait = Duration::from_secs(5);
    let target = "169.254.169.254:80";
    let mut answer = [0u8; 13];
    TcpStream::connect_timeout(&addr, wait)
        .and_then(|mut s| {
            s.set_read_timeout(Some(wait))?;
            s.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").as_bytes())?;
            s.read_exact(&mut answer)
        })
        .map_err(|e| format!("the gateway does not answer: {e}"))?;
    if &answer == b"HTTP/1.1 403 " {
        Ok(())
    } else {
        Err("the gateway did not refuse a cloud metadata address".into())
    }
}

/// The `gateway` command: `--within <range> --port <port> [--allow <host:port>]…` serves until the
/// container ends; with `--check` it asks a running gateway instead and ends; `--within <range> --to
/// <address> --connect <port>` carries one connection into the workspace over standard input and
/// output ([`connect`]); `--within <range> --relay` carries the workspace's requests to an AI provider to
/// the server the same way ([`gate`]). `args` are the arguments after `gateway`.
pub fn run(args: &[String]) -> Result<(), String> {
    let (mut within, mut port, mut entries, mut check) = (None, None, Vec::new(), false);
    let (mut to, mut connect, mut relay) = (None, None, false);
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if a == "--check" {
            check = true;
            continue;
        }
        if a == "--relay" {
            relay = true;
            continue;
        }
        let v = args.next().ok_or_else(|| format!("{a} needs a value"))?;
        match a.as_str() {
            "--within" => within = Some(v),
            "--port" => port = v.parse::<u16>().ok().filter(|p| *p != 0),
            "--allow" => entries.push(parse_egress(v).map_err(|e| format!("--allow {v}: {e}"))?),
            "--to" => to = Some(v),
            "--connect" => connect = Some(v),
            _ => return Err(format!("unknown option {a}")),
        }
    }
    if relay {
        let (Some(within), None, None, None, true, false) =
            (within, port, to, connect, entries.is_empty(), check)
        else {
            return Err("the relay takes --within only".into());
        };
        let addr = SocketAddr::new(own_address(within)?, gate::PORT);
        let range = parse_subnet(within).ok_or("--within is no private IPv4 range")?;
        let member =
            move |ip| matches!(ip, IpAddr::V4(v4) if u32::from(v4) & range.1 == u32::from(range.0));
        return TcpListener::bind(addr)
            .and_then(|l| gate::listen(l, member, std::io::stdin(), std::io::stdout()))
            .map_err(|e| format!("{addr}: {e}"));
    }
    if to.is_some() || connect.is_some() {
        let (Some(within), Some(to), Some(at), None, true, false) =
            (within, to, connect, port, entries.is_empty(), check)
        else {
            return Err("a connection takes --within, --to and --connect only".into());
        };
        let target = connect::target(within, own_address(within)?, to, at)?;
        let mut out = std::io::stdout();
        return connect::carry(target, std::io::stdin(), &mut out, connect::AFTER_INPUT);
    }
    let (Some(within), Some(port)) = (within, port) else {
        return Err("--within and --port are required".into());
    };
    let addr = SocketAddr::new(own_address(within)?, port);
    if check {
        return refuses_metadata(addr);
    }
    let gateway = Gateway::start(addr, &entries).map_err(|e| format!("{addr}: {e}"))?;
    println!(
        "egress gateway on {}, {} entries",
        gateway.addr(),
        entries.len()
    );
    loop {
        std::thread::park();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WS: &str = "k3x9q2m7ab";

    /// SPEC-0387 AK-14 (the gateway): what is asked for, and what the engine has to answer.
    #[test]
    fn the_gateway_has_two_networks_and_nothing_it_does_not_need() {
        let entries = [
            parse_egress("crates.io:443").unwrap(),
            parse_egress("[2001:db8::7]:22").unwrap(),
        ];
        let image = "ghcr.io/acme/ide@sha256:aa";
        let b = container_create(WS, image, "172.20.0.0/16", &entries).unwrap();
        assert_eq!(b["Image"], image);
        assert_eq!(
            b["Cmd"],
            json!([
                "gateway",
                "--within",
                "172.20.0.0/16",
                "--port",
                "3128",
                "--allow",
                "crates.io:443",
                "--allow",
                "[2001:db8::7]:22"
            ])
        );
        assert!(b.get("Entrypoint").is_none() && b["HostConfig"].get("Mounts").is_none());
        let good = json!({
            "State": {"Running": true},
            "Config": {"User": "65532:65532"},
            "Mounts": [],
            "HostConfig": {
                "ReadonlyRootfs": true, "Privileged": false, "CapDrop": ["ALL"], "CapAdd": null,
                "SecurityOpt": ["no-new-privileges:true"], "Devices": [],
                "PortBindings": {}, "Binds": null
            },
            "NetworkSettings": {"Networks": {
                "ferris-ws-k3x9q2m7ab": {"NetworkID": "n1"}, UPLINK: {"NetworkID": "n2"}
            }}
        });
        assert_eq!(check_container(WS, "n1", "n2", &good), Ok(()));
        for (at, value) in [
            ("/State/Running", json!(false)),
            ("/HostConfig/ReadonlyRootfs", json!(false)),
            ("/HostConfig/CapAdd", json!(["NET_ADMIN"])),
            ("/HostConfig/SecurityOpt", json!(null)),
            ("/HostConfig/Devices", json!([{"PathOnHost": "/dev/kvm"}])),
            ("/HostConfig/Binds", json!(["/var/run/docker.sock:/s"])),
            ("/HostConfig/PortBindings", json!({"3128/tcp": []})),
            ("/Mounts", json!([{"Type": "volume"}])),
            ("/Config/User", json!("0")),
            (
                "/NetworkSettings/Networks",
                json!({UPLINK: {"NetworkID": "n2"}}),
            ),
        ] {
            let mut bad = good.clone();
            *bad.pointer_mut(at).unwrap() = value;
            assert!(check_container(WS, "n1", "n2", &bad).is_err(), "{at}");
        }
        assert!(check_container(WS, "other", "n2", &good).is_err());
        assert!(check_container(WS, "n1", "n2", &json!({})).is_err());
    }

    #[test]
    fn only_the_own_outside_network_is_used() {
        let mut n = uplink_create();
        n["Id"] = json!("n2");
        assert_eq!(check_uplink(&n).as_deref(), Ok("n2"));
        n["Labels"] = json!({});
        assert!(check_uplink(&n).is_err());
    }

    /// The program: the arguments, the own address and the question `--check` asks.
    #[test]
    fn the_command_reads_its_arguments_and_asks_a_running_gateway() {
        let run = |a: &str| run(&a.split(' ').map(str::to_owned).collect::<Vec<_>>());
        for bad in [
            "--within 172.20.0.0/16",
            "--within 8.8.8.0/24 --port 3128",
            "--within 172.20.0.1/16 --port 3128",
            "--within 172.20.0.0/16 --port 0",
            "--within 172.20.0.0/16 --port 3128 --allow 169.254.169.254:80",
            "--within 172.20.0.0/16 --port 3128 --allow *:443",
            "--listen 0.0.0.0",
            "--within 172.20.0.0/16 --connect 3000",
            "--within 172.20.0.0/16 --to 172.20.0.3",
            "--within 8.8.8.0/24 --to 8.8.8.8 --connect 53",
            "--within 172.20.0.0/16 --to 172.20.0.3 --connect 80 --port 3128",
            "--within 172.20.0.0/16 --to 172.20.0.3 --connect 80 --check",
            "--relay",
            "--within 8.8.8.0/24 --relay",
            "--within 172.20.0.0/16 --relay --port 3129",
            "--within 172.20.0.0/16 --relay --allow crates.io:443",
            "--within 172.20.0.0/16 --relay --check",
            "--within 172.20.0.0/16 --to 172.20.0.3 --connect 80 --allow crates.io:443",
        ] {
            assert!(run(bad).is_err(), "{bad}");
        }
        let on = |port| SocketAddr::from(([127, 0, 0, 1], port));
        let gateway = Gateway::start(on(0), &[]).unwrap();
        assert_eq!(refuses_metadata(gateway.addr()), Ok(()));
        let open = std::net::TcpListener::bind(on(0)).unwrap();
        let addr = open.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            use std::io::Write;
            let (mut c, _) = open.accept().unwrap();
            c.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .unwrap();
        });
        assert!(
            refuses_metadata(addr)
                .unwrap_err()
                .contains("did not refuse")
        );
        t.join().unwrap();
        assert!(
            refuses_metadata(addr)
                .unwrap_err()
                .contains("does not answer")
        );
    }
}
