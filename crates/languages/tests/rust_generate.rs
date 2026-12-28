//! The methods Generate writes for a Rust struct compile without a warning (`SPEC-0122` v11 AK-30):
//! every case goes through `rustc` with all kinds applied one after the other.

use std::path::PathBuf;
use std::process::Command;

use ferris_idea_languages::jvm::{GenerateKind, GenerateKind::*, apply};
use ferris_idea_languages::rust_generate::RustStruct;

/// The struct named `S`, or the first one.
fn at(text: &str) -> RustStruct {
    let offset = text.find("struct S").or_else(|| text.find("struct"));
    RustStruct::at(text, offset.unwrap()).unwrap_or_else(|e| panic!("{e}:\n{text}"))
}

fn generate(text: &str, kind: GenerateKind, fields: Option<&[&str]>) -> String {
    let fields: Option<Vec<String>> = fields.map(|f| f.iter().map(|f| (*f).into()).collect());
    let edits = at(text).generate(kind, fields.as_deref()).unwrap();
    apply(text, &edits)
}

/// Every kind the struct offers, one after the other.
fn all(text: &str) -> String {
    let mut text = text.to_owned();
    for kind in [Constructor, Getters, Setters] {
        if at(&text).kinds().contains(&kind) {
            text = generate(&text, kind, None);
        }
    }
    text
}

