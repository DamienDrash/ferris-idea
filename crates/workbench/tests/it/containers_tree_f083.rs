//! `SPEC-0119` v7 AK-19 and `SPEC-0242` v5 AK-11: the Containers window's tree, context menu,
//! networks, volumes, prune, pause, processes, files, Kubernetes sections, YAML, describe, saved
//! logs, debug containers, Compose scaling and jump to source — with real keys against the fake
//! Docker Engine on a real Unix socket, the fake `kubectl` and the fake Compose CLI (gaps G1–G6
//! of OBS-0029).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_containers::fake::{FakeEngine, compose_script, kubectl_script};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{ContainersView, MenuPlace, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;

fn window(root: &Path, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext) {
    // The engine's events and logs come from threads of their own; gpui 0.3.0 asks a test with such
    // threads to say so, and else records a stack trace at each of their messages.
    cx.executor().allow_parking();
    let settings = root.join(".test-settings");
    std::fs::create_dir_all(&settings).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

fn until(
    cx: &mut VisualTestContext,
    view: &Entity<ContainersView>,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&ContainersView) -> bool,
) {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(secs) {
        cx.run_until_parked();
        if view.read_with(cx, |v, _| done(v)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    let (rows, pane) = view.read_with(cx, |v, _| (v.texts(), v.pane_texts()));
    panic!("timed out: {what}\nrows: {rows:#?}\npane: {pane:#?}");
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    cx.run_until_parked();
}

fn go(cx: &mut VisualTestContext, view: &Entity<ContainersView>, part: &str) {
    cx.update(|window, cx| window.focus(&view.read(cx).focus(), cx));
    cx.run_until_parked();
    if view.read_with(cx, |v, _| v.pane_has_keys()) {
        view.update(cx, |v, cx| v.focus_pane(false, cx));
    }
    for _ in 0..200 {
        let (texts, selected) = view.read_with(cx, |v, _| (v.texts(), v.selected_text()));
        if selected.as_deref().is_some_and(|s| s.contains(part)) {
            return;
        }
        let want = texts
            .iter()
            .position(|t| t.contains(part))
            .unwrap_or_else(|| panic!("no row with {part:?}: {texts:#?}"));
        let at = selected
            .and_then(|s| texts.iter().position(|t| *t == s))
            .unwrap_or(0);
        keys(cx, if want > at { "down" } else { "up" });
    }
    let (texts, selected) = view.read_with(cx, |v, _| (v.texts(), v.selected_text()));
    panic!("the selection does not reach {part:?}: at {selected:?} in {texts:#?}");
}

fn status(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.status_message(cx))
        .unwrap_or_default()
}

fn has(v: &ContainersView, part: &str) -> bool {
    v.texts().iter().any(|t| t.contains(part))
}

fn pane_has(v: &ContainersView, part: &str) -> bool {
    v.pane_texts().iter().any(|t| t.contains(part))
}

#[gpui::test]
fn tree_menu_networks_volumes_files_kubernetes_and_scale_with_real_keys(cx: &mut TestAppContext) {
    let dir = PathBuf::from(format!("/tmp/idc-wtree-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    std::fs::write(
        dir.join("project/compose.yaml"),
        "name: shop\nservices:\n  web:\n    image: nginx:1.27\n  worker:\n    image: busybox\n",
    )
    .unwrap();
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = ferris_idea_containers::DockerHost::Unix(engine.socket.clone());
    let kubectl = ferris_idea_containers::Kubectl {
        program: kubectl_script(&dir).unwrap(),
    };
    let cli = ferris_idea_containers::compose::ComposeCli {
        program: compose_script(&dir).unwrap(),
        prefix: vec![],
    };
    let root = dir.join("project").canonicalize().unwrap();
    let (bench, cx) = window(&root, cx);
    bench.update(cx, |b, _| {
        b.set_container_sources(Some(host.clone()), Some(kubectl));
        b.set_container_engines(vec![ferris_idea_containers::Engine::from_host(
            "fake", host,
        )]);
        b.set_compose_sources(Some(root.clone()), Some(cli));
    });
    cx.update(|window, cx| bench.update(cx, |b, cx| b.toggle_containers(window, cx)));
    let view = bench
        .read_with(cx, |b, _| b.containers_view())
        .expect("the window opens");
    until(cx, &view, 10, "the lists and the first sections", |v| {
        has(v, "Networks (5)") && has(v, "Workloads (4)") && has(v, "◆ web")
    });

    // G3: the tree. Networks start folded; → unfolds, ← folds, Enter toggles.
    view.read_with(cx, |v, _| assert!(v.is_folded("docker:networks")));
    go(cx, &view, "Networks (");
    keys(cx, "right");
    until(cx, &view, 5, "network rows", |v| has(v, "network spare"));
    keys(cx, "left");
    until(cx, &view, 5, "networks folded", |v| {
        !has(v, "network spare")
    });
    keys(cx, "enter");
    until(cx, &view, 5, "networks unfolded by Enter", |v| {
        has(v, "network spare")
    });
    // A Kubernetes section is read when it is unfolded.
    go(cx, &view, "Configuration");
    keys(cx, "right");
    until(cx, &view, 10, "config map and secret", |v| {
        has(v, "ConfigMap web-config") && has(v, "Secret db")
    });
    view.read_with(cx, |v, _| {
        assert!(
            !v.texts().iter().any(|t| t.contains("dGVzdC1vbmx5")),
            "no secret value"
        )
    });

    // G1: Delete twice on an unused network removes it; on a used one it is refused at once.
    go(cx, &view, "network shop_default");
    keys(cx, "delete");
    assert!(status(&bench, cx).contains("containers attached: web"));
    view.read_with(cx, |v, _| assert!(v.confirming().is_none()));
    go(cx, &view, "network spare");
    keys(cx, "delete");
    view.read_with(cx, |v, _| {
        assert!(v.confirming().unwrap().contains("remove network spare"))
    });
    keys(cx, "delete");
    until(cx, &view, 10, "network spare removed", |v| {
        !has(v, "network spare")
    });
    // Prune of volumes: the header names the anonymous volume, the named ones stay.
    go(cx, &view, "Volumes (");
    keys(cx, "right");
    until(cx, &view, 5, "volume rows", |v| has(v, "volume keep"));
    keys(cx, "delete");
    view.read_with(cx, |v, _| {
        let c = v.confirming().unwrap().to_owned();
        assert!(
            c.starts_with("Prune 1 volumes: eeeeeeeeeeee (anonymous)"),
            "{c}"
        )
    });
    keys(cx, "delete");
    until(cx, &view, 10, "anonymous volume pruned", |v| {
        !has(v, "eeeeeeeeeeee") && has(v, "volume keep") && has(v, "volume web-data")
    });
    assert!(
        engine
            .seen()
            .iter()
            .any(|r| r.starts_with("DELETE /volumes/eeee"))
    );
    assert!(!engine.seen().iter().any(|r| r == "DELETE /volumes/keep"));

    // G3: the context menu of a container shows its keys; a menu item presses its key.
    go(cx, &view, "● web nginx");
    keys(cx, "shift-f10");
    let (place, items) = bench
        .read_with(cx, |b, _| b.context_menu_items())
        .expect("a context menu");
    assert_eq!(place, MenuPlace::Containers);
    assert!(items.contains(&("Pause (z)".to_owned(), true)), "{items:?}");
    assert!(
        items.contains(&("Start (s)".to_owned(), false)),
        "{items:?}"
    );
    cx.update(|window, cx| {
        bench.update(cx, |b, cx| {
            assert!(b.choose_context_item("Processes (t)", window, cx))
        })
    });
    until(cx, &view, 10, "processes as a table", |v| {
        pane_has(v, "UID   PID  CMD") && pane_has(v, "nginx: master process")
    });

    // G2: pause, then files with the keys of the pane.
    go(cx, &view, "● web nginx");
    keys(cx, "z");
    until(cx, &view, 10, "web paused", |_| {
        engine.seen().iter().any(|r| r.ends_with("/pause"))
    });
    keys(cx, "z");
    go(cx, &view, "web nginx");
    keys(cx, "b");
    until(cx, &view, 10, "the root folder", |v| {
        pane_has(v, "etc/") && v.pane_has_keys()
    });
    keys(cx, "down down enter");
    until(cx, &view, 10, "/etc", |v| {
        pane_has(v, "hosts") && pane_has(v, "nginx/")
    });
    keys(cx, "down down enter");
    until(cx, &view, 10, "the file", |v| {
        pane_has(v, "127.0.0.1 localhost")
    });

    // G6: YAML and describe, masked.
    go(cx, &view, "Pod web-7d9");
    keys(cx, "y");
    until(cx, &view, 10, "YAML", |v| pane_has(v, "kind: Pod"));
    view.read_with(cx, |v, _| {
        assert!(!v.pane_texts().join("\n").contains("test-only-not-a-secret"));
        assert!(pane_has(v, "value: ••••••"));
    });
    go(cx, &view, "Pod web-7d9");
    keys(cx, "k");
    until(cx, &view, 10, "describe", |v| pane_has(v, "MODE:"));
    view.read_with(cx, |v, _| {
        assert!(!v.pane_texts().join("\n").contains("test-only-not-a-secret"))
    });
    // Saving a log: Enter shows the container's logs, ⌘S in the pane writes them (0600).
    go(cx, &view, "● web nginx");
    keys(cx, "enter");
    until(cx, &view, 10, "logs", |v| pane_has(v, "GET / 200"));
    keys(cx, "tab cmd-s");
    let path = root.join("web.log");
    view.read_with(cx, |v, _| {
        assert_eq!(v.field_text().as_deref(), Some(path.to_str().unwrap()))
    });
    keys(cx, "enter");
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        saved.contains("GET / 200") && saved.contains("warn: slow"),
        "{saved}"
    );
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(status(&bench, cx).contains("Log saved to"));

    // G4: scaling down asks with the containers that go; Enter twice runs the CLI.
    go(cx, &view, "◆ web");
    keys(cx, "+");
    view.read_with(cx, |v, _| assert_eq!(v.field_text().as_deref(), Some("1")));
    keys(cx, "backspace");
    cx.simulate_input("0");
    cx.run_until_parked();
    keys(cx, "enter");
    view.read_with(cx, |v, _| {
        let c = v.confirming().unwrap().to_owned();
        assert!(c.contains("from 1 to 0 removes web"), "{c}")
    });
    keys(cx, "enter");
    let log = dir.join("compose.log");
    let started = Instant::now();
    while !std::fs::read_to_string(&log)
        .unwrap_or_default()
        .contains("--scale web=0 web")
    {
        assert!(started.elapsed() < Duration::from_secs(10), "no scale");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }
    // F4 jumps to the service's line in the Compose file.
    go(cx, &view, "◆ worker");
    keys(cx, "f4");
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("compose.yaml opens");
    let (file, line) = editor.read_with(cx, |e, _| {
        (e.file_path().map(Path::to_path_buf), e.status().line)
    });
    assert_eq!(file.as_deref(), Some(root.join("compose.yaml").as_path()));
    assert_eq!(line, 5, "the line of `worker:`");
    // Debug container: the first g asks, the second opens the tab.
    go(cx, &view, "Pod web-7d9");
    keys(cx, "g");
    view.read_with(cx, |v, _| {
        assert!(v.confirming().unwrap().contains("stays in the pod"))
    });
    keys(cx, "g");
    let started = Instant::now();
    while !bench.read_with(cx, |b, _| {
        b.terminal_tabs().iter().any(|t| t == "Debug: web-7d9")
    }) {
        assert!(started.elapsed() < Duration::from_secs(10), "no debug tab");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

const REAL_COMPOSE: &str = "services:\n  app:\n    image: busybox:1.37\n    command: [\"sh\", \"-c\", \"echo up; sleep 3600\"]\n    volumes: [\"data:/data\"]\n    networks: [back]\nvolumes:\n  data: {}\nnetworks:\n  back: {}\n";

const REAL_MANIFEST: &str = r#"
apiVersion: v1
kind: Secret
metadata: {name: gw-db, namespace: default}
stringData: {password: test-only-not-a-secret-window, user: app} # ggignore
---
apiVersion: v1
kind: Pod
metadata: {name: gw-app, namespace: default}
spec:
  containers:
    - name: app
      image: busybox:1.37
      command: ["sh", "-c", "sleep 3600"]
      env: [{name: API_TOKEN, value: test-only-not-a-secret-window}, {name: MODE, value: dev}] # ggignore
"#;

fn real_kubectl(config: &str, dir: &Path) -> Option<ferris_idea_containers::Kubectl> {
    let real = std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join("kubectl"))
            .find(|p| p.is_file())
    })?;
    let path = dir.join("kubectl");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nKUBECONFIG='{config}' exec '{}' \"$@\"\n",
            real.display()
        ),
    )
    .ok()?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).ok()?;
    Some(ferris_idea_containers::Kubectl { program: path })
}

