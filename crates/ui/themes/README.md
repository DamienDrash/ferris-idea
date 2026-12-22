# Bundled themes and editor colour schemes

These files are unchanged copies from `JetBrains/intellij-community`, licensed under the Apache License 2.0
(see the repository's `NOTICE` and `LICENSES/Apache-2.0.txt`):

| File | Source path | Commit |
|---|---|---|
| `expUI_dark.theme.json` | `platform/platform-resources/src/themes/expUI/expUI_dark.theme.json` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `expUI_light.theme.json` | `platform/platform-resources/src/themes/expUI/expUI_light.theme.json` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `expUI_darkScheme.xml` | `platform/platform-resources/src/themes/expUI/expUI_darkScheme.xml` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `expUI_lightScheme.xml` | `platform/platform-resources/src/themes/expUI/expUI_lightScheme.xml` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `ManyIslandsDark.theme.json` | `platform/platform-resources/src/themes/islands/ManyIslandsDark.theme.json` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `IslandSchemeDark.xml` | `platform/platform-resources/src/themes/islands/IslandSchemeDark.xml` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `PythonDarcula.xml` | `python/python-code-insight/resources/colorSchemes/PythonDarcula.xml` (added to `Darcula`) | `d4018fb57c367e7b5d895bd8a0c84c382efd0e17` |
| `PythonDefault.xml` | `python/python-code-insight/resources/colorSchemes/PythonDefault.xml` (added to `Default`) | `d4018fb57c367e7b5d895bd8a0c84c382efd0e17` |
| `DefaultColorSchemesManager.xml` | `platform/platform-resources/src/DefaultColorSchemesManager.xml` (parent schemes `Default` and `Darcula`) | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `darcula.theme.json` | `platform/platform-resources/src/themes/darcula.theme.json` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `HighContrast.theme.json` | `platform/platform-resources/src/themes/HighContrast.theme.json` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |
| `highContrastScheme.xml` | `platform/platform-resources/src/themes/highContrastScheme.xml` | `750ce16ff6661b1210ea1bbda65c847f753eeb4b` |

They are read by `crates/ui/src/theme.rs` (own code, SPEC-0060). Do not edit them; update by copying a newer
upstream revision and recording the commit here and in `docs/legal/PROVENANCE.md`.

## Own files (Ferris IDEA brand themes)

| File | Parent | Licence |
|---|---|---|
| `FerrisIDEADark.theme.json` | `Islands Dark` (`ManyIslandsDark.theme.json`) | the project's licence, `LICENSE.md` (own work) |
| `FerrisIDEADarkScheme.xml` | editor scheme `Islands Dark` | the project's licence, `LICENSE.md` (own work) |
| `FerrisIDEALight.theme.json` | `Islands Light` (`ManyIslandsLight.theme.json`) | the project's licence, `LICENSE.md` (own work) |
| `FerrisIDEALightScheme.xml` | editor scheme `Light` | the project's licence, `LICENSE.md` (own work) |
| `IslandsLightScheme.xml` | editor scheme `Light` | the project's licence, `LICENSE.md` (own work) |
| `HighContrastTerminalScheme.xml` | editor scheme `High contrast` (`highContrastScheme.xml`) | the project's licence, `LICENSE.md` (own work) |

They override only colours: the semantic palette names of the Islands themes and a few editor
scheme keys take the Ferris IDEA brand tokens (`docs/design/DESIGN_SYSTEM.md`, Nord palette by Arctic
Ice Studio, MIT). Layout, sizes and every other value are inherited (ADR-0018, SPEC-0060 v6). These
files may be edited; contrast is checked by `theme::tests::brand_text_meets_wcag_aa`.

`IslandsLightScheme.xml` is the editor scheme of the reference's `Islands Light` theme as Ferris IDEA
draws it: `Light` with function and method declarations in the text colour, as the reference
shows them (SPEC-0060 v13 behaviour 19, OBS-0079 L1).

`HighContrastTerminalScheme.xml` is the editor scheme of the `High Contrast` theme as Ferris IDEA draws
it: the open `High contrast` scheme, unchanged, with eight terminal colours of its own, so the
terminal shows 16 distinguishable colours that read on black (SPEC-0060 v16 behaviour 21).

## Own themes from public palettes (SPEC-0060 v16 behaviour 21)

Theme files and editor schemes of Ferris IDEA's own (the project's licence), written in the format
of the brand themes: a dark one over `Islands Dark` with its scheme over `Darcula`, a light one over `Islands Light`
with its scheme over `Default`. Only colour values
come from the palette, each from its official source at the pinned version below, under its licence,
whose full text and copyright line lie beside the files.

