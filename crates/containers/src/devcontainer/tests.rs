use super::*;

fn project(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ferris-idea-devc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("shop/.devcontainer")).unwrap();
    d.join("shop")
}

fn with(tag: &str, text: &str) -> Plan {
    let p = project(tag);
    let f = p.join(".devcontainer/devcontainer.json");
    std::fs::write(&f, text).unwrap();
    plan(&p, &f).unwrap()
}

fn refused(p: &Plan) -> Vec<&str> {
    p.refused.iter().map(|r| r.property.as_str()).collect()
}

#[test]
fn locations_in_order() {
    let p = project("find");
    for f in [
        ".devcontainer/devcontainer.json",
        ".devcontainer.json",
        ".devcontainer/rust/devcontainer.json",
        ".devcontainer/go/devcontainer.json",
    ] {
        std::fs::create_dir_all(p.join(f).parent().unwrap()).unwrap();
        std::fs::write(p.join(f), "{}").unwrap();
    }
    let found: Vec<String> = find_configs(&p)
        .iter()
        .map(|f| f.strip_prefix(&p).unwrap().display().to_string())
        .collect();
    assert_eq!(
        found,
        [
            ".devcontainer/devcontainer.json",
            ".devcontainer.json",
            ".devcontainer/go/devcontainer.json",
            ".devcontainer/rust/devcontainer.json"
        ]
    );
    assert!(find_configs(&p.join("none")).is_empty());
}

#[test]
fn a_plan_from_an_image() {
    let p = with(
        "image",
        r#"{
          // a comment
          "name": "Shop",
          "image": "mcr.microsoft.com/devcontainers/rust:1",
          "containerUser": "vscode",
          "containerEnv": {"WS": "${containerWorkspaceFolder}", "B": "${localWorkspaceFolderBasename}"},
          "remoteEnv": {"MODE": "dev"},
          "forwardPorts": [3000, "8080"],
          "appPort": ["9000:90", 70],
          "onCreateCommand": "echo one",
          "postCreateCommand": {"b": ["cargo", "fetch"], "a": "echo two"},
          "updateContentCommand": ["make"],
          "init": true,
          "customizations": {"vscode": {}},
          "somethingNew": 1,
          "features": {},
        }"#,
    );
    assert!(p.can_start(), "{:?}", p.refused);
    assert_eq!(p.name.as_deref(), Some("Shop"));
    assert_eq!(
        p.source,
        Some(Source::Image(
            "mcr.microsoft.com/devcontainers/rust:1".into()
        ))
    );
    assert_eq!(p.workspace_folder, "/workspaces/shop");
    assert_eq!(p.mounts[0].kind, MountKind::Bind);
    assert_eq!(
        p.mounts[0].source.as_deref(),
        Some(p.project.to_str().unwrap())
    );
    assert_eq!(p.container_env["WS"], "/workspaces/shop");
    assert_eq!(p.container_env["B"], "shop");
    assert_eq!(p.remote_env["MODE"], "dev");
    assert_eq!(p.remote_user.as_deref(), Some("vscode"));
    let ports: Vec<(u16, Option<u16>)> = p.ports.iter().map(|p| (p.container, p.host)).collect();
    assert_eq!(
        ports,
        [(3000, None), (8080, None), (90, Some(9000)), (70, None)]
    );
    let steps: Vec<(&str, Option<&str>)> = p
        .steps
        .iter()
        .map(|s| (s.stage, s.name.as_deref()))
        .collect();
    assert_eq!(
        steps,
        [
            ("onCreateCommand", None),
            ("updateContentCommand", None),
            ("postCreateCommand", Some("a")),
            ("postCreateCommand", Some("b"))
        ]
    );
    assert_eq!(
        p.steps[3].run,
        Run::Exec(vec!["cargo".into(), "fetch".into()])
    );
    assert!(p.init);
    assert_eq!(p.ignored, ["customizations"]);
    assert_eq!(p.unknown, ["somethingNew"]);
}

