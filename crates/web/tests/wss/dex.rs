//! A real identity provider for the tests: Dex in a throwaway container, with one throwaway user.
//! Used by the tests of `ferris-idea-web` and, by path, of `ferris-idea-serve`.

use std::path::Path;
use std::process::Command;

use serde_json::json;

/// The provider of a test, in a container that goes away with it.
pub struct Dex {
    name: String,
}

impl Dex {
    /// The official image, pinned by version and digest.
    const IMAGE: &str = "ghcr.io/dexidp/dex:v2.46.1@sha256:65b72ca0f4b0bf6d4ada84ec21da8851782563404ac7b8f926923d27ceced9ab";

    /// Serves `https://localhost:<port>/dex` with `(certificate, key)`; its one user signs in as
    /// `user` with `password`, and its one client is `ide` with `secret`.
    pub fn start(
        (cert, key): (&Path, &Path),
        port: u16,
        redirect: &str,
        password: &str,
        secret: &str,
    ) -> Self {
        let dex = Self {
            name: format!("ferris-idea-test-dex-{port}"),
        };
        let folder = tempfile::tempdir().unwrap();
        for (from, to) in [(cert, "cert.pem"), (key, "key.pem")] {
            std::fs::write(folder.path().join(to), std::fs::read(from).unwrap()).unwrap();
        }
        let config = json!({
            "issuer": format!("https://localhost:{port}/dex"),
            "storage": {"type": "memory"},
            "web": {"https": "0.0.0.0:5556", "tlsCert": "/etc/dex/cert.pem",
                "tlsKey": "/etc/dex/key.pem"},
            "oauth2": {"skipApprovalScreen": true},
            "connectors": [{"type": "mockPassword", "id": "mock", "name": "Mock",
                "config": {"username": "user", "password": password}}],
            "staticClients": [{"id": "ide", "name": "Ferris IDEA", "secret": secret,
                "redirectURIs": [redirect]}],
        });
        std::fs::write(folder.path().join("config.yaml"), config.to_string()).unwrap();
        let publish = format!("127.0.0.1:{port}:5556");
        // The files are copied, since the engine may run where this folder is not visible.
        let from = format!("{}/.", folder.path().display());
        let to = format!("{}:/etc/dex/", dex.name);
        let run = ["dex", "serve", "/etc/dex/config.yaml"];
        let create = [
            "create",
            "--name",
            &dex.name,
            "--publish",
            &publish,
            Self::IMAGE,
        ];
        dex.docker(&[&create[..], &run[..]].concat());
        dex.docker(&["cp", &from, &to]);
        dex.docker(&["start", &dex.name]);
        dex
    }

    fn docker(&self, args: &[&str]) {
        let out = Command::new("docker").args(args).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "docker {args:?}: {said}");
    }

    /// What it printed so far.
    pub fn log(&self) -> String {
        let out = Command::new("docker").args(["logs", &self.name]).output();
        let out = out.unwrap();
        String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned()
    }
}

impl Drop for Dex {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args(["rm", "--force", &self.name])
            .output();
    }
}