| Theme | Files | Palette source | Version | Licence, copyright |
|---|---|---|---|---|
| `Catppuccin Latte`, `Catppuccin Mocha` | `CatppuccinLatte.theme.json`, `CatppuccinLatteScheme.xml`, `CatppuccinMocha.theme.json`, `CatppuccinMochaScheme.xml` | `catppuccin/palette` (`palette.json`, flavours `latte` and `mocha` with their ANSI colours) | `07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd` | MIT, `LICENSE-Catppuccin.txt`: Copyright (c) 2021 Catppuccin |
| `Dracula` | `Dracula.theme.json`, `DraculaScheme.xml` | `dracula/dracula-theme` (`README.md`, palette); terminal colours `dracula/alacritty` (`dracula.toml`) | `f7dd2bb6a8a35637a398e8a8a3a0bab5174aa18d`; `c8a3a13404b78d520d04354e133b5075d9b785e1` | MIT, `LICENSE-Dracula.txt`: Copyright (c) 2023 Dracula Theme; Copyright (c) 2018 Dracula Theme |
| `GitHub Dark`, `GitHub Light` | `GitHubDark.theme.json`, `GitHubDarkScheme.xml`, `GitHubLight.theme.json`, `GitHubLightScheme.xml` | `primer/github-vscode-theme` (`themes/dark.json`, `themes/light.json`) | `62134a7423a0931648708f7062412128fd9fc097` | MIT, `LICENSE-GitHub.txt`: Copyright (c) 2020 Primer |
| `Gruvbox Dark` | `GruvboxDark.theme.json`, `GruvboxDarkScheme.xml` | `morhetz/gruvbox` (`colors/gruvbox.vim`, dark, medium contrast); at the pinned version it declares MIT in its `README.md` and `package.json` and has no licence file; the licence text with its copyright line comes from the community repository `gruvbox-community/gruvbox` (`LICENSE.md`) | `ef8864bb42bf244f0295d1c5a403b27e3d139695`; `180ad85971343df68be3422a5630fa84e45a9ab2` | MIT, `LICENSE-Gruvbox.txt`: Copyright (c) 2018 Pavel Pertsev |
| `Nord` | `Nord.theme.json`, `NordScheme.xml` | `nordtheme/nord` (`src/nord.css`) | `1cef71605416a222e57225b544540ce0fcec18d4` | MIT, `LICENSE-Nord.txt`: Copyright (c) 2016-present Sven Greb |
| `One Dark` | `OneDark.theme.json`, `OneDarkScheme.xml` | `atom/one-dark-syntax` (`styles/colors.less`, `syntax-variables.less`; HSL written as hex) | `v1.8.4` | MIT, `LICENSE-OneDark.txt`: Copyright (c) 2016 GitHub Inc. |
| `Solarized Dark`, `Solarized Light` | `SolarizedDark.theme.json`, `SolarizedDarkScheme.xml`, `SolarizedLight.theme.json`, `SolarizedLightScheme.xml` | `altercation/solarized` (`README.md`, palette and terminal mapping) | `62f656a02f93c5190a8753159e34b385588d5ff3` | MIT, `LICENSE-Solarized.txt`: Copyright (c) 2011 Ethan Schoonover |
| `Tokyo Night` | `TokyoNight.theme.json`, `TokyoNightScheme.xml` | `enkia/tokyo-night-vscode-theme` (`themes/tokyo-night-color-theme.json`) | `7c0f11eaef322f293621ca7befe462214b7ea468` | MIT, `LICENSE-TokyoNight.txt`: Copyright (c) 2018-present Enkia |