fn compile(name: &str, text: &str) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "ferris-rust-generate-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    std::fs::write(&file, text).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let out = Command::new(rustc)
        .args(["--edition=2024", "--crate-type=lib", "--emit=metadata"])
        .args(["-Dwarnings", "-Adead_code", "-Aunexpected_cfgs"])
        .arg("--out-dir")
        .arg(&dir)
        .arg(&file)
        .output()
        .expect("rustc runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{name}:\n{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The struct is compiled out through `cfg_attr`; so is the new `impl`, which takes over nothing
/// else of the attribute.
#[test]
fn a_cfg_inside_cfg_attr_guards_the_new_impl() {
    let text = "#[cfg_attr(all(), derive(Debug), cfg(any()))]\npub struct S { id: u8 }\n";
    let out = all(text);
    compile("cfg-attr-off", &out);
    assert!(
        out.contains("#[cfg_attr(all(), cfg(any()))]\nimpl S {"),
        "{out}"
    );
    assert_eq!(out.matches("impl S").count(), 1, "{out}");
    let on = "#[cfg_attr(any(), cfg(any()))]\n#[cfg_attr(all(), cfg_attr(all(), cfg(all())))]\npub struct S { id: u8 }\n";
    let out = all(on);
    compile("cfg-attr-on", &out);
    assert!(out.contains("cfg_attr(all(), cfg_attr(all(), cfg(all())))]\nimpl S {"));
    // An attribute without a condition for the item stays with the struct.
    let out = all("#[cfg_attr(all(), derive(Debug))]\npub struct S { id: u8 }\n");
    assert_eq!(out.matches("cfg_attr").count(), 1, "{out}");
}

#[test]
fn a_field_attribute_counts_only_when_it_can_remove_the_field() {
    let text =
        "#[derive(Debug)]\npub struct S {\n    #[cfg_attr(all(), allow(unused))]\n    id: u8,\n}\n";
    compile("field-attr", &all(text));
    for attr in ["#[cfg(unix)]", "#[cfg_attr(unix, cfg(windows))]"] {
        let text = format!("struct S {{ {attr} id: u8 }}");
        assert!(RustStruct::at(&text, 1).is_err(), "{attr}");
    }
}

#[test]
fn a_value_that_may_be_unsized_asks_for_sized() {
    for (name, text) in [
        ("inline", "pub struct S<T: ?Sized> { id: u8, value: T }\n"),
        ("where", "pub struct S<T> where T: ?Sized { value: T }\n"),
        (
            "wrapped",
            "pub struct S<T: ?Sized> { value: std::sync::Mutex<T> }\n",
        ),
        (
            "projection",
            "pub struct S<T: std::ops::Deref> { value: T::Target }\n",
        ),
        (
            "qualified",
            "pub struct S<T: std::ops::Deref> { value: <T as std::ops::Deref>::Target }\n",
        ),
        ("tuple", "pub struct S<T: ?Sized> { value: (u8, T) }\n"),
    ] {
        let out = all(text);
        compile(&format!("unsized-{name}"), &out);
        assert_eq!(out.matches(": Sized,").count(), 2, "{out}");
    }
    // Behind a pointer the parameter may stay unsized: no bound that would narrow the methods.
    let out = all("pub struct S<'a, T: ?Sized> { a: Box<T>, b: std::rc::Rc<T>, c: &'a T }\n");
    compile("unsized-behind", &out);
    assert!(!out.contains(": Sized"), "{out}");
}

#[test]
fn a_field_that_is_never_sized_has_only_a_getter() {
    for (name, ty) in [
        ("slice", "[u8]"),
        ("str", "str"),
        ("dyn", "dyn std::fmt::Debug"),
        ("dyn-send", "dyn std::fmt::Debug + Send"),
        ("dyn-parens", "(dyn std::fmt::Debug + Send)"),
        (
            "dyn-fn",
            "dyn for<'a> Fn(&'a u8) -> &'a u8 + Send + 'static",
        ),
    ] {
        let text = format!("pub struct S {{ id: u8, value: {ty} }}\n");
        let item = at(&text);
        assert_eq!(item.kinds(), [Getters, Setters], "{ty}");
        assert_eq!(item.fields(Setters), [("id", "u8")], "{ty}");
        // Allowed for the parentheses the source itself writes.
        let out = format!("#![allow(unused_parens)]\n{}", all(&text));
        compile(name, &out);
    }
    let out = all("pub struct S { value: dyn std::fmt::Debug + Send }\n");
    assert!(out.contains("-> &(dyn std::fmt::Debug + Send) {"), "{out}");
}

#[test]
fn methods_behind_any_path_to_the_struct_exist() {
    for (name, text) in [
        (
            "crate",
            "pub struct S { id: u8 }\nimpl crate::S { pub fn id(&self) -> u8 { self.id } }\n",
        ),
        (
            "self",
            "pub struct S { id: u8 }\nimpl self::S { pub fn id(&self) -> u8 { self.id } }\n",
        ),
        (
            "inner",
            "pub mod m {\n    pub struct S { id: u8 }\n    impl crate::m::S { pub fn id(&self) -> u8 { self.id } }\n}\n",
        ),
        (
            "super-self",
            "pub mod m {\n    pub struct S { id: u8 }\n    impl super::m::S { pub fn id(&self) -> u8 { self.id } }\n}\n",
        ),
        (
            "parent",
            "pub mod m {\n    pub struct S { pub id: u8 }\n}\nimpl m::S { pub fn id(&self) -> u8 { self.id } }\n",
        ),
        (
            "child",
            "pub struct S { id: u8 }\nmod m {\n    impl super::S { pub fn id(&self) -> u8 { self.id } }\n}\n",
        ),
        (
            "glob",
            "pub struct S { id: u8 }\nmod m {\n    use super::*;\n    impl S { pub fn id(&self) -> u8 { self.id } }\n}\n",
        ),
        (
            "generic",
            "pub struct S<T> { id: T }\nimpl<T> crate::S<T> { pub fn id(&self) -> &T { &self.id } }\n",
        ),
    ] {
        assert!(at(text).fields(Getters).is_empty(), "{name}: {text}");
        compile(&format!("path-{name}"), &all(text));
    }
}

#[test]
fn methods_of_another_struct_of_the_same_name_do_not_count() {
    for (name, text) in [
        (
            "sibling",
            "pub struct S { id: u8 }\npub mod m {\n    pub struct S { pub id: u8 }\n    impl S { pub fn id(&self) -> u8 { self.id } }\n}\n",
        ),
        (
            "path",
            "pub struct S { id: u8 }\nimpl m::S { pub fn id(&self) -> u8 { self.id } }\npub mod m {\n    pub struct S { pub id: u8 }\n}\n",
        ),
        (
            "block",
            "pub struct S { id: u8 }\npub fn f() {\n    struct S { id: u8 }\n    impl S { fn id(&self) -> u8 { self.id } }\n}\n",
        ),
    ] {
        assert_eq!(at(text).fields(Getters).len(), 1, "{name}");
        let out = all(text);
        compile(&format!("other-{name}"), &out);
    }
}

#[test]
fn packed_inside_cfg_attr_has_no_getters() {
    for attr in [
        "#[cfg_attr(all(), repr(packed))]",
        "#[cfg_attr(all(), derive(Clone, Copy), repr(C, packed(2)))]",
        "#[cfg_attr(all(), cfg_attr(all(), repr(packed)))]",
        "#[repr( packed )]",
    ] {
        let text = format!("{attr}\npub struct S {{ id: u64 }}\n");
        assert_eq!(at(&text).kinds(), [Constructor, Setters], "{attr}");
        compile("packed", &all(&text));
    }
    // A name that only contains the word is no layout.
    let text = "#[doc = \"packed\"]\n#[repr(C)]\npub struct S { id: u64 }\n";
    assert_eq!(at(text).kinds(), [Constructor, Getters, Setters]);
}

#[test]
fn generics_raw_names_and_comments_compile() {
    for (name, text) in [
        (
            "defaults",
            "pub struct S<'a, T: Clone + 'a = u8, const N: usize = 2> where T: Copy, { value: &'a T, bytes: [T; N] }\n",
        ),
        (
            "raw",
            "#[allow(non_camel_case_types)]\npub struct r#type<T> { r#fn: T, r#match: u8 }\n",
        ),
        (
            "comments",
            "pub struct S<\n    T // the value\n    = u8,\n> // open\nwhere\n    T: Clone, // needed\n{\n    /// Documented.\n    value: Vec<\n        // inside\n        T,\n    >, // after\n    /* before */ id: u8,\n}\n",
        ),
        (
            "own-type",
            "pub struct S<T> { next: Option<Box<Self>>, value: T }\n",
        ),
        (
            "pointers",
            "pub struct S<T> { f: fn(&T) -> &T, p: *const T, b: Box<dyn Fn(&T) -> u8 + Send> }\n",
        ),
        (
            "block",
            "pub fn f() {\n    struct S<T> { value: T }\n    let _ = S { value: 1 };\n}\n",
        ),
    ] {
        let out = all(text);
        compile(name, &out);
        // The methods land in one block, not one per kind.
        assert_eq!(out.matches("impl").count(), 1, "{name}: {out}");
    }
}

/// `Default` is asked only of types that depend on a parameter; elsewhere the bound would be a
/// warning (`trivial_bounds`).
#[test]
fn omitted_fields_of_a_generic_struct() {
    let text = "pub struct S<T> { value: T, id: u8, list: Vec<T>, name: String }\n";
    let out = generate(text, Constructor, Some(&["value"]));
    compile("omitted", &out);
    assert!(out.contains("Vec<T>: Default,"), "{out}");
    assert!(!out.contains("u8: Default,"), "{out}");
    let text = "pub struct S<T: ?Sized> { id: u8, value: T }\n";
    compile(
        "omitted-unsized",
        &generate(text, Constructor, Some(&["id"])),
    );
    let text = "pub struct S<T: ?Sized> { id: u8, value: std::sync::Mutex<T> }\n";
    compile(
        "omitted-wrapped",
        &generate(text, Constructor, Some(&["id"])),
    );
    let text = "pub struct S<const N: usize> { bytes: [u8; N], id: u8 }\nimpl<const N: usize> S<N> { pub fn f(&self) where [u8; N]: Default {} }\n";
    let out = generate(text, Constructor, Some(&["id"]));
    compile("omitted-const", &out);
    assert!(out.contains("[u8; N]: Default,"), "{out}");
}
