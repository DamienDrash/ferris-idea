//! SPEC-0039 v11 AK-19: nothing of a project runs while adapters are looked for, nor with an
//! adapter that is started for an attach.

use std::process::Command;

use ferris_idea_debugger::{
    Programs, Runtime, Target, attach, debugpy_for, known_adapters, processes,
};

use crate::planted;

fn skipped() -> bool {
    if planted::has_python() {
        return false;
    }
    assert!(
        ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
        "required tool missing: python3"
    );
    eprintln!("skipped: python3 is missing");
    true
}

#[test]
fn looking_for_adapters_runs_nothing_of_the_current_folder() {
    if let Some(project) = planted::project() {
        for a in known_adapters() {
            let program = a.command.map(|c| c[0].clone()).unwrap_or_default();
            assert!(!program.starts_with("tools"), "{}: {program}", a.name);
        }
        assert!(!processes().is_empty());
        assert_eq!(planted::ran(&project), Vec::<String>::new());
        return;
    }
    if skipped() {
        return;
    }
    let project = planted::folder("adapters-search");
    planted::plant(&project);
    planted::run_in(
        &project,
        "programs::looking_for_adapters_runs_nothing_of_the_current_folder",
        false,
    );
    std::fs::remove_dir_all(project).unwrap();
}

/// The adapter of an attach and what it starts by name. Trust is asked for in this process only.
#[test]
fn an_attach_runs_nothing_of_an_untrusted_project() {
    if let Some(project) = planted::project() {
        ferris_idea_core::trust::enforce();
        let programs = Programs::for_project(&project);
        let found = ferris_idea_debugger::known_adapters_of(&programs);
        for a in found {
            for word in a.command.unwrap_or_default() {
                assert!(!word.contains("/.venv/"), "{}: {word}", a.name);
            }
        }
        // As Python adapters start, and through a script that looks the program up itself.
        for adapter in [
            &["python3", "-m", "debugpy.adapter"][..],
            &[
                "/bin/sh",
                "-c",
                "python3 -m debugpy.adapter; ferris-idea-planted",
            ][..],
        ] {
            let adapter: Vec<String> = adapter.iter().map(|w| (*w).to_owned()).collect();
            let target = Target::Pid(std::process::id());
            let none = Default::default();
            // The planted module is no adapter and a real one has no such request to answer
            // before the adapter ends with the client.
            let _ = attach(
                Runtime::Native,
                &target,
                &adapter,
                &project,
                &none,
                &Default::default(),
            );
        }
        assert_eq!(planted::ran(&project), Vec::<String>::new());
        return;
    }
    if skipped() {
        return;
    }
    let project = planted::folder("adapters-attach");
    planted::plant(&project);
    planted::run_in(
        &project,
        "programs::an_attach_runs_nothing_of_an_untrusted_project",
        true,
    );
    std::fs::remove_dir_all(project).unwrap();
}

/// The debugged program keeps the search path and the folder of its launch: only the adapter's
/// own folder is another one.
#[test]
fn a_trusted_project_keeps_its_programs() {
    let project = planted::folder("adapters-trusted");
    planted::plant(&project);
    let python = project.join(".venv/bin/python3");
    let mut command: Command = Programs::for_project(&project)
        .command(&python.to_string_lossy())
        .unwrap();
    assert_eq!(command.get_envs().count(), 0);
    assert!(!command.get_current_dir().unwrap().starts_with(&project));
    assert!(command.status().unwrap().success());
    assert_eq!(planted::ran(&project), [".venv-bin-python3"]);
    std::fs::remove_dir_all(project).unwrap();
}

/// SPEC-0091 v25 AK-30: debugpy of the program's own interpreter comes first; without it that of
/// `python3` on the search path, else the message names the interpreter and the command.
#[test]
fn debugpy_comes_from_the_programs_interpreter() {
    let project = planted::folder("debugpy interpreter");
    let python = planted::environment(&project);
    std::fs::write(project.join("has-debugpy"), "").unwrap();
    let word = python.to_string_lossy().into_owned();
    assert_eq!(
        debugpy_for(&python).unwrap(),
        [&word, "-m", "debugpy.adapter"]
    );
    std::fs::remove_file(project.join("has-debugpy")).unwrap();
    planted::asked(&project);
    let on_path = known_adapters().into_iter().find(|a| a.name == "debugpy");
    match on_path.and_then(|a| a.command) {
        Some(command) => assert_eq!(debugpy_for(&python).unwrap(), command),
        None => assert_eq!(
            debugpy_for(&python).unwrap_err(),
            format!(
                "debugpy is not installed for \"{word}\"; install it with: \
                 \"{word}\" -m pip install debugpy"
            )
        ),
    }
    assert_eq!(planted::asked(&project), ["-c import debugpy"]);
    std::fs::remove_dir_all(project).unwrap();
}
