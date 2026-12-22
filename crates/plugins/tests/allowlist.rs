//! SPEC-0387 AK-11 and AK-12: plugins only from a pinned allowlist, and quarantine.

use std::fs;
use std::path::Path;

use ferris_idea_plugins::{
    ALLOWLIST, Place, PluginPolicy, QUARANTINE, install, load_dir, load_dir_with, quarantined,
    release,
};

/// A plugin module named `Upper` with `version`, its manifest at offset 16.
fn module(version: &str) -> Vec<u8> {
    let manifest = format!(
        r#"{{"name":"Upper","version":"{version}","actions":[{{"id":"upper","title":"Upper Case"}}]}}"#
    );
    let escaped = manifest.replace('"', "\\\"");
    let wat = format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 16) "{escaped}")
  (func (export "ferris_idea_alloc") (param i32) (result i32) (i32.const 4096))
  (func (export "ferris_idea_manifest") (result i64)
    (i64.or (i64.shl (i64.const 16) (i64.const 32)) (i64.const {len})))
  (func (export "ferris_idea_run") (param i32 i32 i32 i32) (result i64) (i64.const -1)))"#,
        len = manifest.len()
    );
    wat::parse_str(wat).unwrap()
}

/// The same module with a custom section added: the same manifest, another hash.
fn tampered(bytes: &[u8]) -> Vec<u8> {
    let mut b = bytes.to_vec();
    b.extend([0, 4, 3, b'x', b'y', b'z']);
    b
}

/// A fresh folder of its own for one test.
struct Tmp(std::path::PathBuf);

impl Tmp {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-allowlist-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha(bytes: &[u8]) -> String {
    ferris_idea_core::sha256_hex(bytes)
}

fn pins(settings: &Path, entries: &[(&str, &str, &str)]) {
    let list: Vec<serde_json::Value> = entries
        .iter()
        .map(|(n, v, h)| serde_json::json!({"name": n, "version": v, "sha256": h}))
        .collect();
    fs::write(settings.join(ALLOWLIST), serde_json::to_vec(&list).unwrap()).unwrap();
}

fn source(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = dir.join(name);
    fs::write(&p, bytes).unwrap();
    p
}

/// SPEC-0387 AK-11.
#[test]
fn with_an_allowlist_only_pinned_plugins_install_and_load() {
    let tmp = Tmp::new("install");
    let settings = tmp.path().join("settings");
    let plugins = settings.join("plugins");
    let downloads = tmp.path().join("downloads");
    fs::create_dir_all(&plugins).unwrap();
    fs::create_dir_all(&downloads).unwrap();
    let v1 = module("1.0");
    let v2 = module("1.1");

    // Without the file the desktop installs as before.
    install(&plugins, &source(&downloads, "upper.wasm", &v2)).unwrap();
    assert_eq!(load_dir(&plugins).0.len(), 1);
    fs::remove_file(plugins.join("upper.wasm")).unwrap();

    pins(&settings, &[("Upper", "1.0", &sha(&v1))]);
    assert!(matches!(
        PluginPolicy::for_plugins_dir(&plugins, Place::Desktop).unwrap(),
        PluginPolicy::Allowlist(p) if p.len() == 1
    ));
    let m = install(&plugins, &source(&downloads, "upper.wasm", &v1)).unwrap();
    assert_eq!(m.version, "1.0");
    let err = install(&plugins, &source(&downloads, "upper2.wasm", &v2)).unwrap_err();
    assert!(
        err.to_string()
            .contains("quarantined: Upper 1.1 is not in the plugin allowlist"),
        "{err}"
    );
    assert!(!plugins.join("upper2.wasm").exists());
    let (loaded, problems) = load_dir(&plugins);
    assert_eq!(loaded.len(), 1, "{problems:?}");
    assert_eq!(loaded[0].manifest.version, "1.0");

    // A version range is no pin; an allowlist that others can change is refused and loads none.
    pins(&settings, &[("Upper", "^1.0", &sha(&v1))]);
    assert!(PluginPolicy::for_plugins_dir(&plugins, Place::Desktop).is_err());
    pins(&settings, &[("Upper", "1.0", &sha(&v1))]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = settings.join(ALLOWLIST);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o666)).unwrap();
        let (loaded, problems) = load_dir(&plugins);
        assert!(loaded.is_empty());
        assert!(
            problems[0].contains("group or others can change it"),
            "{problems:?}"
        );
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    }

    // On a server, no file allows no plugin.
    let server = PluginPolicy::read(&tmp.path().join("missing.json"), Place::Server).unwrap();
    assert_eq!(server, PluginPolicy::Allowlist(Vec::new()));
    let (loaded, problems) = load_dir_with(&plugins, &server);
    assert!(loaded.is_empty());
    assert!(problems[0].contains("quarantined"), "{problems:?}");
}

/// SPEC-0387 AK-12.
#[test]
fn unpinned_and_changed_plugins_wait_in_quarantine() {
    let tmp = Tmp::new("quarantine");
    let settings = tmp.path().join("settings");
    let plugins = settings.join("plugins");
    let downloads = tmp.path().join("downloads");
    fs::create_dir_all(&plugins).unwrap();
    fs::create_dir_all(&downloads).unwrap();
    let v1 = module("1.0");
    pins(&settings, &[("Upper", "1.0", &sha(&v1))]);
    install(&plugins, &source(&downloads, "upper.wasm", &v1)).unwrap();

    // Changed on disk since it was pinned: moved to quarantine on the next load, not run.
    let changed = tampered(&v1);
    fs::write(plugins.join("upper.wasm"), &changed).unwrap();
    let (loaded, problems) = load_dir(&plugins);
    assert!(loaded.is_empty());
    assert!(
        problems[0].contains("differs from its pinned SHA-256"),
        "{problems:?}"
    );
    assert!(!plugins.join("upper.wasm").exists());
    let q = quarantined(&plugins);
    assert_eq!(q.len(), 1);
    assert_eq!(
        (
            q[0].file.as_str(),
            q[0].name.as_str(),
            q[0].version.as_str()
        ),
        ("upper.wasm", "Upper", "1.0")
    );
    assert_eq!(q[0].sha256, sha(&changed));
    assert!(q[0].reason.contains("differs"), "{q:?}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&plugins.join(QUARANTINE)), 0o700);
        assert_eq!(mode(&plugins.join(QUARANTINE).join("upper.wasm")), 0o600);
        assert_eq!(
            mode(&plugins.join(QUARANTINE).join("upper.wasm.json")),
            0o600
        );
    }

    // Release needs a pin for exactly these bytes.
    let policy = PluginPolicy::for_plugins_dir(&plugins, Place::Desktop).unwrap();
    assert!(release(&plugins, "upper.wasm", &policy).is_err());
    assert!(release(&plugins, "../upper.wasm", &policy).is_err());
    pins(&settings, &[("Upper", "1.0", &sha(&changed))]);
    let policy = PluginPolicy::for_plugins_dir(&plugins, Place::Desktop).unwrap();
    assert_eq!(
        release(&plugins, "upper.wasm", &policy).unwrap().version,
        "1.0"
    );
    assert!(quarantined(&plugins).is_empty());
    assert_eq!(load_dir(&plugins).0.len(), 1);
}
