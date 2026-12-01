//! Networks, volumes and prune (`SPEC-0119` v7 behaviours 15–17): lists, details, removal that
//! is refused while something uses the object, and prune plans that name exactly what goes.

use serde::Serialize;
use serde_json::Value;

use crate::docker::checked_id;
use crate::{Container, DockerError, DockerHost, Image};

/// Networks every engine has; they are never removed.
pub const BUILT_IN_NETWORKS: [&str; 3] = ["bridge", "host", "none"];

/// A network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Network {
    /// Short id (12 characters).
    pub id: String,
    /// Name.
    pub name: String,
    /// Driver, e.g. `bridge`, `overlay`.
    pub driver: String,
    /// `local`, `swarm` or `global`.
    pub scope: String,
    /// `bridge`, `host` or `none`.
    pub built_in: bool,
    /// Names of the containers attached (from the container list).
    pub containers: Vec<String>,
}

/// A volume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Volume {
    /// Full name.
    pub name: String,
    /// Driver, e.g. `local`.
    pub driver: String,
    /// A 64-hex name the engine made up.
    pub anonymous: bool,
    /// Names of the containers that mount it.
    pub containers: Vec<String>,
}

impl Volume {
    /// The name as the window shows it: an anonymous volume's name cut to 12 characters.
    pub fn label(&self) -> String {
        if self.anonymous {
            format!("{} (anonymous)", &self.name[..12])
        } else {
            self.name.clone()
        }
    }
}

/// Details of a network or a volume: `(label, value)` lines and the masked inspect JSON.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ObjectDetails {
    /// Name.
    pub name: String,
    /// Lines in order.
    pub lines: Vec<(String, String)>,
    /// The engine's inspect answer with secret-looking values masked.
    pub inspect: Value,
}

/// What a prune would remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PruneKind {
    /// Stopped containers outside Compose projects.
    Containers,
    /// Untagged images no container uses.
    Images,
    /// Networks that are not built in and have no containers.
    Networks,
    /// Anonymous volumes no container mounts.
    Volumes,
}

impl PruneKind {
    /// Parses `containers`, `images`, `networks` or `volumes`.
    pub fn parse(s: &str) -> Option<Self> {
        serde_json::from_value(Value::String(s.to_owned())).ok()
    }

    /// The plural noun.
    pub fn noun(self) -> &'static str {
        match self {
            PruneKind::Containers => "containers",
            PruneKind::Images => "images",
            PruneKind::Networks => "networks",
            PruneKind::Volumes => "volumes",
        }
    }
}

/// The items a prune removes: id (for the engine) and name (for people).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrunePlan {
    /// What is pruned.
    pub kind: PruneKind,
    /// `(id, name)` of each item, in the order they are removed.
    pub items: Vec<(String, String)>,
}

impl PrunePlan {
    /// One line for the header: count and names.
    pub fn summary(&self) -> String {
        if self.items.is_empty() {
            return format!("Nothing to prune among the {}", self.kind.noun());
        }
        let names: Vec<&str> = self.items.iter().map(|i| i.1.as_str()).collect();
        format!(
            "Prune {} {}: {}",
            self.items.len(),
            self.kind.noun(),
            names.join(", ")
        )
    }
}

/// Whether `name` is a 64-hex name the engine made up.
pub fn is_anonymous(name: &str) -> bool {
    name.len() == 64 && name.chars().all(|c| c.is_ascii_hexdigit())
}