fn kubectl_run(k: &ferris_idea_containers::Kubectl, args: &[&str], input: Option<&str>) -> String {
    use std::io::Write;
    let mut child = std::process::Command::new(&k.program)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(i) = input {
        child.stdin.take().unwrap().write_all(i.as_bytes()).unwrap();
    } else {
        drop(child.stdin.take());
    }
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

/// `SPEC-0119` v7 AK-19 against the reference environment's real Docker Engine and k3s (skipped
/// without `FERRIS_IDEA_TEST_DOCKER` and `FERRIS_IDEA_TEST_KUBECONFIG`): with real keys the
/// project's network and volume refuse removal while used, processes, pause and files of the real
/// container, the secret listed without its value, a pod's YAML masked, and a scale to 2 and back
/// to 1 with the question in between.
#[gpui::test]
fn g_window_with_a_real_engine_and_cluster(cx: &mut TestAppContext) {
    let (Ok(address), Ok(config)) = (
        ferris_idea_core::product_var("FERRIS_IDEA_TEST_DOCKER"),
        ferris_idea_core::product_var("FERRIS_IDEA_TEST_KUBECONFIG"),
    ) else {
        eprintln!("skipped: FERRIS_IDEA_TEST_DOCKER and FERRIS_IDEA_TEST_KUBECONFIG are not set");
        return;
    };
    let Some(host) = ferris_idea_containers::DockerHost::parse(&address, Vec::new())
        .filter(|h| h.info().is_ok())
    else {
        eprintln!("skipped: {address} does not answer");
        return;
    };
    let Some(cli) =
        ferris_idea_containers::compose::ComposeCli::find(std::env::var_os("PATH").as_deref())
    else {
        eprintln!("skipped: no Compose CLI");
        return;
    };
    cx.executor().allow_parking();
    let dir = PathBuf::from(format!("/tmp/idc-wreal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("gw");
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(root.join("compose.yaml"), REAL_COMPOSE).unwrap();
    let root = root.canonicalize().unwrap();
    let Some(k) = real_kubectl(&config, &dir) else {
        eprintln!("skipped: kubectl is missing");
        return;
    };
    let project = ferris_idea_containers::compose::detect(&root).unwrap();
    cli.run(
        &project,
        &host,
        ferris_idea_containers::compose::ComposeAction::Up,
        None,
    )
    .unwrap();
    kubectl_run(&k, &["apply", "-f", "-"], Some(REAL_MANIFEST));
    kubectl_run(
        &k,
        &[
            "wait",
            "--for=condition=Ready",
            "pod/gw-app",
            "--timeout=180s",
        ],
        None,
    );
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.set_container_sources(Some(host.clone()), Some(k.clone()));
        b.set_container_engines(vec![ferris_idea_containers::Engine::from_host(
            "lima",
            host.clone(),
        )]);
        b.set_compose_sources(Some(root.clone()), Some(cli.clone()));
        b.toggle_containers(window, cx);
    });
    let view = bench.read_with(cx, |b, _| b.containers_view()).unwrap();
    until(cx, &view, 60, "the real lists", |v| {
        has(v, "◆ app") && has(v, "Networks (") && has(v, "Workloads (")
    });
    // Network and volume of the project: refused while used.
    go(cx, &view, "Networks (");
    keys(cx, "right");
    until(cx, &view, 20, "the project network", |v| {
        has(v, "network gw_back")
    });
    go(cx, &view, "network gw_back bridge");
    keys(cx, "delete");
    assert!(
        status(&bench, cx).contains("attached: gw-app-1"),
        "{}",
        status(&bench, cx)
    );
    go(cx, &view, "Volumes (");
    keys(cx, "right");
    until(cx, &view, 20, "the project volume", |v| {
        has(v, "volume gw_data local used by gw-app-1")
    });
    go(cx, &view, "volume gw_data");
    keys(cx, "delete");
    assert!(status(&bench, cx).contains("used by gw-app-1"));
    // The real container: processes, pause, files.
    go(cx, &view, "● gw-app-1");
    keys(cx, "t");
    until(cx, &view, 30, "processes", |v| pane_has(v, "sleep 3600"));
    go(cx, &view, "● gw-app-1");
    keys(cx, "z");
    let started = Instant::now();
    while host
        .containers()
        .ok()
        .and_then(|l| l.into_iter().find(|c| c.name == "gw-app-1"))
        .map(|c| c.state)
        .as_deref()
        != Some("paused")
    {
        assert!(started.elapsed() < Duration::from_secs(30), "not paused");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(100));
    }
    until(cx, &view, 20, "unpause key works on the paused row", |v| {
        has(v, "gw-app-1")
    });
    go(cx, &view, "gw-app-1 busybox");
    keys(cx, "z");
    go(cx, &view, "gw-app-1 busybox");
    let started = Instant::now();
    loop {
        let running = host
            .containers()
            .ok()
            .and_then(|l| l.into_iter().find(|c| c.name == "gw-app-1"))
            .is_some_and(|c| c.state == "running");
        if running {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "not unpaused");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(100));
    }
    until(cx, &view, 20, "running again in the list", |v| {
        has(v, "● gw-app-1")
    });
    go(cx, &view, "● gw-app-1");
    keys(cx, "b");
    until(cx, &view, 30, "the container's root", |v| {
        pane_has(v, "etc/") && pane_has(v, "data/")
    });
    // Kubernetes: the secret without its value, the pod's YAML masked.
    go(cx, &view, "Configuration");
    keys(cx, "right");
    until(cx, &view, 30, "the secret", |v| has(v, "Secret gw-db"));
    view.read_with(cx, |v, _| {
        assert!(
            !v.texts()
                .join("\n")
                .contains("test-only-not-a-secret-window")
        )
    });
    go(cx, &view, "Pod gw-app");
    keys(cx, "y");
    until(cx, &view, 30, "the pod's YAML", |v| {
        pane_has(v, "kind: Pod")
    });
    view.read_with(cx, |v, _| {
        let text = v.pane_texts().join("\n");
        assert!(!text.contains("test-only-not-a-secret-window"), "{text}");
        assert!(text.contains("API_TOKEN"));
    });
    // Scale to 2, then back to 1 with the question.
    go(cx, &view, "◆ app");
    keys(cx, "+ backspace");
    cx.simulate_input("2");
    keys(cx, "enter");
    until(cx, &view, 120, "two containers", |v| has(v, "gw-app-2"));
    go(cx, &view, "◆ app");
    keys(cx, "+ backspace");
    cx.simulate_input("1");
    keys(cx, "enter");
    view.read_with(cx, |v, _| {
        let c = v.confirming().unwrap_or_default().to_owned();
        assert!(c.contains("from 2 to 1 removes gw-app-2"), "{c}")
    });
    keys(cx, "enter");
    until(cx, &view, 120, "one container", |v| !has(v, "gw-app-2"));
    cli.run(
        &project,
        &host,
        ferris_idea_containers::compose::ComposeAction::Down,
        None,
    )
    .unwrap();
    let _ = host.remove_volume("gw_data");
    kubectl_run(
        &k,
        &["delete", "pod/gw-app", "secret/gw-db", "--wait=false"],
        None,
    );
    let _ = std::fs::remove_dir_all(&dir);
}
