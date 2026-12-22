//! F-035 · Python support: interpreter, virtual environments, tests (SPEC-0050, IMP-0025).

use crate::harness::*;
use serde_json::json;

#[test]
fn interpreters_requirements_and_test_configuration_are_read_statically() {
    let p = Project::reference("flask-basic");
    p.write(
        "pyproject.toml",
        "[project]\nname = \"inv\"\nrequires-python = \">=3.9\"\ndependencies = [\"flask\"]\n\n[project.optional-dependencies]\ntest = [\"pytest\"]\n",
    );
    // The interpreters are the test's own, so the answer does not depend on this machine: the first
    // on PATH says its version nowhere, the second in its `lib` folder. Started, they leave a trace.
    let started = p.path("started");
    let interpreter = |prefix: &str| {
        let file = format!("pythons/{prefix}/bin/python3");
        p.write(
            &file,
            &format!("#!/bin/sh\necho {prefix} >> '{}'\n", started.display()),
        );
        #[cfg(unix)]
        std::fs::set_permissions(
            p.path(&file),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        p.path(&format!("pythons/{prefix}/bin"))
    };
    let path = [interpreter("unknown"), interpreter("known")];
    p.write("pythons/known/lib/python3.11/os.py", "");
    let mut ide = Ide::stdio_with_pythons(&p, &path);
    let env = ide.ok("python_environments", json!({}));
    assert_eq!(env["requires_python"], ">=3.9", "{env}");
    // pytest is declared, so it is the test framework, with a JUnit report for the result tree.
    assert_eq!(env["test_framework"], "pytest", "{env}");
    assert!(text(&env["test_config"]).contains("pytest"), "{env}");
    // No interpreter is started: an unknown version is reported as such.
    let versions: Vec<_> = env["interpreters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["version"].clone())
        .collect();
    assert_eq!(versions, [json!(null), json!("3.11")], "{env}");
    assert_eq!(env["selected"], 0, "{env}");
    assert!(text(&env["notes"]).contains("version"), "{env}");
    assert!(!started.exists(), "an interpreter was started");
}

#[test]
fn choosing_an_interpreter_is_saved_in_the_project() {
    let p = Project::reference("python-basic");
    let mut ide = Ide::stdio(&p);
    let env = ide.ok("python_environments", json!({}));
    let Some(first) = env["interpreters"].as_array().unwrap().first().cloned() else {
        skip("no Python interpreter on this machine");
        return;
    };
    ide.ok(
        "python_select_interpreter",
        json!({"interpreter": first["path"], "dry_run": false}),
    );
    assert!(
        p.read(".ferris-idea/python.toml")
            .contains(&text(&first["path"]))
    );
    let venv = ide.ok("python_create_venv", json!({}));
    assert!(
        text(&venv).contains("venv"),
        "dry run shows the command: {venv}"
    );
    assert!(!p.path(".venv").exists(), "dry run creates nothing");
}
