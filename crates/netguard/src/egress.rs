//! Outgoing traffic of a workspace (`SPEC-0387` behaviours 1–6): the egress gateway is the
//! allowlist proxy of `SPEC-0347` with the rules of `workspaces.egress_allow`, listening on the
//! address of the workspace's private network, and the engine's plan for that network. The
//! gateway is a container of its own and the only other member of that network; the host has no
//! address in it (v3 behaviours 33–35). Nothing here starts a container: the caller applies the
//! plan and asks [`check_engine`], [`check_network`] and [`check_container`] whether the engine did.

use std::io;
use std::net::{IpAddr, SocketAddr};

pub use ferris_idea_operations::selfhost::{Egress, parse_egress};
pub use ferris_idea_sandbox::proxy::{METADATA_REFUSED, check_target};
use ferris_idea_sandbox::{AllowlistProxy, Decision, HostName, HostRule};
use serde_json::{Value, json};

/// A workspace id that is no network name part: 8 to 40 of `[a-z0-9]` (as `SPEC-0387`
/// behaviour 9).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is no workspace id: 8 to 40 of `a`–`z`, `0`–`9`")]
pub struct BadWorkspace(pub String);

fn checked(workspace: &str) -> Result<&str, BadWorkspace> {
    let ok = (8..=40).contains(&workspace.len())
        && workspace
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    if ok {
        Ok(workspace)
    } else {
        Err(BadWorkspace(workspace.to_string()))
    }
}

/// The gateway rules of `egress_allow` entries (behaviour 3): a name matches exactly that name, an
/// address exactly that address. An empty list gives no rule: nothing goes out.
pub fn gateway_rules(entries: &[Egress]) -> Vec<HostRule> {
    entries
        .iter()
        .map(|e| {
            let host = e.host.trim_start_matches('[').trim_end_matches(']');
            let name = match host.parse::<IpAddr>() {
                Ok(ip) => HostName::Ip(ip),
                Err(_) => HostName::Exact(host.trim_end_matches('.').to_ascii_lowercase()),
            };
            HostRule { name, port: e.port }
        })
        .collect()
}

/// A workspace's egress gateway (behaviour 2).
pub struct Gateway {
    proxy: AllowlistProxy,
}

impl Gateway {
    /// Starts the gateway on `addr`, the address the workspace's private network gives it; never
    /// an unspecified address.
    pub fn start(addr: SocketAddr, entries: &[Egress]) -> io::Result<Self> {
        Ok(Self {
            proxy: AllowlistProxy::start_on(addr, gateway_rules(entries))?,
        })
    }

    /// The address it listens on.
    pub fn addr(&self) -> SocketAddr {
        self.proxy.addr()
    }

    /// The decisions so far, oldest first; at most the last 1000 (behaviour 5).
    pub fn decisions(&self) -> Vec<Decision> {
        self.proxy.decisions()
    }

    /// The workspace's proxy variables, both cases; `NO_PROXY` is not set.
    pub fn env(&self) -> Vec<(String, String)> {
        self.proxy.env()
    }
}

/// The label that names the workspace of a network or container.
pub const LABEL: &str = "dev.ferris-idea.workspace";

/// The name of a workspace's private network.
pub fn network_name(workspace: &str) -> Result<String, BadWorkspace> {
    Ok(format!("ferris-ws-{}", checked(workspace)?))
}

/// The engine's `networks/create` body for a workspace (behaviours 6, 33): internal, so the engine
/// gives it no route out, without masquerading, and isolated, so the host gets no address in it: on
/// an internal network alone a workspace still reaches every service that listens on the host.
pub fn network_create(workspace: &str) -> Result<Value, BadWorkspace> {
    Ok(json!({
        "Name": network_name(workspace)?,
        "Driver": "bridge",
        "Internal": true,
        "Attachable": false,
        "EnableIPv6": false,
        "Options": {
            "com.docker.network.bridge.enable_ip_masquerade": "false",
            "com.docker.network.bridge.enable_icc": "true",
            "com.docker.network.bridge.gateway_mode_ipv4": "isolated"
        },
        "Labels": { LABEL: workspace }
    }))
}

