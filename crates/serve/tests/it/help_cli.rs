//! `SPEC-0321` v6 behaviour 1a, AK-23: `ferris-idea-serve --help`, `serve --help`, `device -h` and
//! `mcp --help` print the usage to standard output and exit with 0.

use std::process::Command;

#[test]
fn help_of_the_backend_program() {
    for (args, expect) in [
        (&["--help"][..], "ferris-idea-serve serve"),
        (&["-h"][..], "ferris-idea-serve mcp <folder>"),
        (&["serve", "--help"][..], "--wss-cert <file>"),
        (&["serve", "--stdio", "-h"][..], "--state-dir <dir>"),
        (&["device", "-h"][..], "ferris-idea device pair"),
        (&["mcp", "--help"][..], "ferris-idea-serve mcp <folder>"),
        (&["selfhost", "--help"][..], "--config <file>"),
        (&["export", "-h"][..], "--out <archive>"),
        (&["gateway", "--help"][..], "--connect <port>"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
            .args(args)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{args:?}: {out:?}");
        assert!(said.starts_with("usage: "), "{args:?}: {said}");
        assert!(said.contains(expect), "{args:?} lacks {expect}: {said}");
    }
}

/// SPEC-0387 behaviours 34, 39: the gateway's program says on standard output only what a
/// connection carries, and leaves the settings folder of its user alone.
#[test]
fn the_gateway_program_reads_no_settings() {
    let home = tempfile::tempdir().unwrap();
    // The former settings folder, which every other command moves.
    let old = home.path().join(".config/idecraft"); // rebrand:keep
    std::fs::create_dir_all(&old).unwrap();
    for args in [
        "gateway --within 8.8.8.0/24 --port 3128",
        "gateway --within 172.20.0.0/16 --port 3128 --allow 169.254.169.254:80",
        "gateway --within 8.8.8.0/24 --to 8.8.8.8 --connect 53",
        "gateway",
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
            .args(args.split(' '))
            .env("HOME", home.path())
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("FERRIS_IDEA_NO_TAKEOVER")
            .env_remove("FERRIS_IDEA_CONFIG_DIR")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{args}: {out:?}");
        assert!(out.stdout.is_empty(), "{args}: {out:?}");
        assert!(out.stderr.starts_with(b"error: "), "{args}: {out:?}");
    }
    let left = std::fs::read_dir(home.path().join(".config")).unwrap();
    let left: Vec<_> = left.map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["idecraft"]); // rebrand:keep
}
