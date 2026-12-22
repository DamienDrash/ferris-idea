//! Language servers in safe mode (`SPEC-0278` AK-5).

use super::*;
use std::os::unix::fs::PermissionsExt;

fn program(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// SPEC-0291 AK-2e (v7): typescript-language-server is asked for the types of fields and the values
/// of enum members, for both languages, and for no kind beyond those of behaviours 1 and 2b.
#[test]
fn typescript_hint_settings() {
    let base = std::env::temp_dir().join(format!("ferris-idea-ts-hints-{}", std::process::id()));
    let bin = base.join("bin");
    let root = base.join("project");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    let path = bin.clone().into_os_string();
    program(&bin, "typescript-language-server");
    let ts = resolve_for_mode(&path, LanguageId::TypeScript, &root, false).unwrap();
    let settings = ts.settings(&root);
    for language in ["typescript", "javascript"] {
        let hints = settings[language]["inlayHints"].as_object().unwrap();
        assert_eq!(hints["includeInlayPropertyDeclarationTypeHints"], true);
        assert_eq!(hints["includeInlayEnumMemberValueHints"], true);
        let mut keys: Vec<&str> = hints.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "includeInlayEnumMemberValueHints",
                "includeInlayFunctionLikeReturnTypeHints",
                "includeInlayParameterNameHints",
                "includeInlayParameterNameHintsWhenArgumentMatchesName",
                "includeInlayPropertyDeclarationTypeHints",
                "includeInlayVariableTypeHints",
                "includeInlayVariableTypeHintsWhenTypeMatchesName",
            ]
        );
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Every server Ferris IDEA knows.
fn all_programs() -> Vec<&'static str> {
    let mut all = vec![ANGULAR.program];
    for language in LanguageId::ALL {
        all.extend(candidates(language).iter().map(|c| c.program));
    }
    all.sort_unstable();
    all.dedup();
    all
}

/// SPEC-0278 v7 AK-5: the servers that start in safe mode are exactly these; every other one of
/// the registry has its reason, and one nobody has checked does not start.
#[test]
fn only_checked_servers_start_in_safe_mode() {
    let starting: Vec<&str> = all_programs()
        .into_iter()
        .filter(|p| safe_mode(p).0 != SafeMode::NotStarted)
        .collect();
    assert_eq!(
        starting,
        [
            "bash-language-server",
            "clangd",
            "docker-langserver",
            "gopls",
            "intelephense",
            "lemminx",
            "marksman",
            "pyright-langserver",
            "taplo",
            "tsc",
            "typescript-language-server",
            "vscode-css-language-server",
            "vscode-html-language-server",
            "vscode-json-language-server",
            "vtsls",
            "yaml-language-server",
        ]
    );
    let unknown = safe_mode("a-server-added-later");
    assert_eq!(unknown.0, SafeMode::NotStarted);
    for program in all_programs() {
        let (mode, why) = safe_mode(program);
        assert_eq!(mode == SafeMode::NotStarted, why.is_some(), "{program}");
        assert_ne!(
            why, unknown.1,
            "{program} is not in the list of checked servers"
        );
    }
}

