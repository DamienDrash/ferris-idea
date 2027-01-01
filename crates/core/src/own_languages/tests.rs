//! Tests of `SPEC-0369` behaviours 25 and 30.

use super::*;

/// A settings folder of its own, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-own-languages-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        Scratch(dir)
    }

    fn store(&self) -> Store {
        Store::in_settings(&self.0)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(FOLDER).join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Makes `path` readable by others, by the means of the system.
#[cfg(unix)]
fn open_to_others(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if path.is_dir() { 0o755 } else { 0o644 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// AK-17: the folder and every file in it are the owner's alone, whole, and come back as stored.
#[test]
fn what_is_stored_is_readable_by_its_owner_only() {
    let s = Scratch::new("private");
    let store = s.store();
    assert_eq!(store.list(), Ok(Vec::new()), "nothing there yet");
    assert!(!store.folder().exists(), "reading makes no folder");
    store.save("it-italiano", b"one", true).unwrap();
    store.save("it-italiano", b"two", true).unwrap();
    assert_eq!(store.read("it-italiano").unwrap(), b"two");
    assert_eq!(
        std::fs::read(s.file("it-italiano.ftl.bak")).unwrap(),
        b"one"
    );
    store.save("it-italiano", b"three", false).unwrap();
    assert_eq!(
        std::fs::read(s.file("it-italiano.ftl.bak")).unwrap(),
        b"one"
    );
    assert!(private_fs::is_owner_only(store.folder()).unwrap());
    let mut files = Vec::new();
    for entry in std::fs::read_dir(store.folder()).unwrap() {
        let path = entry.unwrap().path();
        assert!(private_fs::is_owner_only(&path).unwrap(), "{path:?}");
        files.push(path.file_name().unwrap().to_str().unwrap().to_owned());
    }
    files.sort();
    assert_eq!(
        files,
        ["index.json", "it-italiano.ftl", "it-italiano.ftl.bak"]
    );
    store.remove("it-italiano").unwrap();
    assert_eq!(store.list(), Ok(Vec::new()));
    assert!(!s.file("it-italiano.ftl.bak").exists());
    assert_eq!(store.remove("it-italiano"), Err(Problem::Missing));
}

/// AK-17: a link, a folder or a pipe in place of the file, and a link in place of the folder.
#[cfg(unix)]
#[test]
fn a_link_is_never_followed() {
    use std::os::unix::fs::symlink;
    let s = Scratch::new("link");
    let store = s.store();
    store.save("it-a", b"mine", false).unwrap();
    let elsewhere = s.0.join("elsewhere.ftl");
    std::fs::rename(s.file("it-a.ftl"), &elsewhere).unwrap();
    symlink(&elsewhere, s.file("it-a.ftl")).unwrap();
    std::fs::create_dir(s.file("it-b.ftl")).unwrap();
    nix::unistd::mkfifo(&s.file("it-c.ftl"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    for one in store.list().unwrap() {
        assert_eq!(one.content, Err(Problem::Link), "{}", one.name);
        assert_eq!(store.unconfirmed(&one.name), Err(Problem::Link));
    }
    assert_eq!(store.save("it-a", b"new", true), Err(Problem::Link));
    // Without the older version the link itself is replaced, not what it leads to.
    store.save("it-a", b"new", false).unwrap();
    assert_eq!(std::fs::read(&elsewhere).unwrap(), b"mine");
    assert_eq!(store.read("it-a").unwrap(), b"new");

    let other = Scratch::new("link-folder");
    symlink(store.folder(), other.0.join(FOLDER)).unwrap();
    let linked = other.store();
    assert_eq!(linked.list(), Err(Problem::Link));
    assert_eq!(linked.read("it-a"), Err(Problem::Link));
    assert_eq!(linked.save("it-a", b"x", false), Err(Problem::Link));
    assert_eq!(linked.remove("it-a"), Err(Problem::Link));
    assert_eq!(linked.new_name("it", "a"), Err(Problem::Link));
    assert_eq!(store.read("it-a").unwrap(), b"new");
}

/// AK-17: what others may read or write is not read; storing puts the folder right again.
#[cfg(unix)]
#[test]
fn wider_rights_are_refused() {
    let s = Scratch::new("rights");
    let store = s.store();
    store.save("it-a", b"a", false).unwrap();
    store.save("it-b", b"b", false).unwrap();
    open_to_others(&s.file("it-a.ftl"));
    let list = store.list().unwrap();
    assert_eq!(list[0].content, Err(Problem::Rights));
    assert_eq!(list[1].content, Ok(b"b".to_vec()));
    open_to_others(store.folder());
    assert_eq!(store.list(), Err(Problem::Rights));
    assert_eq!(store.read("it-b"), Err(Problem::Rights));
    store.save("it-a", b"new", false).unwrap();
    assert_eq!(store.read("it-a").unwrap(), b"new");
    assert!(private_fs::is_owner_only(store.folder()).unwrap());
    // An index others may write confirms nothing.
    open_to_others(&s.file(INDEX));
    assert_eq!(store.read("it-a"), Err(Problem::Changed));
}

/// AK-17: twenty are the most, and a twenty-first put there by hand does not push one out.
#[test]
fn the_twenty_first_language_is_refused() {
    let s = Scratch::new("many");
    let store = s.store();
    for n in 1..=MAX_LANGUAGES {
        store.save(&format!("it-{n:02}"), b"x", false).unwrap();
    }
    assert_eq!(store.save("it-21", b"x", false), Err(Problem::TooMany));
    store.save("it-20", b"y", false).unwrap();
    std::fs::write(s.file("aa-first.ftl"), b"x").unwrap();
    let list = store.list().unwrap();
    assert_eq!(list.len(), MAX_LANGUAGES);
    assert!(list.iter().all(|l| l.content.is_ok()), "{list:?}");
}

/// AK-20: a file another program changed or brought is not given out until the person confirms it.
#[test]
fn a_file_changed_outside_is_not_used() {
    let s = Scratch::new("changed");
    let store = s.store();
    store.save("it-a", b"mine", false).unwrap();
    store.save("it-b", b"other", false).unwrap();
    std::fs::write(s.file("it-a.ftl"), b"theirs").unwrap();
    assert_eq!(store.read("it-a"), Err(Problem::Changed));
    assert_eq!(store.read("it-b").unwrap(), b"other");
    let seen = store.unconfirmed("it-a").unwrap();
    assert_eq!(seen, b"theirs");
    // Changed once more while the person looked: what they saw is stored, not what stands there.
    std::fs::write(s.file("it-a.ftl"), b"worse").unwrap();
    store.save("it-a", &seen, false).unwrap();
    assert_eq!(store.read("it-a").unwrap(), b"theirs");
    // A file without a digest, and an index nobody can read.
    drop(private_fs::create_new(&s.file("it-c.ftl")).unwrap());
    assert_eq!(store.read("it-c"), Err(Problem::Changed));
    std::fs::write(s.file(INDEX), b"{").unwrap();
    assert_eq!(store.read("it-b"), Err(Problem::Changed));
}

/// Behaviour 32: a larger file is refused before it is read.
#[test]
fn a_file_of_more_than_two_mebibytes_is_refused() {
    let s = Scratch::new("large");
    let store = s.store();
    store.save("it-a", b"a", false).unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(s.file("it-a.ftl"))
        .unwrap();
    file.set_len(MAX_BYTES).unwrap();
    assert_eq!(store.unconfirmed("it-a").unwrap().len() as u64, MAX_BYTES);
    file.set_len(MAX_BYTES + 1).unwrap();
    assert_eq!(store.unconfirmed("it-a"), Err(Problem::TooLarge));
    let large = vec![b'x'; MAX_BYTES as usize + 1];
    assert_eq!(store.save("it-b", &large, false), Err(Problem::TooLarge));
}

/// Behaviour 25: names are made by the program, and no other name becomes part of a path.
#[test]
fn names_are_made_by_the_program() {
    let s = Scratch::new("names");
    let store = s.store();
    let new = |tag: &str, name: &str| store.new_name(tag, name).unwrap();
    assert_eq!(new("it", "Italiano"), "it-italiano");
    assert_eq!(
        new("pt-BR", "  Português (Brasil)! "),
        "pt-br-portugu-s-brasil"
    );
    assert_eq!(new("bg", "Български"), "bg-own");
    assert_eq!(new("it", "../../x/.ssh"), "it-x-ssh");
    let long = new("it", &"n".repeat(90));
    assert!(long.len() <= MAX_NAME - 3 && is_name(&long), "{long}");
    store.save("bg-own", b"x", false).unwrap();
    assert_eq!(new("bg", "Моят"), "bg-own-2");
    for bad in [
        "",
        "../x",
        "a/b",
        "a.b",
        "-a",
        "A",
        "a\\b",
        "é",
        &"a".repeat(41),
    ] {
        assert!(!is_name(bad), "{bad}");
        assert_eq!(store.read(bad), Err(Problem::Missing));
        assert_eq!(store.save(bad, b"x", false), Err(Problem::Missing));
        assert_eq!(store.remove(bad), Err(Problem::Missing));
        assert_eq!(of_setting(&format!("own:{bad}")), None);
    }
    assert_eq!(of_setting("own:it-italiano"), Some("it-italiano"));
    assert_eq!(of_setting("it"), None);
}
