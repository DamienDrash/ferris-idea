//! More Kubernetes kinds in sections, YAML, describe and debug containers (`SPEC-0119` v7
//! behaviours 23, 24 and 26). Secret values are never read: secrets are listed through a
//! template that prints only their keys, and a secret's YAML has its values masked before it is
//! written out.

use serde::Serialize;
use serde_json::Value;

use crate::kube::{age, checked, now, resource};
use crate::secrets::{MASK, is_secret_name, mask_value};
use crate::{KubeError, KubeResource, Kubectl};

/// The image of a debug container: pinned, never `latest` (behaviour 26).
pub const DEBUG_IMAGE: &str = "busybox:1.36.1";

/// The annotation `kubectl apply` keeps the applied object in.
const LAST_APPLIED: &str = "kubectl.kubernetes.io/last-applied-configuration";

/// How many events are listed.
const EVENTS: usize = 100;

/// A section of the Kubernetes tree (behaviour 21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KubeSection {
    /// Deployments, stateful and daemon sets, replica sets, replication controllers, jobs, cron
    /// jobs, pods.
    Workloads,
    /// Services, ingresses, network policies.
    Network,
    /// Config maps and secrets.
    Configuration,
    /// Persistent volume claims, persistent volumes, storage classes.
    Storage,
    /// Custom resource definitions.
    Crds,
    /// The namespace's events.
    Events,
}

impl KubeSection {
    /// All sections in tree order.
    pub const ALL: [KubeSection; 6] = [
        KubeSection::Workloads,
        KubeSection::Network,
        KubeSection::Configuration,
        KubeSection::Storage,
        KubeSection::Crds,
        KubeSection::Events,
    ];

    /// Parses the MCP name.
    pub fn parse(s: &str) -> Option<Self> {
        serde_json::from_value(Value::String(s.to_owned())).ok()
    }

    /// The heading in the window.
    pub fn title(self) -> &'static str {
        match self {
            KubeSection::Workloads => "Workloads",
            KubeSection::Network => "Network",
            KubeSection::Configuration => "Configuration",
            KubeSection::Storage => "Storage",
            KubeSection::Crds => "Custom Resources",
            KubeSection::Events => "Events",
        }
    }

    /// The section a kind of [`Kubectl::resources`] belongs to.
    pub fn of_kind(kind: &str) -> Self {
        match kind {
            "Service" | "Ingress" | "NetworkPolicy" => KubeSection::Network,
            "ConfigMap" | "Secret" => KubeSection::Configuration,
            "PersistentVolumeClaim" | "PersistentVolume" | "StorageClass" => KubeSection::Storage,
            "CustomResourceDefinition" => KubeSection::Crds,
            "Event" => KubeSection::Events,
            _ => KubeSection::Workloads,
        }
    }
}

/// The template that prints a secret's name, type, creation time and key names, never a value.
const SECRET_TEMPLATE: &str = "{{range .items}}{{.metadata.name}}\t{{.type}}\t{{.metadata.creationTimestamp}}\t{{range $k, $v := .data}}{{$k}} {{end}}\n{{end}}";

