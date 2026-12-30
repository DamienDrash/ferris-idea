# SPEC-0126: Managing plugins in Settings

- **Version:** 3 · **Date:** 2026-12-29 (v3: buttons on the rows, behaviours 3 and 4, AK-5, roadmap M25.3);
  2026-11-05 (v2)
- **Sources:** GEN (IDEs list installed plugins in Settings › Plugins, install one from a file on
  disk, switch plugins off without removing them, and uninstall them; F-080), SPEC-0104 (plugins),
  SPEC-0105 (Settings dialog), ADR-0008, ADR-0016
- **Feature matrix rows:** F-080, F-002

## Purpose
People can see, add, switch off and remove their plugins in the window instead of copying files
into a settings folder.

## Behaviour
1. **Page:** Settings has a **Plugins** page (found by "plugin", "extension", "install", "wasm").
   It lists every plugin file of the user's plugins folder (SPEC-0104 behaviour 2) by file name:
   name and version, description (else the file name), number of actions, "disabled"; a file that
   does not load shows ⚠ with the reason. The folder is shown at the bottom. [GEN]
2. **Install Plugin from Disk…** (button, ⌘O / Ctrl+O on the page) asks for a `.wasm` file. It is
   loaded and checked like an installed plugin first; only a valid plugin is copied into the folder
   (through a temporary file, so a failed copy leaves nothing behind) and replaces an installed
   plugin of the same file name, enabled or not. The note says what was installed or why not. [GEN]
3. **Enable / disable:** Enter or a double click switches the selected plugin off or on. A disabled
   plugin stays in the folder as `<name>.wasm.disabled` and is not loaded; its actions leave Search
   Everywhere at once. v3: each row has the buttons Disable or Enable, Grant Permissions while one it
   asks for is missing, Withdraw Permissions while it has one (with only some of them both, so that
   withdrawing never grants first), Revoke Network Access while it has network grants, and Remove.
   ← and → go over the row and its buttons, Enter and Space press the one with the keys. Rights,
   switching and removing stay the person's: UI automation cannot press these buttons. The entries of
   Trusted Locations (SPEC-0278 behaviour 8), of the feature registries (SPEC-0371 behaviour 46) and
   of Natural Languages (SPEC-0159 behaviour 2) have their buttons in the same way. [GEN, rule 12]
4. **Remove:** Delete or the button Remove asks: the row shows Remove and Keep, the keys are on Keep
   (v3), and a line says that Delete again removes it. A second Delete or Remove removes the file;
   Keep, Esc, another row or another page keeps it. On macOS Delete is the ⌫ key: it removes while the search field is empty, and
   fn+⌫ removes while it has text (v2, hand test 53, D18: only fn+⌫ removed). [GEN]
5. **MCP:** `plugins` also lists disabled plugins (`disabled`: file, name, problem). Installing,
   enabling and removing stay with the user, as plugins are trusted by the person, not by an agent
   or a workspace (IMP-0037). [ADR-0008]

## Acceptance criteria
- **AK-1** Install refuses a broken module and a file without `.wasm`; install, disable (not loaded),
  re-install over a disabled copy, enable, broken file listed with its problem, remove
  (`crates/plugins/tests/runtime.rs`: `managing_installed_plugins`); the page is found by its
  keywords (`settings_model::tests`).
- **AK-2** MCP: a disabled plugin is listed apart and offers no actions (`crates/mcp/tests/it/protocol.rs`:
  `plugin_tools`).
- **AK-3** Window self-test (`plugin_steps`): the page lists the plugin; Enter disables and enables it
  (its action goes and comes back); installing from disk adds a second; ⌫ twice removes it (v2).
- **AK-4** Hand test (round 4): install the example plugin from Downloads, switch it off and on,
  remove it.

- **AK-5 (v3, behaviours 3 and 4)** In a window of the test harness, once by clicks alone and once by
  keys alone (`crates/workbench/tests/settings_row_buttons.rs`): a plugin is disabled and enabled, its
  permissions are granted and withdrawn, also when it has only some, its network grants are revoked,
  Remove asks, is refused and is confirmed, and the other plugin stays as it is; a trusted location, a
  registry and a downloaded dictionary are removed, the dictionary is used and no longer used.

## Out of scope
A marketplace, updates, signatures, plugin settings, restart prompts (none are needed: plugins load
on use), dependencies between plugins.

## Known deviations from the reference
The reference installs JVM plugins that usually need a restart; Ferris IDEA's plugins are sandboxed
modules that take effect at once. Not compared side by side.
