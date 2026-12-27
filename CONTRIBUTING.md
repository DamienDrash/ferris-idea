# Contributing

Ferris IDEA has stricter rules than most projects, because it rebuilds the *functional scope* of a
proprietary product from observation and open sources. Read
[`docs/legal/RESEARCH_BOUNDARIES.md`](docs/legal/RESEARCH_BOUNDARIES.md) before anything else.
Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## What you can do today

- **Report a bug or ask a question:** open an issue; forms exist for both.
- **Send a reproduction:** a minimal project or request that shows a problem is the most useful
  thing you can give.
- **Report a hand-test result:** say which feature row or hand test you ran, on which system and
  commit, and what happened.
- **Report a security problem privately:** [SECURITY.md](SECURITY.md). Never in a public issue.
- **Translate the documentation** into your language, or improve a translation:
  [Translations](#translations).

Do not attach code, help texts, icons or screenshots of other products to an issue.

## Before your first pull request

Code from outside the project is merged only after you have accepted the
[Contributor License Agreement](docs/legal/CLA.md) ([Licensing of contributions](#licensing-of-contributions))
and the checks of your pull request have passed. A pull request from a fork runs the public CI only
after a maintainer approved the run.

## The rules

1. **Never** add code, decompiled output, icons, images, fonts, color themes,
   help texts or screenshots from proprietary JetBrains products, or from
   anything else whose license you have not checked. Apache-2.0 material from
   `intellij-community` is allowed under rule 8.
2. Code is written against a specification in `docs/specifications/`. If none
   exists, write the spec first (separate commit, prefix `spec:`).
3. Every spec statement names its source type (`GEN`, `STD`, `OSS`, `DOC`, `OBS`).
4. Commits are prefixed by role: `obs:`, `spec:`, `impl:`, or `docs:`, `ci:`,
   `chore:` for everything else. One role per commit.
5. Each module names the spec it implements; each acceptance criterion is
   mapped to a test in `docs/specifications/TRACEABILITY.md` (new rows as fragments, rule 10).
6. Dependencies must pass `cargo deny check licenses`: the allow-list in `deny.toml` holds
   permissive licenses plus MPL-2.0 and three narrow exceptions.
7. Public-facing text follows [`docs/design/`](docs/design/README.md): English, the
   status words *Works / Experimental / In progress / Planned / Not planned*, no
   unsupported claims, real screenshots only. Run `scripts/check-docs.sh`.
8. Material ported from `JetBrains/intellij-community` (Apache-2.0) follows
   [`docs/legal/APACHE_PORTING.md`](docs/legal/APACHE_PORTING.md).
9. A user-visible change adds its lines as `changelog.d/<PR number>.md`, not in `CHANGELOG.md`
   ([changelog.d/README.md](changelog.d/README.md)).
10. Shared lists are not edited by parallel pull requests
   ([ADR-0035](docs/adr/0035-tool-registry-and-number-reservations.md)): a new MCP tool module
   keeps its router, its rows of the effects table and its open-files entries in its own file;
   traceability rows go to
   [`docs/specifications/traceability.d/`](docs/specifications/traceability.d/README.md); a new
   specification or ADR number is reserved first in
   [`docs/specifications/RESERVED.md`](docs/specifications/RESERVED.md)
   (`scripts/spec-number.sh next` prints the next free one).

## Build from source

Requirements: `git`, and the stable Rust toolchain with `rustfmt` and `clippy`, Rust 1.100 or newer,
installed with [rustup](https://rustup.rs). The checkout's `rust-toolchain.toml` names that
toolchain; `rustup toolchain install` in the checkout installs or updates it. On macOS, the Xcode
command line tools (`xcode-select --install`). On Linux (Debian and Ubuntu package names): a C and
C++ compiler and `pkg-config`, because SQLite and DuckDB are compiled from their bundled sources;
the OpenSSL headers; and the libraries the window toolkit needs:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

On 64-bit ARM Linux also `lld`: the checkout's `.cargo/config.toml` links with it there, because
GNU ld cannot link the debug build on that architecture. To open the window, Linux needs a Vulkan
driver; without a graphics driver that brings one, Mesa's software driver works
(`mesa-vulkan-drivers`).

Clone the repository with `git clone` and the URL GitHub shows under **Code**, then `cd` into the
new folder. In that checkout:

1. Build: `cargo build -p ferris-idea` (a cold debug build of a fresh clone took 7 min 7 s on an
   Apple Silicon Mac, measured once).
2. Check: `target/debug/ferris-idea --version`
3. Open the window: `target/debug/ferris-idea ui /path/to/project`
4. Or call a tool without a window: `target/debug/ferris-idea call /path/to/project workspace_info`
5. Or connect an agent: [Connect an AI agent](https://damiendrash.github.io/ferris-idea/start/connect-an-agent/),
   with the absolute path of `target/debug/ferris-idea` as the command

Notes:

- `ferris-idea --help` prints every command; `ferris-idea <command> --help` explains one.
- On macOS, `scripts/bundle-macos.sh` makes a release build (`cargo build --release -p ferris-idea`)
  and puts a local, ad-hoc signed `FerrisIDEA.app` into `target/bundle/macos/`; start it with
  `open target/bundle/macos/FerrisIDEA.app`. It is not notarized and runs on the Mac that built it.
- `ferris-idea ui --selftest` opens a window on a temporary folder and checks it with key presses
  and clicks. It takes over the screen for a few minutes; do not type or click while it runs. Its
  last line is the result, such as `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` is heavy and many tests need external tools; for a change, run
  `scripts/check-pr.sh` ([Checks](#checks)).

Verified for these steps on 2026-11-16, in a fresh clone on macOS 27 (Apple Silicon): `cargo build
-p ferris-idea`, `ferris-idea --version`, `ferris-idea ui`, `ferris-idea mcp`, `ferris-idea call` and
`scripts/bundle-macos.sh`; the window self-test of the bundle passed 1063 of 1063 checks. The
Linux packages are the ones the build scripts of the bundled C libraries and the window toolkit
need, as the Linux self-test machine installs them (`scripts/linux-ui-selftest-lima.sh`). On
Ubuntu 24.04 (x86_64, gcc 13) on the same day: `cargo build -p ferris-idea`, `ferris-idea --version`, `ferris-idea call`, `ferris-idea mcp` and SQL calls through `run_sql`;
`ferris-idea ui` and its self-test were not re-run there, because that machine has
no display.

## Checks

Before every commit:

```sh
scripts/check-pr.sh --changed-only
```

It runs the format check and the lints for the whole workspace (`cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`) and the tests of the crates the change
touches. A change to documents only runs `scripts/check-docs.sh` alone.

To test the whole workspace yourself:

```sh
scripts/check-pr.sh --full     # the same checks with `cargo test --workspace`
```

A cold run takes 15 to 20 minutes on a Mac, and many tests need external tools: language servers,
debug adapters, databases. What the test suite holds, the testing policy and its evidence:
[docs/testing/TESTS.md](docs/testing/TESTS.md).

How branches of the project's own repository are checked before a merge (the server check, batch
merges, the window self-test and its groups) is described in
[docs/testing/CHECKS_AND_SELFTEST.md](docs/testing/CHECKS_AND_SELFTEST.md).

## Dependency updates

Dependabot watches the Rust crates and the GitHub Actions of this repository every week
([`.github/dependabot.yml`](.github/dependabot.yml)). A new release is proposed only once it is a
week old; a security update comes at once. Because the public repository is written only by the
export of each version, a Dependabot pull request there is **not merged there**:

1. Its CI run shows whether the update builds and passes the tests.
2. A maintainer applies the same update in the development repository, where it goes through the
   full checks (Dependabot opens the same pull request there for the Rust crates).
3. The next export brings it to `main`. Dependabot sees that the dependency is current and closes
   its pull request by itself.
4. An update that is not taken over is closed with a comment that gives the reason.

Advisories that do not apply to the program are listed with their reason in
`osv-scanner.toml` and [`deny.toml`](deny.toml); an advisory with a fixed
release is fixed by updating, never by an entry there.

## Translations

English is the canonical language of the documentation; translations follow it. You can add a
language or improve one without touching code. The website's page
[Translate Ferris IDEA](docs/site/src/content/docs/translate.mdx) walks through it; the rules and the
status of every language are in [docs/TRANSLATIONS.md](docs/TRANSLATIONS.md).

- **Add a language:** `scripts/new-locale.sh <language tag> --label "<its name in itself>"`
  (`--rtl` for a right-to-left script) creates the README, the website's locale file and its key
  pages, still in English and marked with their English source. Translate them and run
  `python3 -I scripts/check-translations.py status --write`.
- **Improve a language:** fix the text in place. `python3 -I scripts/check-translations.py list`
  names every file behind its English source and the command that shows what changed; translate
  the change, then update the marker on the file's first line, never the marker alone.
- **Style:** natural technical language for developers, not word for word; commands, code, paths,
  tool names, numbers and URLs unchanged; the status words and the interface's labels in English;
  no fact the English text does not have.
- **Test locally:** `python3 -I scripts/check-translations.py check`, `scripts/check-docs.sh`, and
  for the website `npm ci && sh scripts/check.sh` in `docs/site/` (`npm run dev` to read it).
- **Pull request:** one language at a time, with a `changelog.d/` line; say whether you are a native
  speaker and whether you used machine translation.
- **Review:** a translation not yet read by a native speaker carries `review: needed` and says so
  to its readers. A native speaker's review removes those marks in a pull request of its own.
- **The application's window:** its texts are Fluent files in
  [`crates/i18n/locales/`](crates/i18n/locales/), one folder per language. So far the Welcome window,
  sharing and Settings › Appearance can be translated; the rest is English
  ([how](docs/site/src/content/docs/translate.mdx), [SPEC-0369](docs/specifications/SPEC-0369-localised-user-interface.md)).

## Licensing of contributions

Ferris IDEA is open source under the [Apache License 2.0](LICENSE.md); notes on the terms are in
[LICENSING.md](LICENSING.md).

Contributions are accepted only under the
[Ferris IDEA Contributor License Agreement](docs/legal/CLA.md) (CLA), version 1.2. You keep the
copyright in your work. The CLA gives the licensor a license to ship it under any terms, now and
later, plus a patent license. You confirm that the work is yours to give, or that its source and
license are named.

To accept it, put this sentence in the description of your first pull request:

> I have read the Ferris IDEA Contributor License Agreement, version 1.2, and I accept it for all my
> contributions. — @your-login

The project records the acceptance in [docs/legal/CLA_SIGNATURES.md](docs/legal/CLA_SIGNATURES.md)
before it merges the pull request. If you contribute as part of your work, your employer may need to
accept the CLA as well (section 6 of the CLA). Material ported from Apache-2.0 sources keeps its
license and its header (rule 8).

## AI-assisted contributions

Allowed and expected: this project is developed by AI agents under the rules in
[AGENTS.md](AGENTS.md), with the project owner deciding approvals. Do not paste code or texts of
the reference product into prompts. Implementation prompts contain the specification only. You
answer for what you submit, whoever or whatever wrote it.
