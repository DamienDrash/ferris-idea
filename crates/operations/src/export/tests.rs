use std::os::unix::fs::PermissionsExt;

use super::*;

fn data_folder() -> tempfile::TempDir {
    let d = tempfile::tempdir().expect("tempdir");
    let p = d.path();
    fs::create_dir_all(p.join("projects/shop/.git/refs")).expect("mkdir");
    fs::write(
        p.join("projects/shop/main.rs"),
        "fn main() {} // uncommitted\n",
    )
    .expect("write");
    fs::write(p.join("projects/shop/.git/HEAD"), "ref: refs/heads/main\n").expect("write");
    std::os::unix::fs::symlink("main.rs", p.join("projects/shop/current.rs")).expect("link");
    std::os::unix::fs::symlink("/etc/passwd", p.join("projects/shop/passwd")).expect("link");
    fs::create_dir_all(p.join("settings")).expect("mkdir");
    fs::write(p.join("settings/policy.toml"), "ai = \"off\"\n").expect("write");
    fs::create_dir_all(p.join("secrets")).expect("mkdir");
    fs::write(p.join("secrets/owner-secret"), "do-not-export").expect("write");
    // The key file of identity and audit (SPEC-0385 behaviour 40 v2).
    fs::create_dir_all(p.join("identity-keys")).expect("mkdir");
    fs::write(p.join("identity-keys/kek-1"), "do-not-export").expect("write");
    d
}

fn paths(m: &Manifest) -> Vec<&str> {
    m.entries.iter().map(|e| e.path.as_str()).collect()
}

/// SPEC-0386 AK-8.
#[test]
fn an_export_holds_everything_but_secrets_with_the_manifest_first() {
    let data = data_folder();
    let out_dir = tempfile::tempdir().expect("tempdir");
    let out = out_dir.path().join("acme.tar");
    let m = export(data.path(), "acme", "1.13.0", 1_798_000_000, &out).expect("export");
    assert_eq!(m.created, "2026-12-23T04:26:40Z");
    assert_eq!(
        paths(&m),
        [
            "projects",
            "projects/shop",
            "projects/shop/.git",
            "projects/shop/.git/HEAD",
            "projects/shop/.git/refs",
            "projects/shop/current.rs",
            "projects/shop/main.rs",
            "settings",
            "settings/policy.toml"
        ]
    );
    let link = m
        .entries
        .iter()
        .find(|e| e.kind == Kind::Link)
        .expect("link");
    assert_eq!(link.target.as_deref(), Some("main.rs"));
    let main = m
        .entries
        .iter()
        .find(|e| e.path.ends_with("main.rs"))
        .expect("file");
    assert_eq!(main.sha256.as_deref().map(str::len), Some(64));
    let excluded: Vec<_> = m
        .excluded
        .iter()
        .map(|e| (e.path.as_str(), e.reason.as_str()))
        .collect();
    assert_eq!(
        excluded,
        [
            ("identity-keys", "secret"),
            ("projects/shop/passwd", "outside link"),
            ("secrets", "secret")
        ]
    );
    assert_eq!(
        fs::metadata(&out).expect("out").permissions().mode() & 0o777,
        0o600
    );
    let raw = fs::read(&out).expect("read");
    assert!(
        !raw.windows(13).any(|w| w == b"do-not-export"),
        "the secret is not in the archive"
    );
    let mut tar = tar::Archive::new(raw.as_slice());
    let first = tar
        .entries()
        .expect("entries")
        .next()
        .expect("first")
        .expect("entry");
    assert_eq!(first.path_bytes().as_ref(), MANIFEST.as_bytes());
    assert_eq!(verify(&out).expect("verifies"), m);
    let again = export(data.path(), "acme", "1.13.0", 0, &out).expect_err("never overwrites");
    assert!(matches!(again, ExportError::Io(e) if e.kind() == io::ErrorKind::AlreadyExists));
}

/// SPEC-0386 AK-9: an import reproduces the files, only into an empty folder.
#[test]
fn an_import_reproduces_the_folder_and_needs_an_empty_one() {
    let data = data_folder();
    let out_dir = tempfile::tempdir().expect("tempdir");
    let out = out_dir.path().join("acme.tar");
    export(data.path(), "acme", "1.13.0", 0, &out).expect("export");
    let target = tempfile::tempdir().expect("tempdir");
    import(&out, target.path()).expect("import");
    let t = target.path();
    assert_eq!(
        fs::read_to_string(t.join("projects/shop/main.rs")).expect("file"),
        "fn main() {} // uncommitted\n"
    );
    assert_eq!(
        fs::read_link(t.join("projects/shop/current.rs")).expect("link"),
        Path::new("main.rs")
    );
    assert_eq!(
        fs::metadata(t.join("settings/policy.toml"))
            .expect("file")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(t.join("projects"))
            .expect("dir")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert!(!t.join("secrets").exists());
    let e = import(&out, t).expect_err("not empty");
    assert!(e.to_string().contains("not empty"), "{e}");
}

/// Writes an archive of a manifest and raw entries `(path, kind, data or link target)`.
fn forged(
    manifest: &Manifest,
    entries: &[(&str, tar::EntryType, &str)],
) -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().expect("tempdir");
    let path = d.path().join("forged.tar");
    let mut b = tar::Builder::new(fs::File::create(&path).expect("create"));
    let json = serde_json::to_vec(manifest).expect("json");
    b.append_data(
        &mut header(tar::EntryType::Regular, json.len() as u64, 0o600),
        MANIFEST,
        json.as_slice(),
    )
    .expect("manifest");
    for (p, kind, data) in entries {
        let mut h = header(*kind, 0, 0o600);
        if *kind == tar::EntryType::Symlink {
            h.set_link_name(data).expect("link name");
            h.set_path(p).expect("path");
            h.set_cksum();
            b.append(&h, io::empty()).expect("link");
        } else {
            h.set_size(data.len() as u64);
            h.set_path(p).expect("path");
            h.set_cksum();
            b.append(&h, data.as_bytes()).expect("entry");
        }
    }
    b.finish().expect("finish");
    (d, path)
}