fn s(v: &Value, p: &str) -> String {
    v.pointer(p)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn n(v: &Value, p: &str) -> u64 {
    v.pointer(p).and_then(Value::as_u64).unwrap_or(0)
}

fn row(kind: &str, item: &Value, now: i64) -> KubeResource {
    KubeResource {
        kind: kind.to_owned(),
        name: s(item, "/metadata/name"),
        namespace: s(item, "/metadata/namespace"),
        status: String::new(),
        ready: None,
        restarts: None,
        age: age(&s(item, "/metadata/creationTimestamp"), now),
        detail: String::new(),
        ports: Vec::new(),
    }
}

/// One object of the new kinds (behaviour 23); the kinds of `SPEC-0119` v1 as before.
pub fn more_resource(item: &Value, now: i64) -> KubeResource {
    let kind = s(item, "/kind");
    let mut r = row(&kind, item, now);
    match kind.as_str() {
        "CronJob" => {
            let suspended = item.pointer("/spec/suspend").and_then(Value::as_bool) == Some(true);
            let active = item
                .pointer("/status/active")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            r.status = if suspended {
                "Suspended".into()
            } else {
                "Scheduled".into()
            };
            r.ready = Some(format!("{active} active"));
            let last = s(item, "/status/lastScheduleTime");
            r.detail = format!(
                "{} · last {}",
                s(item, "/spec/schedule"),
                if last.is_empty() {
                    "never".into()
                } else {
                    age(&last, now)
                }
            );
        }
        "ReplicaSet" | "ReplicationController" => {
            let wanted = item
                .pointer("/spec/replicas")
                .and_then(Value::as_u64)
                .unwrap_or(1);
            let ready = n(item, "/status/readyReplicas");
            r.status = if ready >= wanted {
                "Available".into()
            } else {
                "Progressing".into()
            };
            r.ready = Some(format!("{ready}/{wanted}"));
        }
        "Ingress" => {
            let hosts: Vec<String> = item
                .pointer("/spec/rules")
                .and_then(Value::as_array)
                .map(|rs| {
                    rs.iter()
                        .map(|x| s(x, "/host"))
                        .filter(|h| !h.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let address: Vec<String> = item
                .pointer("/status/loadBalancer/ingress")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| {
                            if s(x, "/ip").is_empty() {
                                s(x, "/hostname")
                            } else {
                                s(x, "/ip")
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            r.status = s(item, "/spec/ingressClassName");
            r.detail = format!(
                "{} {}",
                if hosts.is_empty() {
                    "*".into()
                } else {
                    hosts.join(",")
                },
                address.join(",")
            )
            .trim()
            .to_owned();
        }
        "NetworkPolicy" => {
            let types: Vec<String> = item
                .pointer("/spec/policyTypes")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            r.status = types.join(",");
        }
        "ConfigMap" => {
            let keys = item
                .get("data")
                .and_then(Value::as_object)
                .map_or(0, |m| m.len())
                + item
                    .get("binaryData")
                    .and_then(Value::as_object)
                    .map_or(0, |m| m.len());
            r.status = format!("{keys} keys");
        }
        "PersistentVolumeClaim" => {
            r.status = s(item, "/status/phase");
            let modes: Vec<String> = item
                .pointer("/status/accessModes")
                .or_else(|| item.pointer("/spec/accessModes"))
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            r.detail = format!(
                "{} {} {}",
                s(item, "/status/capacity/storage"),
                modes.join(","),
                s(item, "/spec/storageClassName")
            )
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        }
        "PersistentVolume" => {
            r.status = s(item, "/status/phase");
            let claim = s(item, "/spec/claimRef/name");
            r.detail = format!("{} {}", s(item, "/spec/capacity/storage"), claim)
                .trim()
                .to_owned();
        }
        "StorageClass" => {
            r.status = s(item, "/provisioner");
            r.detail = s(item, "/reclaimPolicy");
        }
        "CustomResourceDefinition" => {
            let versions: Vec<String> = item
                .pointer("/spec/versions")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| s(v, "/name")).collect())
                .unwrap_or_default();
            r.status = s(item, "/spec/scope");
            r.detail = format!(
                "{} {} {}",
                s(item, "/spec/group"),
                s(item, "/spec/names/kind"),
                versions.join(",")
            );
        }
        "Event" => {
            let object = format!(
                "{}/{}",
                s(item, "/involvedObject/kind"),
                s(item, "/involvedObject/name")
            );
            let when = [
                "/lastTimestamp",
                "/eventTime",
                "/firstTimestamp",
                "/metadata/creationTimestamp",
            ]
            .iter()
            .map(|p| s(item, p))
            .find(|t| !t.is_empty())
            .unwrap_or_default();
            r.name = object;
            r.status = format!("{} {}", s(item, "/type"), s(item, "/reason"));
            r.ready = Some(format!("×{}", n(item, "/count").max(1)));
            r.age = age(&when, now);
            r.detail = s(item, "/message");
        }
        _ => return resource(item, now),
    }
    r
}

/// When an event last happened, for sorting newest first.
fn event_time(item: &Value) -> String {
    [
        "/lastTimestamp",
        "/eventTime",
        "/firstTimestamp",
        "/metadata/creationTimestamp",
    ]
    .iter()
    .map(|p| s(item, p))
    .find(|t| !t.is_empty())
    .unwrap_or_default()
}

/// Secrets from the output of [`SECRET_TEMPLATE`]: name, type, age, key names.
pub fn parse_secrets(out: &str, namespace: &str, now: i64) -> Vec<KubeResource> {
    out.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut f = l.split('\t');
            let name = f.next().unwrap_or_default().to_owned();
            let kind = f.next().unwrap_or_default().to_owned();
            let created = f.next().unwrap_or_default();
            let keys: Vec<&str> = f.next().unwrap_or_default().split_whitespace().collect();
            KubeResource {
                kind: "Secret".into(),
                name,
                namespace: namespace.to_owned(),
                status: kind,
                ready: Some(format!("{} keys", keys.len())),
                restarts: None,
                age: age(created, now),
                detail: keys.join(", "),
                ports: Vec::new(),
            }
        })
        .collect()
}

/// An object as JSON with every secret value masked (behaviour 24): a secret's `data` and
/// `stringData` values and its last-applied annotation; environment values of secret-looking
/// names and URL passwords anywhere in a pod template.
pub fn mask_object(v: &Value) -> Value {
    let mut v = v.clone();
    let secret = v.get("kind").and_then(Value::as_str) == Some("Secret");
    if secret {
        for key in ["data", "stringData"] {
            if let Some(m) = v.get_mut(key).and_then(Value::as_object_mut) {
                for val in m.values_mut() {
                    *val = Value::String(MASK.into());
                }
            }
        }
    }
    if let Some(a) = v
        .pointer_mut("/metadata/annotations")
        .and_then(Value::as_object_mut)
    {
        for (k, val) in a.iter_mut() {
            if k == LAST_APPLIED && !secret {
                // The object as applied, with its own secrets: masked the same way.
                *val = Value::String(
                    val.as_str()
                        .and_then(|x| serde_json::from_str::<Value>(x).ok())
                        .map_or_else(|| MASK.to_owned(), |inner| mask_object(&inner).to_string()),
                );
            } else if (secret && k == LAST_APPLIED)
                || val.as_str().is_some_and(|x| mask_value(k, x).1)
            {
                *val = Value::String(MASK.into());
            }
        }
    }
    mask_env(&mut v);
    v
}

/// Masks `env` entries `{name, value}` with secret-looking names anywhere below `v`.
fn mask_env(v: &mut Value) {
    match v {
        Value::Object(m) => {
            if let Some(Value::Array(env)) = m.get_mut("env") {
                for e in env.iter_mut() {
                    let name = e
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if let Some(val) = e.get_mut("value")
                        && let Some(text) = val.as_str()
                    {
                        let (masked, changed) = mask_value(&name, text);
                        if changed {
                            *val = Value::String(masked);
                        }
                    }
                }
            }
            for x in m.values_mut() {
                mask_env(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(mask_env),
        _ => {}
    }
}

/// `kubectl describe` text with `NAME: value` lines of secret-looking names masked
/// (behaviour 24).
pub fn mask_describe(text: &str) -> String {
    text.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if let Some((name, value)) = trimmed.split_once(':') {
                let value_t = value.trim();
                if !name.contains(' ')
                    && !value_t.is_empty()
                    && is_secret_name(name)
                    && !value_t.ends_with("bytes")
                {
                    let lead = &line[..line.len() - trimmed.len()];
                    let gap = &value[..value.len() - value.trim_start().len()];
                    return format!("{lead}{name}:{gap}{MASK}");
                }
            }
            crate::secrets::mask_assignment(line).0
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// kubectl's resource name of a kind for `get`/`describe`.
pub fn resource_name(kind: &str) -> Result<String, KubeError> {
    if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(KubeError::Failed(format!("not a kind: {kind:?}")));
    }
    Ok(kind.to_ascii_lowercase())
}

impl Kubectl {
    /// The objects of `section` in `namespace` of `context` (cluster-wide for CRDs and the
    /// cluster parts of Storage), behaviour 23.
    pub fn section(
        &self,
        context: &str,
        namespace: &str,
        section: KubeSection,
    ) -> Result<Vec<KubeResource>, KubeError> {
        let (context, namespace) = (checked(context)?, checked(namespace)?);
        let now = now();
        let get = |kinds: &str, namespaced: bool| -> Result<Vec<Value>, KubeError> {
            let mut args = vec!["get", kinds, "-o", "json", "--context", context];
            if namespaced {
                args.extend(["--namespace", namespace]);
            }
            Ok(self
                .json(&args)?
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default())
        };
        let mut out: Vec<KubeResource> = match section {
            KubeSection::Workloads => {
                let mut v: Vec<KubeResource> = self
                    .resources(context, namespace)?
                    .into_iter()
                    .filter(|r| r.kind != "Service")
                    .collect();
                v.extend(
                    get("cronjobs,replicasets,replicationcontrollers", true)?
                        .iter()
                        .map(|i| more_resource(i, now)),
                );
                v
            }
            KubeSection::Network => {
                let mut v: Vec<KubeResource> = self
                    .resources(context, namespace)?
                    .into_iter()
                    .filter(|r| r.kind == "Service")
                    .collect();
                v.extend(
                    get("ingresses,networkpolicies", true)?
                        .iter()
                        .map(|i| more_resource(i, now)),
                );
                v
            }
            KubeSection::Configuration => {
                let mut v: Vec<KubeResource> = get("configmaps", true)?
                    .iter()
                    .map(|i| more_resource(i, now))
                    .collect();
                let template = format!("go-template={SECRET_TEMPLATE}");
                let text = self.run(&[
                    "get",
                    "secrets",
                    "-o",
                    &template,
                    "--context",
                    context,
                    "--namespace",
                    namespace,
                ])?;
                v.extend(parse_secrets(&text, namespace, now));
                v
            }
            KubeSection::Storage => {
                let mut v: Vec<KubeResource> = get("persistentvolumeclaims", true)?
                    .iter()
                    .map(|i| more_resource(i, now))
                    .collect();
                v.extend(
                    get("persistentvolumes,storageclasses", false)?
                        .iter()
                        .map(|i| more_resource(i, now)),
                );
                v
            }
            KubeSection::Crds => get("customresourcedefinitions", false)?
                .iter()
                .map(|i| more_resource(i, now))
                .collect(),
            KubeSection::Events => {
                let mut items = get("events", true)?;
                items.sort_by_key(|i| std::cmp::Reverse(event_time(i)));
                items.truncate(EVENTS);
                return Ok(items.iter().map(|i| more_resource(i, now)).collect());
            }
        };
        let order = [
            "Deployment",
            "StatefulSet",
            "DaemonSet",
            "ReplicaSet",
            "ReplicationController",
            "Job",
            "CronJob",
            "Pod",
            "Service",
            "Ingress",
            "NetworkPolicy",
            "ConfigMap",
            "Secret",
            "PersistentVolumeClaim",
            "PersistentVolume",
            "StorageClass",
        ];
        out.sort_by_key(|r| {
            (
                order
                    .iter()
                    .position(|k| *k == r.kind)
                    .unwrap_or(order.len()),
                r.name.clone(),
            )
        });
        Ok(out)
    }

    /// One object as masked YAML (behaviour 24).
    pub fn object_yaml(
        &self,
        context: &str,
        namespace: &str,
        kind: &str,
        name: &str,
    ) -> Result<String, KubeError> {
        let target = format!("{}/{}", resource_name(kind)?, checked(name)?);
        let v = self.json(&[
            "get",
            &target,
            "-o",
            "json",
            "--context",
            checked(context)?,
            "--namespace",
            checked(namespace)?,
        ])?;
        Ok(crate::yaml::to_yaml(&mask_object(&v)))
    }

    /// `kubectl describe` of one object, masked (behaviour 24).
    pub fn describe_object(
        &self,
        context: &str,
        namespace: &str,
        kind: &str,
        name: &str,
    ) -> Result<String, KubeError> {
        let text = self.run(&[
            "describe",
            &resource_name(kind)?,
            checked(name)?,
            "--context",
            checked(context)?,
            "--namespace",
            checked(namespace)?,
        ])?;
        Ok(mask_describe(&text))
    }

    /// The first container of pod `pod`, the target of a debug container.
    pub fn first_container(
        &self,
        context: &str,
        namespace: &str,
        pod: &str,
    ) -> Result<String, KubeError> {
        let target = format!("pod/{}", checked(pod)?);
        let v = self.json(&[
            "get",
            &target,
            "-o",
            "json",
            "--context",
            checked(context)?,
            "--namespace",
            checked(namespace)?,
        ])?;
        v.pointer("/spec/containers/0/name")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| KubeError::Parse(format!("{pod} has no containers")))
    }

    /// Arguments of `kubectl debug` for a new ephemeral container in `pod` (behaviour 26):
    /// interactive with a shell when `command` is `None`, else the container `name` running the
    /// command in the background (its output is read with [`Self::debug_run`]).
    pub fn debug_args(
        &self,
        context: &str,
        namespace: &str,
        pod: &str,
        target: &str,
        image: &str,
        command: Option<(&str, &[String])>,
    ) -> Result<Vec<String>, KubeError> {
        let image = crate::images::ImageRef::parse(image)
            .ok_or_else(|| KubeError::Failed(format!("not an image reference: {image:?}")))?;
        let mut args: Vec<String> = vec!["debug".into()];
        if command.is_none() {
            args.push("-it".into());
        }
        args.extend([
            checked(pod)?.to_owned(),
            format!("--image={}", image.full()),
            format!("--target={}", checked(target)?),
            "--profile=general".into(),
        ]);
        if let Some((name, _)) = command {
            args.push(format!("--container={}", checked(name)?));
        }
        args.extend([
            "--context".into(),
            checked(context)?.to_owned(),
            "--namespace".into(),
            checked(namespace)?.to_owned(),
            "--".into(),
        ]);
        match command {
            None => args.push("sh".into()),
            Some((_, c)) => args.extend(c.iter().cloned()),
        }
        Ok(args)
    }

    /// Runs `command` in a new ephemeral container `name` of `pod` and returns its output and
    /// exit code once it ended (behaviour 27): `kubectl debug` without attaching, the container's
    /// state polled until it terminated (at most `timeout`), then its logs. Reading the logs
    /// afterwards loses no output, unlike attaching to a command that ends at once.
    #[allow(clippy::too_many_arguments)]
    pub fn debug_run(
        &self,
        context: &str,
        namespace: &str,
        pod: &str,
        target: &str,
        image: &str,
        name: &str,
        command: &[String],
        timeout: std::time::Duration,
    ) -> Result<crate::ExecOutput, KubeError> {
        let args = self.debug_args(
            context,
            namespace,
            pod,
            target,
            image,
            Some((name, command)),
        )?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.run(&refs)?;
        let started = std::time::Instant::now();
        let object = format!("pod/{}", checked(pod)?);
        let exit_code = loop {
            let v = self.json(&[
                "get",
                &object,
                "-o",
                "json",
                "--context",
                context,
                "--namespace",
                namespace,
            ])?;
            let ended = v
                .pointer("/status/ephemeralContainerStatuses")
                .and_then(Value::as_array)
                .and_then(|a| {
                    a.iter()
                        .find(|c| c.get("name").and_then(Value::as_str) == Some(name))
                })
                .and_then(|c| c.pointer("/state/terminated"))
                .map(|t| t.get("exitCode").and_then(Value::as_i64));
            if let Some(code) = ended {
                break code;
            }
            if started.elapsed() > timeout {
                break None;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        };
        let output = self.run(&[
            "logs",
            checked(pod)?,
            "-c",
            name,
            "--context",
            context,
            "--namespace",
            namespace,
        ])?;
        Ok(crate::ExecOutput {
            output,
            exit_code,
            truncated: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn new_kinds_and_events() {
        let now = 1_800_000_000;
        let cj = json!({"kind": "CronJob", "metadata": {"name": "nightly", "creationTimestamp": "2026-11-01T10:00:00Z"},
            "spec": {"schedule": "0 3 * * *"}, "status": {"active": [{}]}});
        let r = more_resource(&cj, now);
        assert_eq!(
            (r.status.as_str(), r.ready.as_deref()),
            ("Scheduled", Some("1 active"))
        );
        assert!(
            r.detail.starts_with("0 3 * * * · last never"),
            "{}",
            r.detail
        );
        let ing = json!({"kind": "Ingress", "metadata": {"name": "web"}, "spec": {"ingressClassName": "traefik",
            "rules": [{"host": "shop.test"}]}, "status": {"loadBalancer": {"ingress": [{"ip": "10.0.0.5"}]}}});
        assert_eq!(more_resource(&ing, now).detail, "shop.test 10.0.0.5");
        let pvc = json!({"kind": "PersistentVolumeClaim", "metadata": {"name": "data"}, "spec": {"storageClassName": "local-path"},
            "status": {"phase": "Bound", "capacity": {"storage": "1Gi"}, "accessModes": ["ReadWriteOnce"]}});
        let r = more_resource(&pvc, now);
        assert_eq!(
            (r.status.as_str(), r.detail.as_str()),
            ("Bound", "1Gi ReadWriteOnce local-path")
        );
        let ev = json!({"kind": "Event", "type": "Warning", "reason": "BackOff", "count": 3, "message": "Back-off restarting",
            "involvedObject": {"kind": "Pod", "name": "web-7d9"}, "lastTimestamp": "2026-11-24T08:00:00Z"});
        let r = more_resource(&ev, now);
        assert_eq!(
            (r.name.as_str(), r.status.as_str(), r.ready.as_deref()),
            ("Pod/web-7d9", "Warning BackOff", Some("×3"))
        );
        let s = parse_secrets(
            "db\tOpaque\t2026-11-01T10:00:00Z\tpassword user \n",
            "shop",
            now,
        );
        assert_eq!(
            (
                s[0].name.as_str(),
                s[0].status.as_str(),
                s[0].detail.as_str()
            ),
            ("db", "Opaque", "password, user")
        );
        assert_eq!(KubeSection::of_kind("Ingress"), KubeSection::Network);
        assert_eq!(KubeSection::parse("crds"), Some(KubeSection::Crds));
        assert!(resource_name("Pod;x").is_err());
    }

    #[test]
    fn secrets_masked_in_yaml_and_describe() {
        let secret = json!({"kind": "Secret", "metadata": {"name": "db", "annotations": {
            "kubectl.kubernetes.io/last-applied-configuration": "{\"data\":{\"password\":\"c2VjcmV0\"}}"}},
            "data": {"password": "c2VjcmV0"}, "stringData": {"token": "t"}});
        let y = crate::yaml::to_yaml(&mask_object(&secret));
        assert!(!y.contains("c2VjcmV0") && !y.contains("token: t"), "{y}");
        assert!(y.contains("password: ••••••"), "{y}");
        let pod = json!({"kind": "Pod", "spec": {"containers": [{"name": "app", "env": [
            {"name": "DB_PASSWORD", "value": "test-only-not-a-secret"}, {"name": "MODE", "value": "dev"},
            {"name": "DSN", "value": "postgres://app:pw@db/app"}]}]}});
        let y = crate::yaml::to_yaml(&mask_object(&pod));
        assert!(
            !y.contains("test-only-not-a-secret")
                && !y.contains(":pw@")
                && y.contains("value: dev"),
            "{y}"
        );
        let applied = json!({"kind": "Pod", "metadata": {"annotations": {
            "kubectl.kubernetes.io/last-applied-configuration":
                "{\"spec\":{\"containers\":[{\"env\":[{\"name\":\"API_TOKEN\",\"value\":\"test-only-not-a-secret\"}]}]}}"}}});
        let y = crate::yaml::to_yaml(&mask_object(&applied));
        assert!(
            !y.contains("test-only-not-a-secret") && y.contains("API_TOKEN"),
            "{y}"
        );
        let d = mask_describe(
            "Name: web\n    Environment:\n      DB_PASSWORD:  test-only-not-a-secret\n      MODE:         dev\nData\n====\npassword:  8 bytes",
        );
        assert!(
            !d.contains("test-only-not-a-secret") && d.contains("MODE:         dev"),
            "{d}"
        );
        assert!(d.contains("password:  8 bytes"), "{d}");
    }

    #[test]
    fn debug_command_lines() {
        let k = Kubectl {
            program: "kubectl".into(),
        };
        let a = k
            .debug_args("dev", "shop", "web-7d9", "nginx", DEBUG_IMAGE, None)
            .unwrap();
        assert_eq!(
            a.join(" "),
            "debug -it web-7d9 --image=busybox:1.36.1 --target=nginx --profile=general --context dev --namespace shop -- sh"
        );
        let cmd = vec!["ps".to_owned()];
        let a = k
            .debug_args(
                "dev",
                "shop",
                "web-7d9",
                "nginx",
                DEBUG_IMAGE,
                Some(("dbg-1", &cmd)),
            )
            .unwrap();
        assert!(
            a.join(" ")
                .contains("--container=dbg-1 --context dev --namespace shop -- ps")
        );
        assert!(
            k.debug_args("dev", "shop", "-x", "nginx", DEBUG_IMAGE, None)
                .is_err()
        );
        assert!(
            k.debug_args("dev", "shop", "p", "nginx", "a b", None)
                .is_err()
        );
    }
}
