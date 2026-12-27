//! Embeds `Info.plist` into the macOS binary, so the menu bar and the Dock name the application
//! "Ferris IDEA" although it runs without an app bundle (`SPEC-0124` behaviour 1), and the
//! program's icon into the Windows binary, where Explorer, the taskbar and the title bar show it.

mod icon_resource;

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=Info.plist");
    println!("cargo:rerun-if-changed=icon_resource.rs");
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => println!(
            "cargo:rustc-link-arg-bin=ferris-idea=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            here.join("Info.plist").display()
        ),
        Ok("windows") => windows_icon(&here),
        _ => {}
    }
}

/// Links the icon; the linker takes a compiled resource like an object file.
fn windows_icon(here: &Path) {
    let ico = here.join("../../packaging/icons/windows/ferris-idea.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let bytes = std::fs::read(&ico).expect("packaging/icons/windows/ferris-idea.ico is there");
    let res = icon_resource::from_ico(&bytes).expect("ferris-idea.ico is a whole icon file");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let out = out.join("ferris-idea-icon.res");
    std::fs::write(&out, res).expect("the icon's resource can be written");
    println!("cargo:rustc-link-arg-bin=ferris-idea={}", out.display());
}
