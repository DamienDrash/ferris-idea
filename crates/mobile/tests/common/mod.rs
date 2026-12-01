//! The host and the phone of the mobile core's tests: a real listener over loopback, real TCP, real
//! hybrid Noise, a real session backend. Only the keychain is replaced by a map.
#![allow(dead_code)]

use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ferris_idea_mobile::{MobileCore, SecretVault, VaultError};
use ferris_idea_pairing::{Console, Limits, ListenOptions, Running, Side, Store, Timing, listen};
use ferris_idea_session::{Backend, BackendConfig, Right};

#[derive(Default)]
pub struct MapVault {
    pub values: Mutex<HashMap<String, Vec<u8>>>,
    pub refuse: Mutex<bool>,
}

impl MapVault {
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.values.lock().unwrap().get(name).cloned()
    }
}

impl SecretVault for MapVault {
    fn load(&self, name: String) -> Result<Option<Vec<u8>>, VaultError> {
        if *self.refuse.lock().unwrap() {
            return Err(VaultError::Failed {
                reason: "OSStatus -25308".to_owned(),
            });
        }
        Ok(self.get(&name))
    }

    fn save(&self, name: String, value: Vec<u8>) -> Result<(), VaultError> {
        self.values.lock().unwrap().insert(name, value);
        Ok(())
    }

    fn delete(&self, name: String) -> Result<(), VaultError> {
        self.values.lock().unwrap().remove(&name);
        Ok(())
    }
}

pub struct TestConsole {
    pub confirm: bool,
    pub grant: Vec<Right>,
    pub lines: Mutex<Vec<String>>,
}

impl Console for TestConsole {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, digits: &str) -> bool {
        self.show(&format!("digits {digits}"));
        self.confirm
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        self.grant.clone()
    }
}

pub struct Host {
    pub dir: tempfile::TempDir,
    pub project: PathBuf,
    pub console: Arc<TestConsole>,
    pub running: Running,
    pub backend: Backend,
}

impl Host {
    pub fn address(&self) -> String {
        self.running.addr.to_string()
    }

    pub fn folder(&self) -> String {
        self.project.display().to_string()
    }

    pub fn line_after(&self, marker: &str) -> Option<String> {
        let lines = self.console.lines.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(marker))?;
        let tail = line.rsplit(marker).next()?;
        Some(tail.split_whitespace().next()?.to_owned())
    }

    pub fn code(&self) -> String {
        self.line_after(" code ").unwrap()
    }

    pub fn link(&self) -> String {
        self.line_after("Pairing link: ").unwrap()
    }

    /// A file of the project on the host.
    pub fn file(&self, path: &str) -> String {
        std::fs::read_to_string(self.project.join(path)).unwrap()
    }

    /// Ends every device session on the host, as its reattach time would.
    pub fn end_device_sessions(&self) {
        self.backend.end_sessions_why("device:", "test");
    }
}

/// What a test host grants and binds.
pub struct HostSetup {
    pub confirm: bool,
    pub qr: bool,
    pub grant: Vec<Right>,
    pub bind: Box<dyn FnOnce(&Backend)>,
}

impl Default for HostSetup {
    fn default() -> Self {
        Self {
            confirm: true,
            qr: false,
            grant: vec![Right::View],
            bind: Box::new(|_| {}),
        }
    }
}

pub fn start_host(confirm: bool, qr: bool) -> Host {
    start_host_with(HostSetup {
        confirm,
        qr,
        ..HostSetup::default()
    })
}

pub fn start_host_with(setup: HostSetup) -> Host {
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = dir.path().canonicalize().unwrap();
    let project = root.join("project");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("README.md"), "# hello from the host\n").unwrap();
    std::fs::write(project.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(project.join("blob.bin"), [0xff, 0xfe, 0x00, 0x80]).unwrap();
    let big = vec![b'x'; 700 << 10];
    std::fs::write(project.join("big.txt"), &big).unwrap();
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    serve(dir, state, project, setup)
}

pub fn serve(dir: tempfile::TempDir, state: PathBuf, project: PathBuf, setup: HostSetup) -> Host {
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project.clone()),
        peer: "listener".into(),
        ..BackendConfig::default()
    });
    (setup.bind)(&backend);
    let console = Arc::new(TestConsole {
        confirm: setup.confirm,
        grant: setup.grant,
        lines: Mutex::new(Vec::new()),
    });
    let running = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            qr: setup.qr,
            new_device: false,
            timing: Timing::default(),
            limits: Limits::default(),
        },
        store,
        backend.clone(),
        console.clone(),
    )
    .unwrap();
    Host {
        dir,
        project,
        console,
        running,
        backend,
    }
}

pub fn core() -> (Arc<MapVault>, Arc<MobileCore>) {
    let vault = Arc::new(MapVault::default());
    let core = MobileCore::new(vault.clone(), "test phone".to_owned());
    (vault, core)
}

pub fn pair(core: &Arc<MobileCore>, host: &Host) -> String {
    let p = core
        .clone()
        .begin_pairing(host.address(), host.code())
        .unwrap();
    assert_eq!(p.digits().len(), 6);
    let confirmed = p.confirm().unwrap();
    let shown = host.line_after("digits ").unwrap();
    assert_eq!(shown, p.digits(), "both sides show the same digits");
    assert_eq!(confirmed, p.host_fingerprint());
    confirmed
}
