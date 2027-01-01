### Why there is no language server, and how the Python interpreter was chosen, as other crates say it (SPEC-0369 behaviour 14).
### needs native review

said-lang-none = няма използваем езиков сървър за { $a }
said-lang-none-of = Няма езиков сървър за { $a }: { $b }
said-lang-missing-for = { $a }: { $b } липсва (инсталиране: { $c })
said-lang-missing = { $a } липсва (инсталиране: { $b })
said-lang-no-start = езиковият сървър `{ $a }` не можа да се стартира: { $b }
said-lang-silent = езиковият сървър не отговори в рамките на { $a } сек.
said-lang-stopped = езиковият сървър спря
said-lang-stopped-why = езиковият сървър спря: { $a }
said-python-settings = избран в настройките
said-python-venv-active = активна виртуална среда (VIRTUAL_ENV)
said-python-venv-project = виртуална среда в проекта
said-python-version-file = .python-version изисква { $a }
said-python-conda = активна среда на conda (CONDA_PREFIX)
said-python-path = първият интерпретатор в PATH
said-python-pyenv = най-новата версия на pyenv
said-python-too-old = избраният интерпретатор ({ $a }) не отговаря на requires-python { $b }
said-python-version-later = версията на избрания интерпретатор става известна едва след стартирането му
said-python-no-env = избраният интерпретатор не е среда; инсталираните пакети не се проверяват
said-lang-install-ts = { $a } (TypeScript 7 идва със собствен езиков сървър)
said-lang-install-clangd = инсталирайте clangd (инструментите за команден ред на Xcode, `brew install llvm` или пакета clangd на дистрибуцията)
said-lang-install-groovy = изградете { $a } и поставете стартов скрипт `groovy-language-server` в PATH
said-lang-install-jdtls = инсталирайте Eclipse JDT Language Server (`brew install jdtls` или пакета на дистрибуцията; нужен е JDK, за който е изграден)
said-lang-install-taplo = npm install -g @taplo/cli (или cargo install taplo-cli --features lsp)
said-lang-install-swift = инсталирайте Xcode или инструментите на Swift (swift.org), които включват sourcekit-lsp
said-lang-install-download = изтеглете { $a } от { $b }
said-lang-install-lemminx = изтеглете изпълнимия файл lemminx от изданията на vscode-xml (github.com/redhat-developer/vscode-xml)
said-lang-install-r = инсталирайте R и пакета languageserver (install.packages("languageserver"))
