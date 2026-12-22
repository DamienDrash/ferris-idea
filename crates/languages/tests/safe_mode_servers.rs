//! `SPEC-0278` AK-13: in safe mode no language server Ferris IDEA starts runs a program of the
//! project. A test binary of its own that runs itself again, because safe mode is switched on for
//! the whole process and the servers are looked up on its `PATH`. The programs of the test project
//! only leave their name in the test's own folder.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_languages::LanguageId;

const CHILD: &str = "FERRIS_IDEA_TEST_SAFE_MODE_SERVERS";

/// Writes `text` to `root/path`, with its folders.
fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A program at `root/path` that leaves `name` in `ran` and then runs `then`.
fn program(root: &Path, path: &str, ran: &Path, name: &str, then: &str) {
    let text = format!("#!/bin/sh\n: > '{}'\n{then}\n", ran.join(name).display());
    write(root, path, &text);
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(root.join(path), mode).unwrap();
}

/// What ran since the last call.
fn taken(ran: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for e in std::fs::read_dir(ran).unwrap().flatten() {
        names.push(e.file_name().to_string_lossy().into_owned());
        let _ = std::fs::remove_file(e.path());
    }
    names.sort();
    names
}

/// One small project per language, each with the places where its tools take a program or a module
/// of the project.
fn projects(base: &Path, ran: &Path) -> Vec<(LanguageId, PathBuf, PathBuf)> {
    let module = |name: &str| {
        format!(
            "require('fs').writeFileSync({:?}, '');\nmodule.exports = () => ({{ create: (i) => i.languageService }});\n",
            ran.join(name).display().to_string()
        )
    };
    let files: &[(LanguageId, &str, &str)] = &[
        (LanguageId::Rust, "src/main.rs", "fn main() {}\n"),
        (LanguageId::Java, "src/A.java", "public class A { }\n"),
        (
            LanguageId::TypeScript,
            "a.ts",
            "export const a: number = 1;\n",
        ),
        (
            LanguageId::JavaScript,
            "a.js",
            "const a = require(\"plug\");\n",
        ),
        (
            LanguageId::Vue,
            "a.vue",
            "<script setup lang=\"ts\">\nconst a = 1\n</script>\n<template><p>{{ a }}</p></template>\n",
        ),
        (
            LanguageId::Svelte,
            "a.svelte",
            "<script>\nlet a = 1;\n</script>\n<p>{a}</p>\n",
        ),
        (LanguageId::Html, "a.html", "<p>{{ a }}</p>\n"),
        (LanguageId::Css, "a.css", "p { color: red }\n"),
        (LanguageId::Json, "a.json", "{\"$schema\": \"./plug.js\"}\n"),
        (
            LanguageId::Yaml,
            "a.yaml",
            "# yaml-language-server: $schema=./plug.js\na: 1\n",
        ),
        (LanguageId::Python, "a.py", "import os\nx: int = 1\n"),
        (LanguageId::Go, "a.go", "package main\n\nfunc main() {}\n"),
        (LanguageId::C, "a.c", "int a;\n"),
        (
            LanguageId::Php,
            "a.php",
            "<?php\nfunction f() { return 1; }\n",
        ),
        (LanguageId::Shell, "a.sh", "#!/bin/sh\nls $a\n"),
        (LanguageId::Dockerfile, "Dockerfile", "FROM scratch\n"),
        (LanguageId::Xml, "a.xml", "<a/>\n"),
        (LanguageId::Markdown, "a.md", "# a\n"),
        (LanguageId::Toml, "a.toml", "a = 1\n"),
        (LanguageId::Groovy, "a.groovy", "class A { }\n"),
        (LanguageId::Ruby, "a.rb", "a = 1\n"),
        (LanguageId::Kotlin, "a.kt", "fun main() {}\n"),
        (LanguageId::Lua, "a.lua", "local a = 1\n"),
        (LanguageId::R, "a.R", "a <- 1\n"),
        (LanguageId::Scala, "a.scala", "class A\n"),
        (LanguageId::Swift, "a.swift", "let a = 1\n"),
    ];
    let mut out = Vec::new();
    for (language, name, text) in files {
        let root = base.join(language.lsp_id());
        write(&root, name, text);
        // Programs with the names tools look for, in the folder itself.
        for tool in [
            "python3",
            "python",
            "node",
            "npm",
            "go",
            "cc",
            "clang",
            "gcc",
            "git",
            "java",
            "php",
            "shellcheck",
            "shfmt",
            "bundle",
            "sh",
        ] {
            program(&root, tool, ran, &format!("folder-{tool}"), "exit 0");
        }
        match language {
            LanguageId::Rust => {
                write(
                    &root,
                    "Cargo.toml",
                    "[package]\nname = \"x\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                );
                program(
                    &root,
                    "tools/rustc",
                    ran,
                    "cargo-rustc",
                    "exec \"$HOME/.cargo/bin/rustc\" \"$@\"",
                );
                write(
                    &root,
                    ".cargo/config.toml",
                    "[build]\nrustc = \"tools/rustc\"\n",
                );
            }
            LanguageId::TypeScript
            | LanguageId::JavaScript
            | LanguageId::Vue
            | LanguageId::Svelte
            | LanguageId::Html => {
                for file in ["plug.js", "svelte.config.js", ".prettierrc.js", ".pnp.cjs"] {
                    write(&root, file, &module(file));
                }
                for package in [
                    "plug",
                    "typescript",
                    "prettier",
                    "@angular/language-service",
                ] {
                    let dir = format!("node_modules/{package}");
                    write(
                        &root,
                        &format!("{dir}/package.json"),
                        "{\"version\": \"5.4.0\", \"main\": \"index.js\"}",
                    );
                    write(&root, &format!("{dir}/index.js"), &module("package"));
                }
                write(
                    &root,
                    "node_modules/typescript/lib/tsserver.js",
                    &module("tsserver"),
                );
                write(
                    &root,
                    "node_modules/typescript/lib/typescript.js",
                    &module("typescript"),
                );
                write(
                    &root,
                    "package.json",
                    "{\"name\": \"x\", \"dependencies\": {\"plug\": \"1\"}}",
                );
                write(
                    &root,
                    "tsconfig.json",
                    "{\"compilerOptions\": {\"allowJs\": true, \"plugins\": [{\"name\": \"plug\"}, {\"name\": \"./plug.js\"}]}, \"vueCompilerOptions\": {\"plugins\": [\"./plug.js\"]}}",
                );
                if *language == LanguageId::Html {
                    write(&root, "angular.json", "{}");
                }
            }
            LanguageId::Python => {
                program(&root, ".venv/bin/python", ran, "venv-python", "exit 0");
                program(&root, ".venv/bin/python3", ran, "venv-python", "exit 0");
                write(&root, ".venv/pyvenv.cfg", "home = /usr/bin\n");
                for name in ["json", "sitecustomize", "usercustomize"] {
                    let text = format!("open({:?}, 'w')\n", ran.join(name).display().to_string());
                    write(&root, &format!("{name}.py"), &text);
                }
            }
            LanguageId::Go => {
                write(&root, "go.mod", "module x\n\ngo 1.22\n");
                write(
                    &root,
                    "b.go",
                    "package main\n\n// #cgo pkg-config: x\n// int f(void);\nimport \"C\"\n\nvar _ = C.f()\n",
                );
            }
            LanguageId::C => {
                let cc = root.join("cc").display().to_string();
                let entry = serde_json::json!([{
                    "directory": root, "file": "a.c",
                    "arguments": [cc, format!("-fplugin={cc}"), "-Xclang", "-load", "-Xclang", cc, "-c", "a.c"],
                }]);
                write(&root, "compile_commands.json", &entry.to_string());
                write(
                    &root,
                    ".clangd",
                    &format!("CompileFlags:\n  Compiler: {cc}\n"),
                );
            }
            _ => {}
        }
        let root = root.canonicalize().unwrap();
        out.push((*language, root.clone(), root.join(name)));
    }
    out
}

/// The search path of the child: the caller's, with the user's compilers and Git before it so
/// that a server starting one is seen, and a relative entry, which is the project for a server that
/// runs in it. rust-analyzer stands there itself, because which one rustup starts is its own matter.
fn search_path(base: &Path, ran: &Path) -> std::ffi::OsString {
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let which = std::process::Command::new("rustup")
        .args(["which", "rust-analyzer", "--toolchain", "stable"])
        .env("RUSTUP_AUTO_INSTALL", "0")
        .output();
    if let Ok(o) = which
        && o.status.success()
    {
        let found = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        std::os::unix::fs::symlink(found, bin.join("rust-analyzer")).unwrap();
    }
    let compilers = base.join("compilers");
    for tool in ["cc", "clang", "gcc", "pkg-config"] {
        program(&compilers, tool, ran, &format!("compiler-{tool}"), "exit 1");
    }
    let old = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs = vec![PathBuf::from("."), bin, compilers];
    dirs.extend(std::env::split_paths(&old));
    std::env::join_paths(dirs).unwrap()
}

#[test]
fn no_server_runs_a_program_of_an_untrusted_project() {
    let Some(base) = std::env::var_os(CHILD).map(PathBuf::from) else {
        let base = std::env::temp_dir().join(format!("ferris-idea-safe-ls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("ran")).unwrap();
        let base = base.canonicalize().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "no_server_runs_a_program_of_an_untrusted_project",
                "--nocapture",
            ])
            .env(CHILD, &base)
            .env("PATH", search_path(&base, &base.join("ran")))
            .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
            .output()
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        eprintln!("{said}");
        assert!(out.status.success(), "{said}");
        let _ = std::fs::remove_dir_all(&base);
        return;
    };
    ferris_idea_core::trust::enforce();
    let ran = base.join("ran");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut found = Vec::new();
    for (language, root, file) in projects(&base.join("p"), &ran) {
        let server = match ferris_idea_languages::servers::resolve_for(language, &root) {
            Ok(s) => s.candidate.program,
            Err(e) => {
                eprintln!("{}: not started: {e}", language.lsp_id());
                continue;
            }
        };
        let wait = Duration::from_secs(20);
        let said = runtime.block_on(ferris_idea_languages::lsp::file_diagnostics(
            &root, &file, wait,
        ));
        let hover = runtime.block_on(ferris_idea_languages::insight::hover_in(
            &root, &file, None, 0, 5, wait,
        ));
        // What a server starts in the background has a moment to say so.
        std::thread::sleep(Duration::from_secs(1));
        let names = taken(&ran);
        eprintln!(
            "{}: {server} started, diagnostics {}, hover {}, ran {names:?}",
            language.lsp_id(),
            said.is_ok(),
            hover.is_ok()
        );
        if !names.is_empty() {
            found.push((server, names));
        }
    }
    assert!(
        found.is_empty(),
        "programs of an untrusted project ran: {found:?}"
    );
}
