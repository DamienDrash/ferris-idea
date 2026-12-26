# Licences of third-party parts

Ferris IDEA's own code and documentation are under the Apache License 2.0, see
[`LICENSE.md`](../../LICENSE.md). The folder [`LICENSES/`](../../LICENSES) holds one text per licence
that occurs in the repository, named by its SPDX identifier as the
[REUSE specification](https://reuse.software/spec-3.3/) asks. Apart from `Apache-2.0.txt`, these
texts are **not** licences of the project as a whole: they belong to third-party material that is
kept in this repository and keeps its own licence.

Which licence covers which file is recorded in [`REUSE.toml`](../../REUSE.toml) and in the SPDX
headers of the files; `reuse lint` checks that every file has one.

| File | Licence | Covers |
|---|---|---|
| [`LICENSES/Apache-2.0.txt`](../../LICENSES/Apache-2.0.txt) | Apache License 2.0 | Ferris IDEA's own files (the same text as `LICENSE.md`), and material from `JetBrains/intellij-community`, listed entry by entry in [`PROVENANCE.md`](PROVENANCE.md): the bundled keymaps in `crates/ui/keymaps/`, the upstream themes and colour schemes in `crates/ui/themes/`, and the New-UI icons in `crates/ui/icons/` except the folder `ferris-idea/`. The folder READMEs name the upstream paths and commits. Also gpui 0.2.2 in `vendor/gpui/` (Zed Industries, its own `LICENSE-APACHE` lies in the folder). |
| [`LICENSES/MIT.txt`](../../LICENSES/MIT.txt) | MIT License | One file of gpui, `vendor/gpui/src/platform/linux/x11/clipboard.rs` (0.2.2) and `vendor/gpui-0.3/gpui_platform_linux/src/linux/x11/clipboard.rs` (0.3.0), adapted by Zed from the arboard project and offered under `Apache-2.0 OR MIT` (its header names both). |
| [`LICENSES/OFL-1.1.txt`](../../LICENSES/OFL-1.1.txt) | SIL Open Font License 1.1 | JetBrains Mono in `crates/workbench/fonts/` (the same text lies beside the font files as `OFL.txt`). |
| [`LICENSES/LicenseRef-SCOWL.txt`](../../LICENSES/LicenseRef-SCOWL.txt) | SCOWL's permission notice (Kevin Atkinson) and the notices of its sources; a copy of `crates/languages/dictionaries/SCOWL-Copyright.txt` | The built-in Hunspell dictionaries and the word frequency classes in `crates/languages/dictionaries/`. Their full notices lie unchanged beside the files, as the licence asks: |
| [`crates/languages/dictionaries/README_en_US.txt`](../../crates/languages/dictionaries/README_en_US.txt) | SCOWL and the notices of its sources: permission notices of Kevin Atkinson and Benjamin Titze, Ispell's BSD-style licence, the WordNet and UKACD terms; other sources in the public domain | The built-in English (United States) Hunspell dictionary. |
| [`crates/languages/dictionaries/README_en_GB-ise.txt`](../../crates/languages/dictionaries/README_en_GB-ise.txt) | The same terms as `README_en_US.txt` (SCOWL and the notices of its sources) | The built-in English (United Kingdom) Hunspell dictionary `en_GB-ise.dic` and `en_GB-ise.aff`. |
| [`crates/languages/dictionaries/SCOWL-Copyright.txt`](../../crates/languages/dictionaries/SCOWL-Copyright.txt) | SCOWL's permission notice (Kevin Atkinson) and the notices of its sources | The word frequency classes `crates/languages/dictionaries/en_frequency.txt`, made from SCOWL's size levels. |

Own files beside that material (`crates/ui/icons/ferris-idea/`, the `Ferris IDEA*` themes,
`crates/ui/themes/IslandsLightScheme.xml`, `crates/ui/keymaps/macos-deviations.json`,
`vendor/gpui/FERRIS_IDEA.md`, `vendor/gpui-0.3/FERRIS_IDEA.md`) are under the project's licence.

The Android app carries CPython 3.15.3, the official python.org release for Android, with the libraries it contains (OpenSSL, SQLite, libffi, bzip2, xz, zstd, expat). They are not kept in this repository: `scripts/fetch-android-python.sh` fetches them at pinned versions with pinned SHA-256 digests when the app is built, together with their licence texts for the app's licences screen (SPEC-0379).

The Rust dependencies and the native libraries compiled into the binaries are listed with their
licence texts in [`THIRD-PARTY-NOTICES.md`](../../THIRD-PARTY-NOTICES.md); upstream notices are in
[`NOTICE`](../../NOTICE). Questions about the licences: [`LICENSING.md`](../../LICENSING.md).