/// The plan of a prune from the lists the window already has (behaviour 17).
pub fn prune_plan(
    kind: PruneKind,
    containers: &[Container],
    images: &[Image],
    networks: &[Network],
    volumes: &[Volume],
) -> PrunePlan {
    let items = match kind {
        PruneKind::Containers => containers
            .iter()
            .filter(|c| c.compose_project.is_none())
            .filter(|c| matches!(c.state.as_str(), "exited" | "created" | "dead"))
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect(),
        PruneKind::Images => images
            .iter()
            .filter(|i| i.tags.is_empty())
            .filter(|i| !containers.iter().any(|c| c.image_id == i.id))
            .map(|i| (i.id.clone(), format!("<none> {}", i.id)))
            .collect(),
        PruneKind::Networks => networks
            .iter()
            .filter(|n| !n.built_in && n.containers.is_empty())
            .map(|n| (n.id.clone(), n.name.clone()))
            .collect(),
        PruneKind::Volumes => volumes
            .iter()
            .filter(|v| v.anonymous && v.containers.is_empty())
            .map(|v| (v.name.clone(), v.label()))
            .collect(),
    };
    PrunePlan { kind, items }
}

fn s(v: &Value, p: &str) -> String {
    v.pointer(p)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn labels(v: &Value, out: &mut Vec<(String, String)>) {
    if let Some(map) = v.get("Labels").and_then(Value::as_object) {
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        for k in keys {
            let raw = map[k].as_str().unwrap_or_default();
            let (value, _) = crate::secrets::mask_value(k, raw);
            out.push((format!("label {k}"), value));
        }
    }
}

/// The inspect answer of a network or volume with secret-looking values of its `Labels` and
/// `Options` masked (behaviour 11).
fn mask_inspect(v: &Value) -> Value {
    let mut v = v.clone();
    for key in ["Labels", "Options"] {
        if let Some(map) = v.get_mut(key).and_then(Value::as_object_mut) {
            for (k, val) in map.iter_mut() {
                if let Some(s) = val.as_str() {
                    *val = Value::String(crate::secrets::mask_value(k, s).0);
                }
            }
        }
    }
    v
}

/// `name` is a network or volume name or id the API accepts in a path.
fn checked_name(name: &str) -> Result<&str, DockerError> {
    checked_id(name).map_err(|_| DockerError::Parse(format!("not a valid name: {name:?}")))
}

impl DockerHost {
    /// All networks with the containers attached, by name (behaviour 15).
    pub fn networks(&self) -> Result<Vec<Network>, DockerError> {
        let containers = self.containers()?;
        let v = self.json("/networks")?;
        let mut out: Vec<Network> = v
            .as_array()
            .ok_or_else(|| DockerError::Parse("network list is not an array".into()))?
            .iter()
            .map(|n| {
                let name = s(n, "/Name");
                Network {
                    id: crate::docker::short_id(&s(n, "/Id")),
                    driver: s(n, "/Driver"),
                    scope: s(n, "/Scope"),
                    built_in: BUILT_IN_NETWORKS.contains(&name.as_str()),
                    containers: containers
                        .iter()
                        .filter(|c| c.networks.contains(&name))
                        .map(|c| c.name.clone())
                        .collect(),
                    name,
                }
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// Details of network `name` (behaviour 15).
    pub fn network_details(&self, name: &str) -> Result<ObjectDetails, DockerError> {
        let v = self.json(&format!("/networks/{}", checked_name(name)?))?;
        let mut lines = vec![
            ("id".to_owned(), s(&v, "/Id")),
            ("driver".to_owned(), s(&v, "/Driver")),
            ("scope".to_owned(), s(&v, "/Scope")),
            (
                "internal".to_owned(),
                v.get("Internal")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    .to_string(),
            ),
            (
                "attachable".to_owned(),
                v.get("Attachable")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    .to_string(),
            ),
        ];
        for c in v
            .pointer("/IPAM/Config")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            lines.push(("subnet".into(), s(c, "/Subnet")));
            if !s(c, "/Gateway").is_empty() {
                lines.push(("gateway".into(), s(c, "/Gateway")));
            }
        }
        if let Some(cs) = v.get("Containers").and_then(Value::as_object) {
            let mut list: Vec<(String, String)> = cs
                .values()
                .map(|c| (s(c, "/Name"), s(c, "/IPv4Address")))
                .collect();
            list.sort();
            for (n, addr) in list {
                lines.push((format!("container {n}"), addr));
            }
        }
        labels(&v, &mut lines);
        Ok(ObjectDetails {
            name: s(&v, "/Name"),
            lines,
            inspect: mask_inspect(&v),
        })
    }

    /// Removes network `name`; a built-in network or one with containers is refused without
    /// asking the engine (behaviour 15).
    pub fn remove_network(&self, name: &str) -> Result<(), DockerError> {
        let all = self.networks()?;
        let n = all
            .iter()
            .find(|n| n.name == name || n.id == name)
            .ok_or_else(|| DockerError::Http(404, format!("no network {name}")))?;
        if n.built_in {
            return Err(DockerError::Http(
                403,
                format!("{} is built in and cannot be removed", n.name),
            ));
        }
        if !n.containers.is_empty() {
            return Err(DockerError::Http(
                409,
                format!(
                    "{} has containers attached: {}",
                    n.name,
                    n.containers.join(", ")
                ),
            ));
        }
        self.call("DELETE", &format!("/networks/{}", checked_name(&n.id)?))
            .map(|_| ())
    }

    /// All volumes with the containers that mount them, by name (behaviour 16).
    pub fn volumes(&self) -> Result<Vec<Volume>, DockerError> {
        let containers = self.containers()?;
        let v = self.json("/volumes")?;
        let mut out: Vec<Volume> = v
            .get("Volumes")
            .and_then(Value::as_array)
            .map(|a| a.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let name = s(x, "/Name");
                Volume {
                    driver: s(x, "/Driver"),
                    anonymous: is_anonymous(&name),
                    containers: containers
                        .iter()
                        .filter(|c| c.volumes.contains(&name))
                        .map(|c| c.name.clone())
                        .collect(),
                    name,
                }
            })
            .collect();
        out.sort_by(|a, b| (a.anonymous, &a.name).cmp(&(b.anonymous, &b.name)));
        Ok(out)
    }

    /// Details of volume `name` (behaviour 16).
    pub fn volume_details(&self, name: &str) -> Result<ObjectDetails, DockerError> {
        let v = self.json(&format!("/volumes/{}", checked_name(name)?))?;
        let users: Vec<String> = self
            .containers()?
            .into_iter()
            .filter(|c| c.volumes.iter().any(|x| x == name))
            .map(|c| format!("{} ({})", c.name, c.state))
            .collect();
        let mut lines = vec![
            ("driver".to_owned(), s(&v, "/Driver")),
            ("mount point".to_owned(), s(&v, "/Mountpoint")),
            ("scope".to_owned(), s(&v, "/Scope")),
            ("created".to_owned(), s(&v, "/CreatedAt")),
            (
                "used by".to_owned(),
                if users.is_empty() {
                    "no container".into()
                } else {
                    users.join(", ")
                },
            ),
        ];
        labels(&v, &mut lines);
        Ok(ObjectDetails {
            name: s(&v, "/Name"),
            lines,
            inspect: mask_inspect(&v),
        })
    }

    /// Removes volume `name`; a volume in use is refused without asking the engine
    /// (behaviour 16).
    pub fn remove_volume(&self, name: &str) -> Result<(), DockerError> {
        let users: Vec<String> = self
            .containers()?
            .into_iter()
            .filter(|c| c.volumes.iter().any(|x| x == name))
            .map(|c| c.name)
            .collect();
        if !users.is_empty() {
            return Err(DockerError::Http(
                409,
                format!("{name} is used by {}", users.join(", ")),
            ));
        }
        self.call("DELETE", &format!("/volumes/{}", checked_name(name)?))
            .map(|_| ())
    }

    /// The prune plan of `kind` from the engine's current lists.
    pub fn prune_plan(&self, kind: PruneKind) -> Result<PrunePlan, DockerError> {
        let containers = self.containers()?;
        let (images, networks, volumes) = match kind {
            PruneKind::Images => (self.images()?, vec![], vec![]),
            PruneKind::Networks => (vec![], self.networks()?, vec![]),
            PruneKind::Volumes => (vec![], vec![], self.volumes()?),
            PruneKind::Containers => (vec![], vec![], vec![]),
        };
        Ok(prune_plan(kind, &containers, &images, &networks, &volumes))
    }

    /// Removes exactly the items of `plan`, one by one; returns each item's name with its error,
    /// if any (behaviour 17).
    pub fn prune(&self, plan: &PrunePlan) -> Vec<(String, Option<String>)> {
        plan.items
            .iter()
            .map(|(id, name)| {
                let done =
                    match plan.kind {
                        PruneKind::Containers => checked_id(id)
                            .and_then(|id| self.call("DELETE", &format!("/containers/{id}"))),
                        PruneKind::Images => checked_id(id)
                            .and_then(|id| self.call("DELETE", &format!("/images/{id}"))),
                        PruneKind::Networks => checked_id(id)
                            .and_then(|id| self.call("DELETE", &format!("/networks/{id}"))),
                        PruneKind::Volumes => checked_id(id)
                            .and_then(|id| self.call("DELETE", &format!("/volumes/{id}"))),
                    };
                (name.clone(), done.err().map(|e| e.to_string()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, state: &str, project: Option<&str>, image_id: &str) -> Container {
        Container {
            id: format!("{name}-id"),
            name: name.into(),
            image: "x".into(),
            image_id: image_id.into(),
            state: state.into(),
            status: String::new(),
            ports: vec![],
            compose_project: project.map(str::to_owned),
            compose_service: None,
            compose_dir: None,
            networks: vec![],
            volumes: vec![],
            compose_number: None,
        }
    }

    #[test]
    fn prune_plans_name_exactly_what_goes() {
        let containers = vec![
            c("web", "running", None, "aaa"),
            c("old", "exited", None, "bbb"),
            c("svc", "exited", Some("shop"), "bbb"),
        ];
        let p = prune_plan(PruneKind::Containers, &containers, &[], &[], &[]);
        assert_eq!(p.items, vec![("old-id".into(), "old".into())]);
        assert_eq!(p.summary(), "Prune 1 containers: old");
        let images = vec![
            Image {
                id: "bbb".into(),
                tags: vec![],
                size: 0,
                created: 0,
            },
            Image {
                id: "ccc".into(),
                tags: vec![],
                size: 0,
                created: 0,
            },
            Image {
                id: "ddd".into(),
                tags: vec!["n:1".into()],
                size: 0,
                created: 0,
            },
        ];
        let p = prune_plan(PruneKind::Images, &containers, &images, &[], &[]);
        assert_eq!(p.items, vec![("ccc".into(), "<none> ccc".into())]);
        let net = |n: &str, used: bool| Network {
            id: format!("{n}1"),
            name: n.into(),
            driver: "bridge".into(),
            scope: "local".into(),
            built_in: BUILT_IN_NETWORKS.contains(&n),
            containers: if used { vec!["web".into()] } else { vec![] },
        };
        let nets = vec![net("bridge", false), net("app", true), net("spare", false)];
        let p = prune_plan(PruneKind::Networks, &[], &[], &nets, &[]);
        assert_eq!(p.items, vec![("spare1".into(), "spare".into())]);
        let anon = "a".repeat(64);
        let vol = |n: &str, used: bool| Volume {
            name: n.into(),
            driver: "local".into(),
            anonymous: is_anonymous(n),
            containers: if used { vec!["web".into()] } else { vec![] },
        };
        let vols = vec![
            vol("data", false),
            vol(&anon, false),
            vol(&"b".repeat(64), true),
        ];
        let p = prune_plan(PruneKind::Volumes, &[], &[], &[], &vols);
        assert_eq!(
            p.items,
            vec![(anon.clone(), "aaaaaaaaaaaa (anonymous)".into())]
        );
        assert_eq!(
            prune_plan(PruneKind::Volumes, &[], &[], &[], &[]).summary(),
            "Nothing to prune among the volumes"
        );
        assert_eq!(PruneKind::parse("networks"), Some(PruneKind::Networks));
        assert_eq!(PruneKind::parse("all"), None);
    }
}