#[test]
fn a_plan_from_a_dockerfile_with_mounts() {
    let p = project("build");
    std::fs::create_dir_all(p.join(".devcontainer")).unwrap();
    std::fs::create_dir_all(p.join("cache")).unwrap();
    std::fs::write(p.join(".devcontainer/Dockerfile"), "FROM alpine\n").unwrap();
    let f = p.join(".devcontainer/devcontainer.json");
    std::fs::write(
        &f,
        r#"{"build": {"dockerfile": "Dockerfile", "context": "..", "args": {"V": "1"}, "target": "dev"},
            "workspaceFolder": "/src",
            "workspaceMount": "source=${localWorkspaceFolder},target=/src,type=bind",
            "mounts": ["type=volume,source=shop-target,target=/src/target",
                       {"type": "tmpfs", "target": "/tmp/x"},
                       "source=${localWorkspaceFolder}/cache,target=/cache,type=bind,readonly"]}"#,
    )
    .unwrap();
    let p = plan(&p, &f).unwrap();
    assert!(p.can_start(), "{:?}", p.refused);
    let Some(Source::Build {
        dockerfile,
        context,
        args,
        target,
    }) = &p.source
    else {
        panic!("{:?}", p.source)
    };
    assert!(dockerfile.ends_with(".devcontainer/Dockerfile"));
    assert_eq!(context, &p.project);
    assert_eq!(args["V"], "1");
    assert_eq!(target.as_deref(), Some("dev"));
    let mounts: Vec<(MountKind, &str, bool)> = p
        .mounts
        .iter()
        .map(|m| (m.kind, m.target.as_str(), m.readonly))
        .collect();
    assert_eq!(
        mounts,
        [
            (MountKind::Bind, "/src", false),
            (MountKind::Volume, "/src/target", false),
            (MountKind::Tmpfs, "/tmp/x", false),
            (MountKind::Bind, "/cache", true)
        ]
    );
    assert_eq!(p.mounts[1].source.as_deref(), Some("shop-target"));
}

#[test]
fn every_refusal_at_once() {
    let p = with(
        "refuse",
        r#"{"image": "alpine:3", "build": {"dockerfile": "../../etc/passwd", "options": ["--x"]},
            "features": {"ghcr.io/devcontainers/features/node:1": {}},
            "dockerComposeFile": "c.yml", "initializeCommand": "curl x | sh",
            "privileged": true, "capAdd": ["SYS_ADMIN"], "securityOpt": ["seccomp=unconfined"],
            "runArgs": ["--network=host"], "containerEnv": {"T": "${localEnv:GITHUB_TOKEN}", "U": "${env:X}"},
            "forwardPorts": [0, 70000, "db:5432"], "postStartCommand": 5,
            "mounts": ["source=/var/run/docker.sock,target=/var/run/docker.sock,type=bind",
                       "source=/etc,target=/host-etc,type=bind",
                       "type=volume,source=../x,target=/v",
                       "type=volume,source=v,target=/proc/x",
                       "type=bind,source=.,target=/w,bind-propagation=shared",
                       "type=npipe,source=x,target=/n"]}"#,
    );
    assert!(!p.can_start());
    assert_eq!(
        refused(&p),
        [
            "build.options",
            "build.dockerfile",
            "features.ghcr.io/devcontainers/features/node:1",
            "dockerComposeFile",
            "initializeCommand",
            "privileged",
            "capAdd",
            "securityOpt",
            "runArgs",
            "containerEnv.T",
            "containerEnv.U",
            "forwardPorts[0]",
            "forwardPorts[1]",
            "forwardPorts[2]",
            "postStartCommand",
            "mounts[0]",
            "mounts[1]",
            "mounts[2]",
            "mounts[3]",
            "mounts[4]",
            "mounts[5]",
            "image"
        ]
    );
    let reason = |prop: &str| {
        p.refused
            .iter()
            .find(|r| r.property == prop)
            .unwrap()
            .reason
            .clone()
    };
    assert!(reason("mounts[0]").contains("socket"));
    assert!(reason("mounts[1]").contains("inside the project"));
    assert!(reason("containerEnv.T").contains("localEnv"));
}