Values of their own (v16.1): surfaces between the palette's colours are mixes of two palette
colours; text and syntax colours below 4.5 : 1 are mixed toward white (black in a light theme) until they read; bright
terminal colours the palette does not name are its normal ones mixed toward white.

| Theme | Value | Palette's | Why |
|---|---|---|---|
| `Catppuccin Latte` | text `#494C65`, muted `#54566C`, secondary `#545768`; links `#1750BF`, functions `#1D62EB`, comments `#686B7B`, strings `#317B21`, numbers and annotations `#B94908`, escapes `#9F508A`, types `#955F13`, fields `#5565BE`, operators `#0373A0` | `#4C4F69`, `#5C5F77`, `#6C6F85`; `#1E66F5`, `#1E66F5`, `#7C7F93`, `#40A02B`, `#FE640B`, `#EA76CB`, `#DF8E1D`, `#7287FD`, `#04A5E5` | below 4.5 : 1 on the background or the panels; text on a hovered tab or toolbar button (`#BEC1CB`) 4.44, links on the islands (`#CCD0DA`) 3.40 |
| `Catppuccin Mocha` | none | | |
| `Dracula` | comments `#8692B9` | `#6272A4` | 3.03 : 1 on the background |
| `GitHub Dark` | muted `#98A0A8`, comments `#8B929A` | `#959DA5`, `#6A737D` | below 4.5 : 1 on the background or the panels |
| `GitHub Light` | secondary `#68717A`, accent `#138633`, keywords and operators `#D53948`, fields `#C15308` | `#6A737D`, `#159739`, `#D73A49`, `#E36209` | below 4.5 : 1 |
| `Gruvbox Dark` | muted `#C4BAAB`, secondary `#C7BAA3`, links `#8CAB9F`, comments `#9C8E81`, keywords `#FB5844` | `#A89984`, `#BDAE93`, `#83A598`, `#928374`, `#FB4934` | below 4.5 : 1 on the background or the panels; links on the popups (`#3C3836`) |
| `Nord` | comments `#999FAA`, numbers `#B793B0`, annotations `#D28C76`; bright red, green, yellow, blue, magenta | `#4C566A`, `#B48EAD`, `#D08770`; equal to the normal ones | below 4.5 : 1; 16 terminal colours |
| `One Dark` | comments `#90959E`, fields `#E2737C`; bright red, green, yellow, blue, magenta, cyan | `#5C6370`, `#E06C75`; not named | below 4.5 : 1; not named |
| `Solarized Dark` | UI text `#A2AEAE`, muted `#A1AEAF`; blue (accent, functions) `#3A95D6`, links `#4FA1DB`, comments `#829298`, escapes `#E56765`, annotations `#D7744C`, fields `#8589CE` | `#93A1A1`, `#839496`; `#268BD2`, `#268BD2`, `#586E75`, `#DC322F`, `#CB4B16`, `#6C71C4` | below 4.5 : 1 on the background or the panels; links on the popups (`#073642`) |
| `Solarized Light` | text `#4C6066`, muted `#576A71`; blue `#2073AE`, links `#1D6BA2`, comments `#677171`, keywords `#687700`, strings and numbers `#207C75`, escapes `#D3302D`, types `#8B6900`, annotations `#C14715`, fields `#6368B4` | `#586E75`, `#657B83`; `#268BD2`, `#268BD2`, `#93A1A1`, `#859900`, `#2AA198`, `#DC322F`, `#B58900`, `#CB4B16`, `#6C71C4` | below 4.5 : 1 on the background or the panels; text on selections, hovers and diff rows (worst `#DDD8C6`, 4.01), links on the islands (`#EEE8D5`) |
| `Tokyo Night` | muted `#9CA7CF`, comments `#7E849F`; bright red, green, yellow, blue, magenta, cyan, bright black | `#9AA5CE`, `#51597D`; equal to the normal ones | below 4.5 : 1; 16 terminal colours |
