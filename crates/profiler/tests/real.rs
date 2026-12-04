//! Real profiling runs: a small C program under `sample` (macOS), a Python script under
//! `cProfile` and a Java program under JDK Flight Recorder.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ferris_idea_profiler::{Engine, ProfileTarget, Unit, hot_spots, last_profile, profile};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-profiler-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn python() -> Option<String> {
    ["python3", "python"]
        .into_iter()
        .map(str::to_owned)
        .find(|p| {
            Command::new(p)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
}

fn has_cc() -> bool {
    Command::new("cc")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// A JDK (17 or newer) with `javac`: `JAVA_HOME`, else the macOS default.
fn jdk() -> Option<PathBuf> {
    let home = std::env::var("JAVA_HOME").ok().or_else(|| {
        let out = Command::new("/usr/libexec/java_home").output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    })?;
    let bin = Path::new(&home).join("bin");
    bin.join("javac").is_file().then_some(bin)
}

#[test]
fn java_program_under_flight_recorder() {
    let Some(bin) = jdk() else {
        eprintln!("skipped: no JDK");
        return;
    };
    let dir = scratch("java");
    let src = dir.join("src/main/java/demo");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("Busy.java"),
        "package demo;\n\npublic class Busy {\n    static long inner(long n) {\n        long s = 0;\n        for (long i = 0; i < n; i++) s += i % 7;\n        return s;\n    }\n    static long outer() {\n        long t = 0;\n        for (int k = 0; k < 400; k++) t += inner(1_000_000);\n        return t;\n    }\n    public static void main(String[] args) {\n        System.out.println(\"done \" + outer());\n    }\n}\n",
    )
    .unwrap();
    let javac = Command::new(bin.join("javac"))
        .args(["-d", "out", "src/main/java/demo/Busy.java"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(javac.success());
    let target = ProfileTarget {
        command: vec![
            bin.join("java").display().to_string(),
            "-cp".into(),
            "out".into(),
            "demo.Busy".into(),
        ],
        cwd: dir.clone(),
        env: Default::default(),
    };
    let out = dir.join("profiles");
    let run = profile(&target, &out, Duration::from_secs(60)).unwrap();
    assert_eq!(run.plan.engine, Engine::Jfr);
    assert_eq!(run.exit_code, Some(0));
    assert!(run.output.contains("done"), "{}", run.output);
    assert!(!run.output.contains("Started recording"), "{}", run.output);
    assert_eq!(run.profile.unit, Unit::Samples);
    assert!(run.profile.total > 50.0, "{}", run.profile.total);
    let hot = hot_spots(&run.profile);
    assert_eq!(hot[0].name, "Busy.inner", "{hot:?}");
    assert_eq!(hot[0].location, Some(("demo/Busy.java".into(), 6)));
    assert!(run.profile.roots[0].name.starts_with("Thread main"));
    // The reported package path is found under the source root.
    assert_eq!(
        ferris_idea_profiler::find_source(&dir, "demo/Busy.java"),
        Some(dir.join("src/main/java/demo/Busy.java"))
    );
    assert_eq!(last_profile(&out).unwrap(), run);
}

/// `SPEC-0120` v6 AK-13: a worker that sleeps 400 ms while `main` computes and then joins it; total
/// time carries the sleep and the join, the timeline has both threads, the events list the sleep.
#[test]
fn java_total_time_timeline_and_events() {
    let Some(bin) = jdk() else {
        eprintln!("skipped: no JDK");
        return;
    };
    let dir = scratch("java-total");
    let src = dir.join("src/main/java/demo");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("Waits.java"),
        "package demo;\n\npublic class Waits {\n    static long inner(long n) {\n        long s = 0;\n        for (long i = 0; i < n; i++) s += i % 7;\n        return s;\n    }\n    static void nap() {\n        try { Thread.sleep(400); } catch (InterruptedException e) {}\n    }\n    public static void main(String[] args) throws Exception {\n        Thread t = new Thread(Waits::nap, \"napper\");\n        t.start();\n        long s = 0;\n        for (int k = 0; k < 100; k++) s += inner(1_000_000);\n        t.join();\n        System.out.println(\"done \" + s);\n    }\n}\n",
    )
    .unwrap();
    let javac = Command::new(bin.join("javac"))
        .args(["-d", "out", "src/main/java/demo/Waits.java"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(javac.success());
    let target = ProfileTarget {
        command: vec![
            bin.join("java").display().to_string(),
            "-cp".into(),
            "out".into(),
            "demo.Waits".into(),
        ],
        cwd: dir.clone(),
        env: Default::default(),
    };
    let out = dir.join("profiles");
    let run = profile(&target, &out, Duration::from_secs(60)).unwrap();
    assert_eq!(run.exit_code, Some(0));
    let total = run.profile.total_time.as_deref().expect("total time");
    assert_eq!(total.unit, Unit::Seconds);
    let napper = total
        .roots
        .iter()
        .find(|r| r.name == "Thread napper")
        .expect("napper thread");
    let hot = hot_spots(total);
    // Older JDKs report the sleep in `Thread.sleep` or `Thread.afterSleep`; JDKs that hide those
    // frames from stack traces (the GitHub runner's on 2026-12-01) report it in the method that
    // slept, on the line of the `Thread.sleep` call.
    let sleep = hot
        .iter()
        .find(|h| {
            h.name == "Thread.sleep"
                || h.name == "Thread.afterSleep"
                || (h.name == "Waits.nap" && h.location == Some(("demo/Waits.java".into(), 10)))
        })
        .unwrap_or_else(|| panic!("{hot:?}"));
    assert!(
        (0.35..0.6).contains(&sleep.self_cost),
        "slept {} s",
        sleep.self_cost
    );
    assert!(napper.total >= sleep.self_cost);
    let timeline = run.profile.timeline.as_ref().expect("timeline");
    let names: Vec<_> = timeline.lanes.iter().map(|l| l.thread.as_str()).collect();
    assert!(
        names.contains(&"main") && names.contains(&"napper"),
        "{names:?}"
    );
    let main = timeline.lanes.iter().find(|l| l.thread == "main").unwrap();
    assert!(main.samples > 10 && main.end_ms > main.start_ms);
    let slept = timeline
        .events
        .iter()
        .find(|e| e.kind == ferris_idea_profiler::EventKind::Sleep)
        .expect("sleep event");
    assert_eq!(slept.thread.as_deref(), Some("napper"));
    assert_eq!(
        slept.frame().and_then(|f| f.location.clone()),
        Some(("demo/Waits.java".into(), 10))
    );
    // SPEC-0120 v8 AK-15: every type with the category `jfr metadata` names, secrets hidden.
    let gc = timeline
        .types
        .iter()
        .find(|t| t.name == "jdk.GarbageCollection" || t.name == "jdk.ExecutionSample")
        .expect("a JDK event type");
    assert_eq!(gc.category[0], "Java Virtual Machine", "{gc:?}");
    for e in timeline.events_of("jdk.InitialEnvironmentVariable") {
        let value = e.properties.iter().find(|(k, _)| k == "value");
        assert_eq!(value.map(|(_, v)| v.as_str()), Some("(hidden)"));
    }
    assert_eq!(last_profile(&out).unwrap(), run);
}

#[test]
fn python_script_under_cprofile() {
    let Some(py) = python() else {
        eprintln!("skipped: no python");
        return;
    };
    let dir = scratch("py");
    std::fs::write(
        dir.join("app.py"),
        "def inner(n):\n    return sum(i * i for i in range(n))\n\n\
def outer():\n    return [inner(20000) for _ in range(40)]\n\n\
outer()\nprint('done')\n",
    )
    .unwrap();
    let target = ProfileTarget {
        command: vec![py, "app.py".into()],
        cwd: dir.clone(),
        env: Default::default(),
    };
    let out = dir.join("profiles");
    let run = profile(&target, &out, Duration::from_secs(60)).unwrap();
    assert_eq!(run.plan.engine, Engine::CProfile);
    assert_eq!(run.exit_code, Some(0));
    assert!(run.output.contains("done"));
    assert_eq!(run.profile.unit, Unit::Seconds);
    let hot = hot_spots(&run.profile);
    assert!(hot.iter().any(|h| h.name == "inner"), "{hot:?}");
    let outer = hot.iter().find(|h| h.name == "outer").unwrap();
    assert_eq!(outer.location.as_ref().map(|l| l.1), Some(4));
    assert!(outer.location.as_ref().unwrap().0.ends_with("app.py"));
    assert_eq!(last_profile(&out).unwrap(), run);
}

/// SPEC-0120 behaviour 2: a module run with `-m` that ends with `SystemExit`, as
/// `python3 -m pytest` does, is measured (it read "0 ms measured").
#[test]
fn python_module_under_cprofile() {
    let Some(py) = python() else {
        eprintln!("skipped: no python");
        return;
    };
    let dir = scratch("pymod");
    std::fs::create_dir_all(dir.join("runner")).unwrap();
    std::fs::write(
        dir.join("runner/__main__.py"),
        "def slow_test():\n    return sum(i * i for i in range(400000))\n\n\
def main():\n    slow_test()\n    print('1 passed')\n    return 0\n\n\
raise SystemExit(main())\n",
    )
    .unwrap();
    let target = ProfileTarget {
        command: vec![py, "-m".into(), "runner".into()],
        cwd: dir.clone(),
        env: Default::default(),
    };
    let run = profile(&target, &dir.join("profiles"), Duration::from_secs(60)).unwrap();
    assert_eq!(run.plan.engine, Engine::CProfile);
    assert_eq!(run.exit_code, Some(0));
    assert!(run.output.contains("1 passed"));
    assert!(run.profile.total > 0.0, "{:?}", run.profile);
    let hot = hot_spots(&run.profile);
    assert!(hot.iter().any(|h| h.name == "slow_test"), "{hot:?}");
}

#[test]
fn native_program_under_sample() {
    if !cfg!(target_os = "macos") || !Path::new(ferris_idea_profiler::SAMPLE).exists() || !has_cc()
    {
        eprintln!("skipped: needs macOS sample and cc");
        return;
    }
    let dir = scratch("c");
    std::fs::write(
        dir.join("busy.c"),
        "#include <stdio.h>\n\
volatile double sink;\n\
__attribute__((noinline)) static void inner(void) { for (long i = 0; i < 2000000; i++) sink += i * 0.5; }\n\
__attribute__((noinline)) static void outer(void) { for (int i = 0; i < 400; i++) inner(); }\n\
int main(void) { outer(); printf(\"done\\n\"); return 0; }\n",
    )
    .unwrap();
    let built = Command::new("cc")
        .args(["-g", "-O0", "-o", "busy", "busy.c"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(built.success());
    let target = ProfileTarget {
        command: vec!["./busy".into()],
        cwd: dir.clone(),
        env: Default::default(),
    };
    let run = profile(&target, &dir.join("profiles"), Duration::from_secs(60)).unwrap();
    assert_eq!(run.plan.engine, Engine::Sample);
    // A launchd service (the CI runner) has no Developer Tools permission; the profile says so.
    if run.profile.notes == [ferris_idea_profiler::SAMPLE_REFUSED] {
        eprintln!("skipped: {}", ferris_idea_profiler::SAMPLE_REFUSED);
        return;
    }
    assert_eq!(run.exit_code, Some(0));
    assert!(
        run.profile.total > 50.0,
        "{:?} {}ms; sample said: {}",
        run.profile.notes,
        run.millis,
        std::fs::read_to_string(dir.join("profiles/sample.log")).unwrap_or_default()
    );
    let hot = hot_spots(&run.profile);
    assert_eq!(hot[0].name, "inner", "{hot:?}");
    assert_eq!(
        hot[0].location.as_ref().map(|l| l.0.as_str()),
        Some("busy.c")
    );
}

#[test]
fn time_limit_ends_the_program() {
    let Some(py) = python() else {
        return;
    };
    let dir = scratch("limit");
    std::fs::write(dir.join("spin.py"), "while True:\n    pass\n").unwrap();
    let target = ProfileTarget {
        command: vec![py, "spin.py".into()],
        cwd: dir.clone(),
        env: Default::default(),
    };
    let err = profile(&target, &dir.join("profiles"), Duration::from_millis(500)).unwrap_err();
    assert!(err.contains("time limit"), "{err}");
}

#[test]
fn run_configuration_with_before_step() {
    let Some(py) = python() else {
        return;
    };
    let dir = scratch("config");
    std::fs::create_dir_all(dir.join(".ferris-idea")).unwrap();
    std::fs::write(
        dir.join("gen.py"),
        "open('data.txt', 'w').write('x' * 1000)\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("main.py"),
        "import os\ndef work():\n    return len(open('data.txt').read()) * len(os.environ['MODE'])\nprint(work())\n",
    )
    .unwrap();
    std::fs::write(
        dir.join(".ferris-idea/run.toml"),
        format!(
            "[[run]]\nname = \"gen\"\ncommand = [\"{py}\", \"gen.py\"]\n\n\
[[run]]\nname = \"main\"\ncommand = [\"{py}\", \"main.py\"]\nbefore = [\"gen\"]\nenv = {{ MODE = \"ab\" }}\n"
        ),
    )
    .unwrap();
    let configs = ferris_idea_core::load_run_configs(&dir);
    let run = ferris_idea_profiler::profile_config(&dir, &configs, "main").unwrap();
    assert_eq!(run.output.trim(), "2000");
    assert!(
        hot_spots(&run.profile).iter().any(|h| h.name == "work")
            || run
                .profile
                .roots
                .iter()
                .any(|r| format!("{r:?}").contains("work"))
    );
    assert!(
        dir.join(ferris_idea_profiler::PROFILES_DIR)
            .join("last.json")
            .exists()
    );
    assert!(ferris_idea_profiler::profile_config(&dir, &configs, "missing").is_err());
}