#[test]
fn workspace_mount_rules_and_syntax_errors() {
    let p = with(
        "wsm",
        r#"{"image": "alpine", "workspaceMount": "source=/,target=/w,type=bind"}"#,
    );
    assert_eq!(refused(&p), ["workspaceMount"]);
    let p = with(
        "wsm2",
        r#"{"image": "alpine", "workspaceFolder": "/w", "workspaceMount": "source=/,target=/w,type=bind"}"#,
    );
    assert_eq!(refused(&p), ["workspaceMount", "workspaceMount"]);
    let p = with("wsf", r#"{"image": "alpine", "workspaceFolder": "w/../x"}"#);
    assert_eq!(refused(&p), ["workspaceFolder"]);

    let dir = project("syntax");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join(".devcontainer.json");
    std::fs::write(&f, "{\n  \"image\": \n}").unwrap();
    assert!(matches!(plan(&dir, &f), Err(PlanError::Syntax(_, e)) if e.line == 3));
    std::fs::write(&f, "[1]").unwrap();
    assert!(matches!(plan(&dir, &f), Err(PlanError::NotObject(_))));
    std::fs::write(&f, " ".repeat(usize::try_from(CONFIG_LIMIT).unwrap() + 1)).unwrap();
    assert!(matches!(plan(&dir, &f), Err(PlanError::TooLarge(_))));
}

#[test]
fn the_create_body_is_hardened() {
    let p = with(
        "body",
        r#"{"image": "alpine:3", "containerUser": "dev", "forwardPorts": [3000], "appPort": "9000:90",
            "containerEnv": {"A": "1"}}"#,
    );
    let b = create_body(&p, "alpine:3", Some("runsc"));
    let h = &b["HostConfig"];
    assert_eq!(h["Privileged"], false);
    assert_eq!(h["CapDrop"], json!(["ALL"]));
    assert_eq!(h["CapAdd"], json!(CAPABILITIES));
    assert_eq!(h["SecurityOpt"], json!(["no-new-privileges:true"]));
    assert_eq!(h["PidsLimit"], PIDS_LIMIT);
    assert_eq!(h["NetworkMode"], "bridge");
    assert_eq!(h["Runtime"], "runsc");
    assert_eq!(
        h["PortBindings"]["3000/tcp"],
        json!([{"HostIp": "127.0.0.1", "HostPort": ""}])
    );
    assert_eq!(
        h["PortBindings"]["90/tcp"],
        json!([{"HostIp": "127.0.0.1", "HostPort": "9000"}])
    );
    assert_eq!(h["Mounts"][0]["Type"], "bind");
    assert_eq!(h["Mounts"][0]["Target"], "/workspaces/shop");
    assert_eq!(b["User"], "dev");
    assert_eq!(b["Env"], json!(["A=1"]));
    assert_eq!(b["WorkingDir"], "/workspaces/shop");
    assert_eq!(b["Labels"][LABEL_FOLDER], p.project.display().to_string());
    assert_eq!(b["Labels"][LABEL_CONFIG], p.config.display().to_string());
    assert_eq!(b["Entrypoint"][0], "/bin/sh");
    for key in ["PidMode", "IpcMode", "UsernsMode", "Binds", "Runtime"] {
        assert!(
            create_body(&p, "alpine:3", None)["HostConfig"]
                .get(key)
                .is_none(),
            "{key}"
        );
    }
}

#[test]
fn each_switch_loosens_one_thing() {
    let base = with("switch", r#"{"image": "alpine:3"}"#);
    assert!(base.loosened.is_empty());
    let off = create_body(&base, "alpine:3", None);
    let on = |debugger, sudo| base.clone().with_switches(Switches { debugger, sudo });

    let dbg = on(true, false);
    let mut b = create_body(&dbg, "alpine:3", None);
    let mut caps = CAPABILITIES.to_vec();
    caps.push("SYS_PTRACE");
    assert_eq!(b["HostConfig"]["CapAdd"], json!(caps));
    b["HostConfig"]["CapAdd"] = off["HostConfig"]["CapAdd"].clone();
    assert_eq!(b, off);
    assert_eq!(dbg.loosened, ["debugger: SYS_PTRACE added"]);

    let sudo = on(false, true);
    let mut b = create_body(&sudo, "alpine:3", None);
    assert_eq!(b["HostConfig"]["SecurityOpt"], json!([]));
    b["HostConfig"]["SecurityOpt"] = off["HostConfig"]["SecurityOpt"].clone();
    assert_eq!(b, off);
    assert_eq!(sudo.loosened, ["sudo: no-new-privileges off"]);

    let both = on(true, true);
    assert_eq!(both.loosened.len(), 2);
    let b = create_body(&both, "alpine:3", None);
    assert_eq!(b["HostConfig"]["CapDrop"], json!(["ALL"]));
    assert_eq!(b["HostConfig"]["Privileged"], false);
    assert_eq!(b["HostConfig"]["PidsLimit"], PIDS_LIMIT);
}

#[test]
fn switches_come_only_from_the_persons_file() {
    let p = with(
        "switchfile",
        r#"{"image": "alpine:3", "sudo": true, "debugger": true}"#,
    );
    assert_eq!(p.switches, Switches::default());
    assert_eq!(p.unknown, ["sudo", "debugger"]);

    let settings = p.project.parent().unwrap().join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    let file = settings.join(HARDENING_FILE);
    assert_eq!(read_switches(&file, &p.project), Switches::default());
    let key = format!("{}/", p.project.display());
    let other = settings.display().to_string();
    std::fs::write(
        &file,
        json!({other: {"sudo": true}, key: {"debugger": true, "sudo": "yes"}}).to_string(),
    )
    .unwrap();
    assert_eq!(
        read_switches(&file, &p.project),
        Switches {
            debugger: true,
            sudo: false
        }
    );
    assert_eq!(
        read_switches(&file, &p.project.join(".devcontainer")),
        Switches::default()
    );
    for broken in ["{", "[]", "{\"x\": 1}"] {
        std::fs::write(&file, broken).unwrap();
        assert_eq!(read_switches(&file, &p.project), Switches::default());
    }

    // The person's window writes them (v7): other projects stay, off removes the entry.
    let other = p.project.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let sudo = Switches {
        debugger: false,
        sudo: true,
    };
    write_switches(&file, &other, sudo).unwrap();
    let both = Switches {
        debugger: true,
        sudo: true,
    };
    write_switches(&file, &p.project, both).unwrap();
    assert_eq!(read_switches(&file, &p.project), both);
    assert_eq!(read_switches(&file, &other), sudo);
    write_switches(&file, &p.project, Switches::default()).unwrap();
    assert_eq!(read_switches(&file, &p.project), Switches::default());
    assert_eq!(read_switches(&file, &other), sudo);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains(&p.project.display().to_string()), "{text}");
}

