### Why there is no language server, and how the Python interpreter was chosen, as other crates say it (SPEC-0369 behaviour 14).
### needs native review

said-lang-none = kein nutzbarer Sprachserver für { $a }
said-lang-none-of = Kein Sprachserver für { $a }: { $b }
said-lang-missing-for = { $a }: { $b } nicht gefunden (installieren: { $c })
said-lang-missing = { $a } nicht gefunden (installieren: { $b })
said-lang-no-start = Sprachserver `{ $a }` ließ sich nicht starten: { $b }
said-lang-silent = der Sprachserver hat nicht innerhalb von { $a } s geantwortet
said-lang-stopped = der Sprachserver wurde beendet
said-lang-stopped-why = der Sprachserver wurde beendet: { $a }
said-python-settings = in den Einstellungen gewählt
said-python-venv-active = aktive virtuelle Umgebung (VIRTUAL_ENV)
said-python-venv-project = virtuelle Umgebung im Projekt
said-python-version-file = .python-version verlangt { $a }
said-python-conda = aktive Conda-Umgebung (CONDA_PREFIX)
said-python-path = erster Interpreter im PATH
said-python-pyenv = neueste pyenv-Version
said-python-too-old = der gewählte Interpreter ({ $a }) erfüllt requires-python { $b } nicht
said-python-version-later = die Version des gewählten Interpreters ist erst nach seinem Start bekannt
said-python-no-env = der gewählte Interpreter ist keine Umgebung; installierte Pakete werden nicht geprüft
said-lang-install-ts = { $a } (TypeScript 7 bringt einen eigenen Sprachserver mit)
said-lang-install-clangd = clangd installieren (Xcode Command Line Tools, `brew install llvm` oder das clangd-Paket der Distribution)
said-lang-install-groovy = { $a } bauen und ein Startskript `groovy-language-server` in den PATH legen
said-lang-install-jdtls = Eclipse JDT Language Server installieren (`brew install jdtls` oder das Paket der Distribution; braucht das JDK, für das er gebaut wurde)
said-lang-install-taplo = npm install -g @taplo/cli (oder cargo install taplo-cli --features lsp)
said-lang-install-swift = Xcode oder die Swift-Toolchain (swift.org) installieren, sie bringen sourcekit-lsp mit
said-lang-install-download = { $a } von { $b } herunterladen
said-lang-install-lemminx = das lemminx-Programm aus den Releases von vscode-xml herunterladen (github.com/redhat-developer/vscode-xml)
said-lang-install-r = R und das Paket languageserver installieren (install.packages("languageserver"))
