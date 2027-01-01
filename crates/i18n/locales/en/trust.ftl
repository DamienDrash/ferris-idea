### The trust question and what the window says in safe mode (SPEC-0278 behaviours 2, 3, 5 and 7).
### protected: bundled texts only

trust-question = Do you trust the project “{ $name }”?
trust-why = If you trust it, Ferris IDEA may start programs from this folder, some of them by itself and without asking again. Language servers restart with all their functions, and build files may be run to read the project. All these programs can read, change and delete your files. Trust only folders whose origin you know.
trust-found = Found here:
trust-found-nothing = No build files or run configurations were found yet; ones added later may run too.
trust-safe-mode = In safe mode you can read, search, edit and save. Ferris IDEA starts no program of the project and Git changes nothing. Commands you type in the Terminal still run. You can trust the project later.
trust-open-safe = Open in Safe Mode
trust-stay-safe = Stay in Safe Mode
trust-folder = Trust Every Project in “{ $name }”
trust-project = Trust Project
trust-dont-open = Don’t Open
trust-done = { $path } is trusted now. Ferris IDEA may start its programs, language and build tools. What was refused before was not repeated
trust-done-folder = Every project in { $path } is trusted now, also ones added later. Ferris IDEA may start their programs
trust-not-kept = The project stays in safe mode: your answer could not be saved ({ $why })
trust-no-folder = The project stays in safe mode: Ferris IDEA has no settings folder to keep your answer in
trust-banner = Safe mode: you can read, edit and save. Until you trust this project, Ferris IDEA starts none of its programs and Git changes nothing.
trust-banner-short = Safe mode: programs and Git changes are off
# The title is the one Find Action lists.
trust-by-key = { $key }, then “{ $title }”
trust-refused = Not started: this project is in safe mode, so Ferris IDEA starts none of its programs
trust-refused-git = Not done: this project is in safe mode, so Git changes nothing here. Git could start programs that the project names. Your files are as they were
trust-held = Held back: this project is in safe mode
trust-held-start = Ferris IDEA starts none of its programs
trust-held-git = Git changes nothing here
trust-held-commit = Safe mode: Git changes nothing here, so commit and rollback are held back.

trust-runs-cargo = programs that run while the project is built or checked, its own and those of its dependencies (build scripts, macros)
trust-runs-build-rs = a program that runs while the project is built or checked
trust-runs-cargo-config = programs that Cargo and rust-analyzer start
trust-runs-toolchain = the Rust compiler named here, which may come from a folder
trust-runs-gradle = Gradle runs this file as a program when it reads the project
trust-runs-gradlew = a script that downloads Gradle and starts it
trust-runs-maven = Maven may start plugins named here when it looks up the libraries
trust-runs-mvnw = a script that downloads Maven and starts it
trust-runs-sbt = sbt runs this file as a program when it reads the project
trust-runs-swift = Swift runs this file as a program when it reads the project
trust-runs-bundler = Ruby programs that Bundler runs
trust-runs-r = R runs this file when it starts in the project
trust-runs-npm = scripts that npm runs
trust-runs-svelte = a script that the Svelte language server runs
trust-runs-processors = programs that Java runs while it compiles
trust-runs-node = ESLint, Prettier and TypeScript of the project
trust-runs-python = the Python of the project
trust-runs-setup-py = a program that runs when the project is installed or packaged
trust-runs-run = run configurations
trust-runs-gates = checks that start programs
trust-runs-lua = plugins that the Lua language server runs

## The button of an answer that only trust can change
answer-trust = Trust Project…
