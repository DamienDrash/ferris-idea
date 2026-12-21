//! Features in a plan (`SPEC-0371` v5 behaviours 33–37): each reference must name a registry and
//! a pinned `sha256` digest, and its registry path must be on the person's allow list, which lives
//! in their settings folder and never in the project. Nothing here contacts a registry.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::CONFIG_LIMIT;

/// Name of the allow list in the person's Ferris IDEA settings folder (behaviour 35).
pub const FEATURES_FILE: &str = "devcontainer-features.json";

/// Reason of a feature whose registry path is not on the allow list (behaviour 35).
pub const NOT_ALLOWED: &str =
    "the registry path is not on the person's allow list (devcontainer-features.json)";

/// One feature of the plan (behaviour 33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Feature {
    /// The key as written in the file.
    pub reference: String,
    /// Registry host, with its port if any.
    pub registry: String,
    /// Path in the registry, without tag and digest.
    pub repository: String,
    /// The pinned digest, `sha256:` and 64 hex digits.
    pub digest: String,
    /// Options as strings; a boolean becomes `true` or `false` (behaviour 34).
    pub options: BTreeMap<String, String>,
}

impl Feature {
    /// Whether `registry/repository` is an entry of `allowed` or lies below one, compared by
    /// whole path segments (behaviour 35).
    pub fn allowed_by(&self, allowed: &[String]) -> bool {
        let path = format!("{}/{}", self.registry, self.repository);
        allowed.iter().any(|a| {
            let a = a.trim_end_matches('/');
            !a.is_empty() && (path == a || path.starts_with(&format!("{a}/")))
        })
    }
}

/// Splits a reference into registry, repository and digest (behaviour 33), or names what is wrong.
pub fn parse_reference(reference: &str) -> Result<(String, String, String), &'static str> {
    if reference.starts_with('.') || reference.starts_with('/') || reference.contains("://") {
        return Err("only registry references are supported, not local folders or URLs");
    }
    let Some((name, digest)) = reference.split_once('@') else {
        return Err("needs a pinned digest (@sha256:…), a tag alone can change");
    };
    let hex = digest.strip_prefix("sha256:").unwrap_or_default();
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("the digest must be sha256: and 64 lowercase hex digits");
    }
    // A tag follows the last `:` after the last `/`; it is kept out, the digest decides.
    let slash = name.rfind('/').unwrap_or(0);
    let name = match name[slash..].rfind(':') {
        Some(i) => &name[..slash + i],
        None => name,
    };
    let Some((registry, repository)) = name.split_once('/') else {
        return Err("must name its registry, e.g. ghcr.io/org/feature");
    };
    let host = registry.split(':').next().unwrap_or_default();
    let host_ok = (host.contains('.') || host == "localhost")
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    let port_ok = registry
        .split_once(':')
        .is_none_or(|(_, p)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !host_ok || !port_ok {
        return Err("must name its registry, e.g. ghcr.io/org/feature");
    }
    let segment_ok = |s: &str| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            })
            && !s.starts_with('.')
    };
    if !repository.split('/').all(segment_ok) {
        return Err("the path must be lowercase letters, digits, '.', '_' and '-'");
    }
    Ok((
        registry.to_owned(),
        repository.to_owned(),
        digest.to_owned(),
    ))
}

/// Options of a feature (behaviour 34): an object of strings and booleans, or a string that sets
/// `version`. Errors name the option and why.
pub fn parse_options(value: &Value) -> Result<BTreeMap<String, String>, (String, &'static str)> {
    match value {
        Value::String(v) => Ok(BTreeMap::from([("version".to_owned(), v.clone())])),
        Value::Object(o) => o
            .iter()
            .map(|(k, v)| match v {
                Value::String(s) => Ok((k.clone(), s.clone())),
                Value::Bool(b) => Ok((k.clone(), b.to_string())),
                _ => Err((format!(".{k}"), "must be a string or a boolean")),
            })
            .collect(),
        _ => Err((String::new(), "must be an object of options or a string")),
    }
}

/// An allow-list entry as stored (v7 behaviour 35): a registry host, optionally with a path, such as
/// `ghcr.io/devcontainers/features`; a trailing `/` is dropped.
pub fn check_registry(entry: &str) -> Result<String, &'static str> {
    let entry = entry.trim().trim_end_matches('/');
    let probe = format!("{entry}/x@sha256:{}", "0".repeat(64));
    match parse_reference(&probe) {
        Ok(_) if !entry.contains('@') && !entry.contains("://") => Ok(entry.to_owned()),
        Ok(_) => Err("must be a registry host and path, e.g. ghcr.io/devcontainers/features"),
        Err(e) => Err(e),
    }
}