/// Refuses an engine whose internal networks forward DNS queries to the outside (CVE-2024-29018;
/// behaviour 35): before 23.0.11, 24, before 25.0.5, and the pre-releases of 26.0.0. A version that
/// cannot be read is refused.
pub fn check_engine(version: &str) -> Result<(), String> {
    let (numbers, pre) = match version.split_once(['-', '+', '~']) {
        Some((n, _)) => (n, true),
        None => (version, false),
    };
    let parts: Option<Vec<u32>> = numbers.split('.').map(|p| p.parse().ok()).collect();
    let sound = match parts.as_deref() {
        Some([23, 0, patch]) => *patch >= 11,
        Some([25, 0, patch]) => *patch >= 5,
        Some([26, 0, 0]) => !pre,
        Some([major, _, _]) => *major >= 26,
        _ => false,
    };
    if sound {
        Ok(())
    } else {
        Err(format!(
            "engine version {version:?} may forward DNS queries out of an internal network \
             (CVE-2024-29018)"
        ))
    }
}

/// Checks the engine's `networks/{id}` answer for a workspace's network (behaviour 35): what the
/// engine made, not what was asked for, since an engine may ignore an option it does not know.
/// `members` are the ids of exactly the containers that may be in it: the gateway before the
/// workspace starts, then both. A field that is missing counts as wrong.
pub fn check_network(workspace: &str, network: &Value, members: &[&str]) -> Result<(), String> {
    let name = network_name(workspace).map_err(|e| e.to_string())?;
    let wrong = |what: &str| Err(format!("network {name}: {what}"));
    if network["Name"] != name.as_str() || network["Labels"][LABEL] != workspace {
        return wrong("is not this workspace's");
    }
    if network["Driver"] != "bridge" || network["Internal"] != true {
        return wrong("is not internal");
    }
    if network["EnableIPv6"] != false {
        return wrong("has IPv6");
    }
    let Some(ranges) = network["IPAM"]["Config"]
        .as_array()
        .filter(|r| !r.is_empty())
    else {
        return wrong("does not say whether the host has an address in it");
    };
    let none = |v: &Value| v.is_null() || v == "";
    if !ranges.iter().all(|r| r.is_object() && none(&r["Gateway"])) {
        return wrong("gives the host an address, so the workspace could reach the host");
    }
    let Some(inside) = network["Containers"].as_object() else {
        return wrong("does not name its members");
    };
    if let Some(id) = inside.keys().find(|id| !members.contains(&id.as_str())) {
        return wrong(&format!("has a foreign member {id}"));
    }
    if let Some(id) = members.iter().find(|id| !inside.contains_key(**id)) {
        return wrong(&format!("lacks its member {id}"));
    }
    Ok(())
}

/// Checks the engine's `containers/{id}/json` answer for the workspace's container
/// (behaviours 35, 39): it is on the network `network_id` only, publishes no port and has no
/// added host names.
pub fn check_container(workspace: &str, network_id: &str, container: &Value) -> Result<(), String> {
    let name = network_name(workspace).map_err(|e| e.to_string())?;
    let wrong = |what: &str| Err(format!("the container of workspace {workspace}: {what}"));
    let host = &container["HostConfig"];
    if host["NetworkMode"] != name.as_str() {
        return wrong("was not made on its private network");
    }
    let Some(networks) = container["NetworkSettings"]["Networks"].as_object() else {
        return wrong("does not name its networks");
    };
    // The engine fills in the id when the container starts.
    let its_own = |n: &Value| n["NetworkID"] == "" || n["NetworkID"] == network_id;
    if networks.len() != 1 || !networks.get(&name).is_some_and(its_own) {
        return wrong("is on another network");
    }
    let empty = |v: &Value| match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    };
    if !empty(&host["PortBindings"]) {
        return wrong("publishes a port");
    }
    if !empty(&host["ExtraHosts"]) {
        return wrong("has added host names");
    }
    Ok(())
}

/// The address of member `id` in a workspace's network, from the engine's `networks/{id}` answer:
/// the gateway's, where the workspace finds it (behaviours 2, 34). Only a private IPv4 address.
pub fn member_ip(network: &Value, id: &str) -> Option<IpAddr> {
    let address = network["Containers"][id]["IPv4Address"].as_str()?;
    match address.split('/').next()?.parse().ok()? {
        IpAddr::V4(v4) if v4.is_private() => Some(IpAddr::V4(v4)),
        _ => None,
    }
}