/// SPEC-0278 v7 AK-5: with every server installed, each language gets one that may start or the
/// reason, also when somebody else built the server to start.
#[test]
fn servers_in_safe_mode() {
    let base = std::env::temp_dir().join(format!("ferris-idea-safe-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (bin, root) = (base.join("bin"), base.join("project"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    let path = std::env::join_paths([&bin]).unwrap();
    for name in all_programs() {
        if !matches!(name, "typescript-language-server" | "tsc" | "vtsls") {
            program(&bin, name);
        }
    }
    let why = |language| {
        resolve_for_mode(&path, language, &root, true)
            .unwrap_err()
            .to_string()
    };
    for (language, name) in [
        (LanguageId::Rust, "rust-analyzer"),
        (LanguageId::Java, "jdtls"),
        (LanguageId::Kotlin, "kotlin-language-server"),
        (LanguageId::Groovy, "groovy-language-server"),
        (LanguageId::Vue, "vue-language-server"),
        (LanguageId::Svelte, "svelteserver"),
        (LanguageId::Ruby, "solargraph"),
        (LanguageId::Scala, "metals"),
        (LanguageId::Swift, "sourcekit-lsp"),
        (LanguageId::Lua, "lua-language-server"),
        (LanguageId::R, "R"),
    ] {
        let err = why(language);
        assert!(
            err.contains(&format!("{name} is not started in safe mode: ")),
            "{err}"
        );
        assert!(err.contains("(trust the project to use it)"), "{err}");
        let full = resolve_for_mode(&path, language, &root, false).unwrap();
        assert!(!full.safe && full.may_run_commands(), "{name}");
        assert_eq!(full.working_folder(&root), root);
    }
    let mut built = resolve_for_mode(&path, LanguageId::Rust, &root, false).unwrap();
    built.safe = true;
    let err = built.spawn(&root).err().unwrap().to_string();
    assert!(err.contains("not started in safe mode"), "{err}");

    // Angular templates go to the HTML server.
    std::fs::write(root.join("angular.json"), "{}").unwrap();
    let html = |safe| resolve_for_mode(&path, LanguageId::Html, &root, safe).unwrap();
    assert_eq!(html(true).candidate.program, "vscode-html-language-server");
    let ng = html(false);
    assert_eq!(ng.candidate.program, "ngserver");
    assert!(ng.extra_args[1].starts_with(&root.display().to_string()));

    // Python: pyright instead of basedpyright, with a Python outside the project.
    let py = resolve_for_mode(&path, LanguageId::Python, &root, true).unwrap();
    assert_eq!(py.candidate.program, "pyright-langserver");
    assert_eq!(py.settings(&root), serde_json::json!({"python": {}}));
    let python = program(&bin, "python3");
    assert_eq!(
        py.settings(&root)["python"]["pythonPath"],
        python.display().to_string()
    );
    assert_eq!(
        serde_json::to_value(&py).unwrap()["safe_mode"],
        serde_json::json!(true)
    );

    // Go: nothing beside the Go command; no command of the server either.
    let go = resolve_for_mode(&path, LanguageId::Go, &root, true).unwrap();
    let vars = go.environment();
    for wanted in [
        ("CGO_ENABLED", "0"),
        ("GOTOOLCHAIN", "local"),
        ("GOPROXY", "off"),
        ("GOVCS", "*:off"),
        ("GOFLAGS", "-buildvcs=false"),
        ("GOPACKAGESDRIVER", "off"),
    ] {
        assert!(
            vars.iter().any(|(k, v)| (*k, v.as_str()) == wanted),
            "{vars:?}"
        );
    }
    assert!(!go.may_run_commands());
    let full = resolve_for_mode(&path, LanguageId::Go, &root, false).unwrap();
    assert!(full.environment().is_empty() && full.may_run_commands());

    // Shell: its tools by full path, or none.
    let sh = resolve_for_mode(&path, LanguageId::Shell, &root, true).unwrap();
    let shellcheck = |r: &Resolved| {
        let vars = r.environment();
        let found = vars.iter().find(|(k, _)| *k == "SHELLCHECK_PATH");
        found.map(|(_, v)| v.clone())
    };
    assert_eq!(shellcheck(&sh).as_deref(), Some(""));
    let tool = program(&bin, "shellcheck");
    assert_eq!(shellcheck(&sh), Some(tool.display().to_string()));

    // The overview says what each server does in safe mode.
    let rust = overview()
        .into_iter()
        .find(|l| l.language == "rust")
        .unwrap();
    assert_eq!(rust.candidates[0].safe_mode, SafeMode::NotStarted);
    let _ = std::fs::remove_dir_all(&base);
}

/// SPEC-0278 v7 AK-5: typescript-language-server starts only with a TypeScript of its own and from
/// version 3 on; else vtsls does.
#[test]
fn typescript_in_safe_mode() {
    let base = std::env::temp_dir().join(format!("ferris-idea-safe-ts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, modules) = (base.join("project"), base.join("lib/node_modules"));
    let server = modules.join("typescript-language-server");
    for dir in [root.clone(), server.clone(), modules.join("typescript/lib")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    program(&server, "typescript-language-server");
    let path = std::env::join_paths([&server]).unwrap();
    let found = || resolve_for_mode(&path, LanguageId::TypeScript, &root, true);
    let version = |v: &str| {
        let text = format!("{{\"version\": \"{v}\"}}");
        std::fs::write(server.join("package.json"), text).unwrap();
    };
    version("5.1.0");
    let err = found().unwrap_err().to_string();
    assert!(err.contains("no TypeScript is installed with it"), "{err}");
    std::fs::write(modules.join("typescript/lib/tsserver.js"), "").unwrap();
    version("2.3.0");
    assert!(found().is_err());
    version("5.1.0");
    let ts = found().unwrap();
    assert_eq!(ts.candidate.program, "typescript-language-server");
    let options = ts.initialization_options(&root);
    let lib = modules.canonicalize().unwrap().join("typescript/lib");
    assert_eq!(options["tsserver"]["path"], lib.display().to_string());
    assert_eq!(options["disableAutomaticTypingAcquisition"], true);
    std::fs::remove_file(server.join("package.json")).unwrap();
    program(&server, "vtsls");
    let ts = found().unwrap();
    assert_eq!(ts.candidate.program, "vtsls");
    let settings = ts.settings(&root);
    assert_eq!(
        settings["typescript"]["disableAutomaticTypeAcquisition"],
        true
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// SPEC-0278 v7 behaviour 9a: neither the search nor the server goes through a relative folder or
/// one of the project, and the server does not run in the project.
#[test]
fn the_search_path_and_folder_in_safe_mode() {
    let base = std::env::temp_dir().join(format!("ferris-idea-safe-path-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (bin, root) = (base.join("bin"), base.join("project"));
    let inside = root.join("tools");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&inside).unwrap();
    std::os::unix::fs::symlink(&inside, base.join("link")).unwrap();
    program(&inside, "clangd");
    let dirs = [
        PathBuf::from("."),
        inside.clone(),
        base.join("link"),
        bin.clone(),
    ];
    let path = std::env::join_paths(&dirs).unwrap();
    assert!(resolve_for_mode(&path, LanguageId::C, &root, true).is_err());
    let own = program(&bin, "clangd");
    let safe = resolve_for_mode(&path, LanguageId::C, &root, true).unwrap();
    assert_eq!(safe.command, own);
    assert_eq!(safe.path.as_deref(), bin.to_str());
    assert_eq!(safe.working_folder(&root), Path::new("/"));
    let full = resolve_for_mode(&path, LanguageId::C, &root, false).unwrap();
    assert_eq!((full.command, full.path), (inside.join("clangd"), None));
    let _ = std::fs::remove_dir_all(&base);
}

/// SPEC-0042 v28 AK-55 (behaviour 17a): in a project of the reference IDE without a build file
/// jdtls gets the modules' source and test folders as `sourcePaths` and, in a trusted project
/// only, the jars of the libraries as `referencedLibraries` (inside the project and in the local
/// Maven repository; a jar outside both, a missing one and another macro left out).
#[test]
fn jdtls_gets_the_folders_and_libraries_of_an_idea_project() {
    let base = std::env::temp_dir().join(format!("ferris-idea-idea-libs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (bin, root, repo) = (base.join("bin"), base.join("p"), base.join("m2"));
    for d in [
        bin.clone(),
        root.join(".idea/libraries"),
        root.join("core/src/core"),
        root.join("core/test"),
        root.join("app/src"),
        root.join("lib"),
        repo.join("org/x/1"),
    ] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(root.join("lib/textpad.jar"), b"PK").unwrap();
    std::fs::write(root.join("lib/own.jar"), b"PK").unwrap();
    std::fs::write(repo.join("org/x/1/x-1.jar"), b"PK").unwrap();
    std::fs::write(base.join("outside.jar"), b"PK").unwrap();
    std::fs::write(
        root.join(".idea/modules.xml"),
        r#"<project version="4"><component name="ProjectModuleManager"><modules>
<module fileurl="file://$PROJECT_DIR$/core/core.iml" filepath="$PROJECT_DIR$/core/core.iml" />
<module fileurl="file://$PROJECT_DIR$/app/app.iml" filepath="$PROJECT_DIR$/app/app.iml" />
</modules></component></project>"#,
    )
    .unwrap();
    std::fs::write(
        root.join("core/core.iml"),
        r#"<module type="JAVA_MODULE" version="4"><component name="NewModuleRootManager" inherit-compiler-output="true">
<content url="file://$MODULE_DIR$"><sourceFolder url="file://$MODULE_DIR$/src" isTestSource="false" /><sourceFolder url="file://$MODULE_DIR$/test" isTestSource="true" /><sourceFolder url="file://$MODULE_DIR$/gone" isTestSource="false" /></content>
<orderEntry type="inheritedJdk" /><orderEntry type="sourceFolder" forTests="false" />
<orderEntry type="library" name="textpad" level="project" />
<orderEntry type="module-library"><library><CLASSES><root url="jar://$MODULE_DIR$/../lib/own.jar!/" /></CLASSES></library></orderEntry>
</component></module>"#,
    )
    .unwrap();
    std::fs::write(
        root.join("app/app.iml"),
        r#"<module type="JAVA_MODULE" version="4"><component name="NewModuleRootManager" inherit-compiler-output="true">
<content url="file://$MODULE_DIR$"><sourceFolder url="file://$MODULE_DIR$/src" isTestSource="false" /></content>
<orderEntry type="inheritedJdk" /><orderEntry type="module" module-name="core" />
</component></module>"#,
    )
    .unwrap();
    let outside = base.join("outside.jar").display().to_string();
    std::fs::write(
        root.join(".idea/libraries/textpad.xml"),
        format!(
            r#"<component name="libraryTable"><library name="textpad"><CLASSES>
<root url="jar://$PROJECT_DIR$/lib/textpad.jar!/" />
<root url="jar://$PROJECT_DIR$/lib/missing.jar!/" />
<root url="jar://$MAVEN_REPOSITORY$/org/x/1/x-1.jar!/" />
<root url="jar://$USER_HOME$/y.jar!/" />
<root url="jar://{outside}!/" />
</CLASSES></library></component>"#
        ),
    )
    .unwrap();
    let path = std::env::join_paths([&bin]).unwrap();
    program(&bin, "jdtls");
    let full = resolve_for_mode(&path, LanguageId::Java, &root, false).unwrap();
    let java = &full.initialization_options_with(&root, Some(repo.clone()))["settings"]["java"];
    assert_eq!(
        java["project"]["sourcePaths"],
        serde_json::json!(["core/src", "core/test", "app/src"])
    );
    let lib = |p: PathBuf| p.display().to_string();
    assert_eq!(
        java["project"]["referencedLibraries"],
        serde_json::json!([
            lib(root.join("lib/own.jar")),
            lib(root.join("lib/textpad.jar")),
            lib(repo.join("org/x/1/x-1.jar")),
        ])
        .as_array()
        .map(|a| {
            let mut v: Vec<String> = a.iter().map(|s| s.as_str().unwrap().to_owned()).collect();
            v.sort();
            serde_json::json!(v)
        })
        .unwrap()
    );
    // Without the Maven repository its jar is left out.
    let java = &full.initialization_options_with(&root, None)["settings"]["java"];
    assert_eq!(
        java["project"]["referencedLibraries"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    // Safe mode: jdtls does not start (SPEC-0278 v7 behaviour 9).
    assert!(resolve_for_mode(&path, LanguageId::Java, &root, true).is_err());
    // A build file wins: neither.
    std::fs::write(root.join("pom.xml"), "<project/>").unwrap();
    assert!(crate::java_roots::referenced_libraries(&root, None).is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

/// jdtls and kotlin-language-server in a trusted project: no Eclipse files in the project
/// (`SPEC-0048` v5 behaviour 13), the inferred source roots (`SPEC-0042` v8 behaviour 17), and
/// parameter names asked for (`SPEC-0291` v5 AK-2d); rust-analyzer's reference lenses (`SPEC-0292`
/// v8 behaviour 11) and nothing else.
#[test]
fn options_in_a_trusted_project() {
    let base = std::env::temp_dir().join(format!("ferris-idea-full-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (bin, root) = (base.join("bin"), base.join("project"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(root.join("src/main/java")).unwrap();
    let path = std::env::join_paths([&bin]).unwrap();
    for name in ["rust-analyzer", "jdtls", "kotlin-language-server"] {
        program(&bin, name);
    }
    let rust = resolve_for_mode(&path, LanguageId::Rust, &root, false).unwrap();
    let o = rust.initialization_options(Path::new("/nonexistent"));
    assert_eq!(o["lens"]["references"]["adt"]["enable"], true);
    assert_eq!(o["lens"]["references"]["method"]["enable"], true);
    assert!(o["procMacro"].is_null() && o["cargo"].is_null(), "{o}");
    assert_eq!(rust.settings(&root)["rust-analyzer"], o);
    let java = resolve_for_mode(&path, LanguageId::Java, &root, false).unwrap();
    let o = &java.initialization_options(&root)["settings"]["java"];
    assert_eq!(o["import"]["generatesMetadataFilesAtProjectRoot"], false);
    assert_eq!(o["signatureHelp"]["enabled"], true);
    assert_eq!(
        o["project"]["sourcePaths"],
        serde_json::json!(["src/main/java"])
    );
    let none = java.initialization_options(Path::new("/nonexistent"));
    assert!(
        none["settings"]["java"]["project"].is_null(),
        "no roots without Java files"
    );
    let kt = resolve_for_mode(&path, LanguageId::Kotlin, &root, false).unwrap();
    let hints = &kt.settings(&root)["kotlin"]["inlayHints"];
    assert_eq!(hints["parameterHints"], true);
    assert_eq!(hints["typeHints"], false);
    assert_eq!(hints["chainedHints"], false);
    let _ = std::fs::remove_dir_all(&base);
}

/// Ruby: through Bundler in a trusted project (`SPEC-0185` behaviour 8), not at all in safe mode.
#[test]
fn ruby_in_both_modes() {
    let base = std::env::temp_dir().join(format!("ferris-idea-safe-rb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (rb, root) = (base.join("rb"), base.join("project"));
    std::fs::create_dir_all(&rb).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    for name in ["bundle", "ruby-lsp", "solargraph"] {
        program(&rb, name);
    }
    std::fs::write(root.join("Gemfile"), "gem 'ruby-lsp'\n").unwrap();
    std::fs::write(
        root.join("Gemfile.lock"),
        "GEM\n  remote: https://rubygems.org/\n  specs:\n    ruby-lsp (0.20.0)\n\nBUNDLED WITH\n   2.5.22\n",
    )
    .unwrap();
    let search = ferris_idea_core::RubySearch {
        root: root.clone(),
        path_var: Some(std::env::join_paths([&rb]).unwrap()),
        ..Default::default()
    };
    assert_eq!(resolve_ruby(&search).unwrap().args()[0], "exec");
    let err = resolve_ruby_mode(&search, true).unwrap_err().to_string();
    assert!(
        err.contains("ruby-lsp is not started in safe mode"),
        "{err}"
    );
    assert!(
        err.contains("solargraph is not started in safe mode"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// SPEC-0278 v7 behaviour 9b: a code action whose server may not carry out commands is refused
/// before the server hears of it.
#[tokio::test(start_paused = true)]
async fn a_command_is_refused_in_safe_mode() {
    let (client_out, server_in) = tokio::io::duplex(1 << 16);
    let (_server_out, client_in) = tokio::io::duplex(1 << 16);
    let none = None::<tokio::io::DuplexStream>;
    let client = crate::lsp::LspClient::new(client_in, client_out, none);
    let mut o = crate::insight::Opened::over(client, Path::new("/p/a.go"), "package a\n");
    o.may_run_commands = false;
    let action = serde_json::json!({"title": "Run tests", "command": {"command": "x"}});
    let err = crate::actions::action_edits(&mut o, &action, "Run tests")
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("not carried out in safe mode"), "{err}");
    let mut server_in = server_in;
    let heard = tokio::io::AsyncReadExt::read_u8(&mut server_in);
    let heard = tokio::time::timeout(std::time::Duration::from_secs(1), heard).await;
    assert!(heard.is_err(), "the server was asked: {heard:?}");
}