fn file(path: &str, data: &str) -> Entry {
    let sha = hex(&Sha256::digest(data.as_bytes()));
    Entry {
        path: path.into(),
        kind: Kind::File,
        size: data.len() as u64,
        sha256: Some(sha),
        target: None,
    }
}

fn manifest(entries: Vec<Entry>) -> Manifest {
    Manifest {
        format: FORMAT,
        organisation: "acme".into(),
        created: String::new(),
        product_version: "1".into(),
        entries,
        excluded: vec![],
    }
}

/// SPEC-0386 AK-9: every mismatch refuses the whole archive.
#[test]
fn verify_refuses_changes_strays_gaps_and_escapes() {
    let file_type = tar::EntryType::Regular;
    let good = manifest(vec![file("a.txt", "hello")]);
    let (_d, ok) = forged(&good, &[("a.txt", file_type, "hello")]);
    verify(&ok).expect("matches");
    type Case<'a> = (&'a str, Manifest, Vec<(&'a str, tar::EntryType, &'a str)>);
    let cases: Vec<Case<'_>> = vec![
        (
            "does not match its SHA-256",
            good.clone(),
            vec![("a.txt", file_type, "hellO")],
        ),
        (
            "not in the manifest",
            good.clone(),
            vec![("a.txt", file_type, "hello"), ("b.txt", file_type, "x")],
        ),
        (
            "is missing",
            manifest(vec![file("a.txt", "hello"), file("b.txt", "x")]),
            vec![("a.txt", file_type, "hello")],
        ),
        (
            "unsafe or repeated path",
            manifest(vec![file("../a.txt", "hello")]),
            vec![],
        ),
        (
            "unsafe or repeated path",
            manifest(vec![file("/etc/a.txt", "hello")]),
            vec![],
        ),
        (
            "leaves the archive",
            manifest(vec![Entry {
                path: "l".into(),
                kind: Kind::Link,
                size: 0,
                sha256: None,
                target: Some("../../x".into()),
            }]),
            vec![("l", tar::EntryType::Symlink, "../../x")],
        ),
        (
            "lies below a link",
            manifest(vec![
                Entry {
                    path: "l".into(),
                    kind: Kind::Link,
                    size: 0,
                    sha256: None,
                    target: Some("d".into()),
                },
                file("l/a.txt", "hello"),
            ]),
            vec![],
        ),
    ];
    for (why, m, entries) in cases {
        let (_d, path) = forged(&m, &entries);
        let e = verify(&path).expect_err(why);
        assert!(e.to_string().contains(why), "{why}: {e}");
    }
}

/// SPEC-0317 AK-42: a project's program swaps a folder for a link at 40 moments of an export.
#[test]
fn a_folder_swapped_for_a_link_never_brings_outside_files_into_an_export() {
    let data = data_folder();
    let dir = tempfile::tempdir().expect("tempdir");
    let (outside, out) = (dir.path().join("outside"), dir.path().join("acme.tar"));
    let project = data.path().join("projects/shop");
    for (folder, text) in [(&outside, "outside"), (&project.join("swap"), "in")] {
        fs::create_dir_all(folder).expect("mkdir");
        // The first file, equal in both, takes nearly all the time; the swap falls into it.
        fs::write(folder.join("0"), vec![0; 2 << 20]).expect("write");
        fs::write(folder.join("1"), text).expect("write");
    }
    std::os::unix::fs::symlink(&outside, project.join("link")).expect("link");
    let mv = |a: &str, b: &str| fs::rename(project.join(a), project.join(b)).expect("swap");
    let run = || export(data.path(), "acme", "1.13.0", 1_798_000_000, &out);
    let begun = std::time::Instant::now();
    run().expect("an export nobody disturbs");
    let whole = begun.elapsed();
    for i in 0..40 {
        let _ = fs::remove_file(&out);
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(whole * i / 40);
                mv("swap", "real");
                mv("link", "swap");
            });
            if let Ok(m) = run() {
                let mut swapped = m.entries.iter().filter(|e| e.path.ends_with("swap/1"));
                assert!(swapped.all(|e| e.size == 2), "round {i}: {:?}", paths(&m));
            }
        });
        mv("swap", "link");
        mv("real", "swap");
    }
}