/// The part of the workspace container's `containers/create` body that puts it on its private
/// network only and points it at the gateway (behaviours 2, 6).
pub fn container_network(workspace: &str, gateway: SocketAddr) -> Result<Value, BadWorkspace> {
    let name = network_name(workspace)?;
    let url = format!("http://{gateway}");
    let env: Vec<String> = ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"]
        .iter()
        .flat_map(|k| [k.to_string(), k.to_ascii_lowercase()])
        .map(|k| format!("{k}={url}"))
        .collect();
    Ok(json!({
        "Env": env,
        "HostConfig": { "NetworkMode": name.clone() },
        "NetworkingConfig": { "EndpointsConfig": { name: {} } }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0387 AK-3: the private network plan.
    #[test]
    fn the_private_network_has_no_route_out() {
        let ws = "k3x9q2m7ab";
        for bad in ["short", "UPPERCASE1", "k3x9q2m7ab/../x", &"a".repeat(41)] {
            assert!(network_create(bad).is_err(), "{bad}");
        }
        let net = network_create(ws).unwrap();
        assert_eq!(net["Name"], "ferris-ws-k3x9q2m7ab");
        assert_eq!(net["Internal"], true);
        assert_eq!(
            net["Options"]["com.docker.network.bridge.enable_ip_masquerade"],
            "false"
        );
        assert_eq!(net["Labels"]["dev.ferris-idea.workspace"], ws);
        assert_eq!(
            net["Options"]["com.docker.network.bridge.gateway_mode_ipv4"],
            "isolated"
        );
        let c = container_network(ws, "10.89.0.1:3128".parse().unwrap()).unwrap();
        assert_eq!(c["HostConfig"]["NetworkMode"], "ferris-ws-k3x9q2m7ab");
        let endpoints = c["NetworkingConfig"]["EndpointsConfig"]
            .as_object()
            .unwrap();
        assert_eq!(
            endpoints.keys().collect::<Vec<_>>(),
            ["ferris-ws-k3x9q2m7ab"]
        );
        let env: Vec<&str> = c["Env"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert!(
            env.contains(&"HTTPS_PROXY=http://10.89.0.1:3128"),
            "{env:?}"
        );
        assert!(env.contains(&"all_proxy=http://10.89.0.1:3128"), "{env:?}");
        assert!(
            !env.iter()
                .any(|e| e.to_ascii_uppercase().starts_with("NO_PROXY")),
            "{env:?}"
        );
    }

    /// Shortened answers of Docker Engine 29.5.2 to [`network_create`]'s body, with the gateway
    /// mode `isolated` or the engine's default (`nat`).
    fn answered(gateway: Option<&str>, members: &[(&str, &str)]) -> Value {
        let mut range = json!({"Subnet": "172.20.0.0/16"});
        if let Some(g) = gateway {
            range["Gateway"] = json!(g);
        }
        let mut inside = serde_json::Map::new();
        for (id, ip) in members {
            inside.insert(
                id.to_string(),
                json!({"IPv4Address": ip, "IPv6Address": ""}),
            );
        }
        json!({
            "Name": "ferris-ws-k3x9q2m7ab", "Id": "d6f086ab547f", "Driver": "bridge",
            "EnableIPv4": true, "EnableIPv6": false, "Internal": true, "Attachable": false,
            "IPAM": {"Driver": "default", "Options": null, "Config": [range]},
            "Labels": {"dev.ferris-idea.workspace": "k3x9q2m7ab"},
            "Containers": inside
        })
    }

    /// SPEC-0387 AK-14 (the network): only the network that was planned passes, by the engine's
    /// answer.
    #[test]
    fn a_network_the_host_or_a_stranger_is_in_is_refused() {
        let ws = "k3x9q2m7ab";
        let gw = ("2b8d414e125e", "172.20.0.1/16");
        let own = ("002498bb0534", "172.20.0.2/16");
        let good = answered(None, &[gw]);
        assert_eq!(check_network(ws, &good, &[gw.0]), Ok(()));
        let both = answered(None, &[gw, own]);
        assert_eq!(check_network(ws, &both, &[gw.0, own.0]), Ok(()));
        assert_eq!(member_ip(&both, gw.0), "172.20.0.1".parse().ok());
        assert_eq!(member_ip(&both, "unknown"), None);
        let public = answered(None, &[("g", "8.8.8.8/8")]);
        assert_eq!(member_ip(&public, "g"), None);

        let host = answered(Some("172.20.0.254"), &[gw]);
        let e = check_network(ws, &host, &[gw.0]).unwrap_err();
        assert!(e.contains("reach the host"), "{e}");
        let e = check_network(ws, &both, &[gw.0]).unwrap_err();
        assert!(e.contains("foreign member 002498bb0534"), "{e}");
        let e = check_network(ws, &good, &[gw.0, own.0]).unwrap_err();
        assert!(e.contains("lacks its member"), "{e}");
        assert!(check_network("otherws123", &good, &[gw.0]).is_err());
        for (field, value) in [
            ("Internal", json!(false)),
            ("EnableIPv6", json!(true)),
            ("Driver", json!("host")),
            ("Labels", json!({})),
            ("IPAM", json!({"Config": []})),
            ("Containers", Value::Null),
        ] {
            let mut bad = good.clone();
            bad[field] = value;
            assert!(check_network(ws, &bad, &[gw.0]).is_err(), "{field}");
            bad.as_object_mut().unwrap().remove(field);
            assert!(check_network(ws, &bad, &[gw.0]).is_err(), "{field} missing");
        }
    }

    /// SPEC-0387 AK-14 (the container): one network, no published port, no added host names.
    #[test]
    fn a_container_on_a_second_network_is_refused() {
        let (ws, net) = ("k3x9q2m7ab", "ferris-ws-k3x9q2m7ab");
        let made = |id: &str| {
            json!({
                "HostConfig": {"NetworkMode": net, "PortBindings": {}, "ExtraHosts": null},
                "NetworkSettings": {"Networks": {net: {"NetworkID": id, "Gateway": ""}}}
            })
        };
        assert_eq!(check_container(ws, "d6f0", &made("")), Ok(()));
        assert_eq!(check_container(ws, "d6f0", &made("d6f0")), Ok(()));
        assert!(check_container(ws, "d6f0", &made("e2df")).is_err());
        let mut second = made("d6f0");
        second["NetworkSettings"]["Networks"]["bridge"] = json!({"NetworkID": "aa"});
        let e = check_container(ws, "d6f0", &second).unwrap_err();
        assert!(e.contains("another network"), "{e}");
        for (field, value) in [
            ("NetworkMode", json!("bridge")),
            (
                "PortBindings",
                json!({"3000/tcp": [{"HostIp": "127.0.0.1"}]}),
            ),
            ("ExtraHosts", json!(["host.docker.internal:host-gateway"])),
        ] {
            let mut bad = made("d6f0");
            bad["HostConfig"][field] = value;
            assert!(check_container(ws, "d6f0", &bad).is_err(), "{field}");
        }
        assert!(check_container(ws, "d6f0", &json!({})).is_err());
    }

    /// SPEC-0387 AK-14 (the engine): CVE-2024-29018.
    #[test]
    fn an_engine_that_leaks_dns_is_refused() {
        for v in [
            "23.0.11",
            "25.0.5",
            "26.0.0",
            "26.1.4",
            "29.5.2",
            "29.5.2-ce",
        ] {
            assert_eq!(check_engine(v), Ok(()), "{v}");
        }
        for v in [
            "20.10.24",
            "23.0.10",
            "24.0.9",
            "25.0.4",
            "26.0.0-rc2",
            "5.4.0",
            "",
            "dev",
        ] {
            assert!(check_engine(v).is_err(), "{v}");
        }
    }

    /// SPEC-0387 AK-2 (rules): names and addresses become exact rules; no entry, no rule.
    #[test]
    fn entries_become_exact_rules() {
        let e = |host: &str, port| Egress {
            host: host.into(),
            port,
        };
        let rules = gateway_rules(&[
            e("Crates.IO", 443),
            e("2001:db8::1", 22),
            e("[2001:db8::2]", 22),
        ]);
        let shown: Vec<String> = rules.iter().map(ToString::to_string).collect();
        assert_eq!(
            shown,
            ["crates.io:443", "[2001:db8::1]:22", "[2001:db8::2]:22"]
        );
        assert!(rules[0].matches("crates.io", 443));
        assert!(!rules[0].matches("static.crates.io", 443));
        assert!(gateway_rules(&[]).is_empty());
    }
}