/// Stores the person's allow list in `file` (v7 behaviour 35, the person's window).
pub fn write_registries(file: &Path, registries: &[String]) -> Result<(), String> {
    super::write_private(file, &serde_json::json!({"registries": registries}))
}

/// The person's allow list in `file` (behaviour 35): `{"registries": ["ghcr.io/org/features"]}`.
/// A missing, too large or broken file and entries that are not strings allow nothing.
pub fn read_registries(file: &Path) -> Vec<String> {
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() <= CONFIG_LIMIT);
    small
        .then(|| std::fs::read(file).ok())
        .flatten()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.get("registries").and_then(Value::as_array).cloned())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const D: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn references() {
        let ok = |r: &str| parse_reference(r).unwrap();
        let (reg, repo, dig) = ok(&format!("ghcr.io/devcontainers/features/node:1@{D}"));
        assert_eq!(
            (reg.as_str(), repo.as_str(), dig.as_str()),
            ("ghcr.io", "devcontainers/features/node", D)
        );
        assert_eq!(ok(&format!("localhost:5000/f/x@{D}")).0, "localhost:5000");
        for bad in [
            "ghcr.io/devcontainers/features/node:1".to_owned(),
            format!("ghcr.io/x@sha256:{}", "0".repeat(63)),
            format!("ghcr.io/x@sha256:{}", "A".repeat(64)),
            format!("ghcr.io/x@sha512:{}", "0".repeat(64)),
            format!("devcontainers/features/node@{D}"),
            format!("node@{D}"),
            format!("./local@{D}"),
            format!("https://example.com/f.tgz@{D}"),
            format!("ghcr.io/Org/x@{D}"),
            format!("ghcr.io/org//x@{D}"),
            format!("ghcr.io:/x@{D}"),
        ] {
            assert!(parse_reference(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn options_and_allow_list() {
        let o = parse_options(&json!({"version": "20", "nvm": false})).unwrap();
        assert_eq!(o["version"], "20");
        assert_eq!(o["nvm"], "false");
        assert_eq!(parse_options(&json!("lts")).unwrap()["version"], "lts");
        assert_eq!(parse_options(&json!({"n": 1})).unwrap_err().0, ".n");
        assert!(parse_options(&json!(true)).is_err());

        let (registry, repository, digest) =
            parse_reference(&format!("ghcr.io/devcontainers/features/node@{D}")).unwrap();
        let f = Feature {
            reference: String::new(),
            registry,
            repository,
            digest,
            options: BTreeMap::new(),
        };
        let allow = |a: &[&str]| f.allowed_by(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(allow(&["ghcr.io/devcontainers/features"]));
        assert!(allow(&["ghcr.io/devcontainers/features/"]));
        assert!(allow(&["ghcr.io/devcontainers/features/node"]));
        assert!(!allow(&["ghcr.io/devcontainers/feat"]));
        assert!(!allow(&["ghcr.io/other"]));
        assert!(!allow(&["", "/"]));
        assert!(!allow(&[]));

        let dir =
            std::env::temp_dir().join(format!("ferris-idea-devc-allow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FEATURES_FILE);
        assert!(read_registries(&file).is_empty());
        std::fs::write(
            &file,
            r#"{"registries": ["ghcr.io/devcontainers/features", 3]}"#,
        )
        .unwrap();
        assert_eq!(read_registries(&file), ["ghcr.io/devcontainers/features"]);
        std::fs::write(&file, "{broken").unwrap();
        assert!(read_registries(&file).is_empty());
        let list = vec![
            "ghcr.io/devcontainers/features".to_owned(),
            "localhost:5000".to_owned(),
        ];
        write_registries(&file, &list).unwrap();
        assert_eq!(read_registries(&file), list);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(check_registry(" ghcr.io/org/ ").unwrap(), "ghcr.io/org");
        assert_eq!(check_registry("ghcr.io").unwrap(), "ghcr.io");
        for bad in [
            "",
            "org/features",
            "ghcr.io/Org",
            "https://ghcr.io/x",
            "ghcr.io/x@sha256:1",
        ] {
            assert!(check_registry(bad).is_err(), "{bad}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