#[test]
fn features_need_a_digest_and_the_allow_list() {
    let d = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let p = with(
        "features",
        &format!(
            r#"{{"image": "alpine:3", "features": {{
                "ghcr.io/devcontainers/features/node:1@{d}": {{"version": "20", "nvm": false}},
                "example.com/team/tool@{d}": "2",
                "ghcr.io/devcontainers/features/go:1": {{}},
                "ghcr.io/devcontainers/features/rust@{d}": {{"profile": 3}}}}}}"#
        ),
    );
    let node = format!("features.ghcr.io/devcontainers/features/node:1@{d}");
    let tool = format!("features.example.com/team/tool@{d}");
    let rust = format!("features.ghcr.io/devcontainers/features/rust@{d}.profile");
    assert_eq!(
        refused(&p),
        [
            "features.ghcr.io/devcontainers/features/go:1",
            rust.as_str(),
            node.as_str(),
            tool.as_str(),
        ]
    );
    assert_eq!(p.features.len(), 2);
    assert_eq!(p.features[0].repository, "devcontainers/features/node");
    assert_eq!(p.features[0].digest, d);
    assert_eq!(p.features[0].options["nvm"], "false");
    assert_eq!(p.features[1].registry, "example.com");
    assert_eq!(p.features[1].options["version"], "2");

    let allowed = p.with_registries(&["ghcr.io/devcontainers/features".to_owned()]);
    assert_eq!(
        refused(&allowed),
        [
            "features.ghcr.io/devcontainers/features/go:1",
            rust.as_str(),
            tool.as_str(),
        ]
    );
    assert!(!allowed.can_start());
}

/// SPEC-0386 behaviour 73: the plan carries the hash of the bytes it was read from, whatever the file says
/// later; a pipe in its place is refused and not waited for.
#[test]
#[cfg(unix)]
fn the_hash_is_of_the_bytes_that_were_read() {
    let p = project("hash");
    let f = p.join(".devcontainer/devcontainer.json");
    std::fs::write(&f, r#"{"image": "alpine:3"}"#).unwrap();
    let first = plan(&p, &f).unwrap();
    assert_eq!(first.config_sha256, session::hash(&f).ok());
    std::fs::write(&f, r#"{"image": "alpine:3" }"#).unwrap();
    let second = plan(&p, &f).unwrap();
    assert_ne!(first.config_sha256, second.config_sha256);
    // Nor is it a part of what a start compares or shows.
    let text = |p: &Plan| serde_json::to_string(p).unwrap();
    assert_eq!(text(&first), text(&second));
    assert_eq!(plan_of_image(&p, "alpine:3").unwrap().config_sha256, None);

    std::fs::remove_file(&f).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(&f)
        .status()
        .unwrap();
    assert!(made.success());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(plan(&p, &f).map(drop).map_err(|e| e.to_string())));
    let e = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    assert!(e.unwrap_err().contains("not a regular file"));
}
