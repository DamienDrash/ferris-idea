# SPEC-0062: Terminal tool window

- **Version:** 6 · **Date:** 2026-12-26 (v6: the keys of the next and the previous area leave the
  terminal, behaviour 8, AK-13); 2026-12-26 (v5: Alt+Shift with the digit of a tool window is the IDE's,
  behaviour 8, AK-12); 2026-12-26 (v4: on Linux and Windows the keys of tool windows and
  searches are the IDE's, behaviour 8, AK-10, AK-11); 2026-11-13 (v2: several terminal tabs; v3: keys with modifiers as the
  terminfo entry names them, pasted text without control characters)
- **Sources:** GEN (integrated terminals of IDEs; F-076), STD (xterm key sequences, DECCKM, bracketed paste
  mode 2004, xterm 256-colour palette; the key capabilities of the terminfo entry `xterm-256color`,
  which is our `TERM` value), rule 12 (security first), OSS (console colour keys `CONSOLE_*_OUTPUT` of the bundled schemes;
  action id `ActivateTerminalToolWindow`; tool window icon of the open terminal plugin), SPEC-0038
  (session and screen model), SPEC-0061 (window chrome), OBS-0007
- **Feature matrix rows:** F-076

## Purpose
A shell in the window, as in the reference's Terminal tool window, built on the existing PTY session and
screen model.

## Behaviour
1. **Session:** opening the tool window the first time starts the user's shell (`$SHELL`, else `/bin/sh`) in
   the project folder; the view redraws whenever the program wrote output (the session counts output
   chunks; the view checks every 16 ms). [GEN]
2. **Drawing:** the visible screen in the editor font with the scheme's console colours: palette 0–15 from
   `CONSOLE_BLACK_OUTPUT` … `CONSOLE_WHITE_OUTPUT`, 16–231 the xterm colour cube, 232–255 the grey ramp, true
   colour as given; background `CONSOLE_BACKGROUND_KEY`, default text `CONSOLE_NORMAL_OUTPUT`; bold and
   inverse cells; wide characters take two columns. The cursor is a block while the terminal has focus and a
   thin bar otherwise; hidden when the program hides it. [STD, OSS]
3. **Input:** typed and committed text is sent as UTF-8. Keys send xterm sequences: Enter `CR`, Backspace
   `DEL`, Tab and Shift+Tab, Escape, arrows (`ESC O x` in application cursor mode, `ESC [1;m x` with
   modifiers), Home/End, Page Up/Down, Insert/Delete, F1–F12, Control+letter as control characters, Alt as
   `ESC` prefix. Paste text uses `CR` line breaks and is wrapped when the program enabled bracketed paste.
   Command (⌘) shortcuts are left to the IDE. [STD]
   - **Modifiers (v3):** Shift, Alt and Control give the xterm modifier parameter m = 1 + Shift (1)
     + Alt (2) + Control (4). With it the arrows, Home and End send `ESC [1;m x` in both cursor key
     modes, F1–F4 `ESC [1;m P`…`S`, and Insert, Delete, Page Up/Down and F5–F12 `ESC [n;m ~` — the
     sequences terminfo names for these keys (`kDC`, `kLFT`, `kf13`–`kf63` and the like). Enter,
     Backspace, Tab and Escape have no modifier form: Alt puts `ESC` in front, Control+Backspace
     sends `BS`, Control and Shift otherwise change nothing (the modifyOtherKeys and other
     keyboard protocols are not offered; a program's request for them is ignored). [STD]
   - **Control combinations (v3):** Control with a letter sends its control character whatever
     Shift is; Control+Space, `@` or `2` send NUL, `[` or `3` ESC, `\` or `4` FS, `]` or `5` GS, `^`
     or `6` RS, `_`, `-`, `7` or `/` US, `?` or `8` DEL. [STD]
   - **Backspace (v3):** sends `DEL`, the erase character of the pseudo terminal. Some terminfo
     databases (macOS) name `BS` as `kbs` of `xterm-256color`, newer ones `DEL`; programs that read
     the erase character from the terminal settings work with both. [STD]
   - **Keypad (v3):** the application keypad mode is kept by the screen model (SPEC-0038), but
     the keys of the numeric keypad send what they type in both modes. [GEN]
   - **Pasted text (v3):** control characters other than tab and the line ends are left out of a
     paste, with or without bracketed paste. Text from the clipboard is text, not key presses,
     and an escape character in it could end the bracketed paste early (`ESC [201~`), so that
     the rest would run as typed commands. [rule 12]
4. **Size:** rows and columns follow the space of the tool window; the program is told the new size. [GEN]
5. **Tool window:** an island under the editor with the header "Terminal"; the stripe has a Terminal button
   at the bottom; `ActivateTerminalToolWindow` (⌥F12) shows and focuses it, or hides it when it already has
   focus. [OSS, OBS]
6. The MCP counterpart is `terminal_render` (SPEC-0038). [ADR-0008]
7. **Tabs (v2):** the header lists one tab per shell ("Local", "Local (2)", …) with a × and a "+" button.
   ⌘T (Ctrl+Shift+T elsewhere) in the terminal or `Terminal.NewTab` opens a tab with a new shell in the
   project folder and shows it; a click selects a tab; ⌘W (Ctrl+Shift+W) or × closes it and ends its
   shell; closing the last tab hides the window. Each tab keeps its own screen. [GEN]
8. **Keys of the IDE (v4), Linux and Windows:** the terminal leaves a key to the IDE when the keymap
   in use binds it to an action that opens or leaves a tool window or a search, and no shell needs
   the key. [GEN]
   - The actions: showing any tool window (Alt+0 to Alt+9, Alt+F12, v5: Alt+Shift+1, 2
     and 3), Search Everywhere (Double
     Shift), Find Action (Ctrl+Shift+A), Go to Class, File (Ctrl+Shift+N) and Symbol, Text Search,
     Find and Replace in Files (Ctrl+Shift+F, Ctrl+Shift+R), Recent Files and Locations, the
     Switcher (Ctrl+Tab), Jump to Last Tool Window, Hide Active Tool Window (Shift+Escape), Hide
     All Tool Windows, and the next and previous area (v6: Ctrl+Alt+Page Down and Page Up). The keys in parentheses are the bundled ones; a changed shortcut is followed.
   - Always the shell's, whatever the keymap binds: typed characters; Ctrl with a character; Alt
     with a character other than a digit (v5: a character that stands for a digit with Shift counts
     as that digit, SPEC-0028 behaviours 10a and 18, so Alt+! goes to the IDE only while a tool
     window has Alt+Shift+1); Ctrl+Alt with a character (AltGr); F1–F12 alone or with
     Shift; Escape and Tab without the modifiers above; Enter, Backspace, Insert, Delete, the arrows,
     Home, End and Page Up/Down (v6: not Page Up/Down with Ctrl and Alt). So Ctrl+N, Ctrl+E and F12 stay the shell's although the bundled
     keymap has Go to Class, Recent Files and Jump to Last Tool Window there.
   - Every other shortcut goes to the shell, as before. Readline's digit argument (Alt+digit) is
     the price, and in v5 Alt with `!`, `@` and `#` (Readline completes and comments with
     them); Escape followed by the character still gives it.
   - macOS is unchanged: ⌘ shortcuts are the IDE's (behaviour 3), all other keys the shell's.
   - There is no setting for this rule.

## Acceptance criteria
- **AK-1** Key sequences for special keys, modifiers, application cursor mode, control and Alt
  combinations; paste with and without bracketed paste (unit tests).
- **AK-2** Cursor key mode and bracketed paste are tracked by the screen (unit test); the session counts
  output (integration test).
- **AK-3** xterm palette mapping and console colours from the scheme (unit test).
- **AK-4** In a real window: ⌥F12 opens the terminal, typed keys reach the shell and its output appears
  (`ferris-idea ui --selftest`).
- **AK-5** Use by hand: colours, cursor, an interactive program (e.g. `top`), resizing.

- **AK-6 (v2)** In a real window (`ferris-idea ui --selftest`): ⌘T opens a second tab that is shown, ⌘W
  closes it and the first shell's output is shown again.
- **AK-7 (v2)** By hand: several tabs, closing the shown and another tab, next to the reference.
- **AK-8 (v3)** Every key capability of the recorded terminfo entry `xterm-256color` that has a
  key here (cursor and editing keys, their Shift forms, `kf1`–`kf63`, `kcbt`) equals what the key
  sends in application cursor mode; arrows, Home and End with every modifier combination in both
  modes; Control combinations; Alt as Meta (`crates/terminal/tests/conformance.rs`, `k01`–`k06`).
- **AK-9 (v3)** A paste cannot end the bracketed paste and carries no escape character (`c25`).
- **AK-10 (v4, behaviour 8)** With the bundled keymap of Linux and Windows the named keys are the
  IDE's, every Ctrl+letter, Alt+letter, function key, Escape, Tab, Enter and arrow the shell's, and
  a changed shortcut is followed (`terminal_ide_keys::tests`).
- **AK-11 (v4, behaviour 8)** In a window of the test harness with a real shell
  (`crates/workbench/tests/terminal_ide_keys.rs`): Alt+F12 leaves the terminal for the editor and
  comes back, Alt+1 goes to the tree, Ctrl+Shift+A, Ctrl+Shift+N and Double Shift open the search and
  Escape returns to the terminal, Ctrl+Shift+F opens Find in Files; Ctrl+C, Ctrl+R, Alt+B, Escape,
  Ctrl+N and F12 reach the program in the shell.
- **AK-12 (v5, behaviour 8)** Alt+Shift+1, 2 and 3 are the IDE's from the events of a US and of a
  German keyboard, Alt with another character stays the shell's, also Alt+Shift+0
  (`terminal_ide_keys::tests`); from a real shell in a window of the test harness each opens its
  window and focuses it (`crates/workbench/tests/terminal_ide_keys.rs`).
- **AK-13 (v6, behaviour 8)** Ctrl+Alt+Page Down and Page Up are the IDE's, Page Up/Down with any other
  modifiers the shell's (`terminal_ide_keys::tests`); from a real shell the key leaves for the next area
  (`crates/workbench/tests/terminal_ide_keys.rs`).

## Out of scope
Renaming tabs, splitting a tab, scrollback with the wheel, selection and copying with the mouse, links, shell
integration (command blocks), search, closing the session on exit.
Application keypad sequences for the numeric keypad; modifyOtherKeys, CSI u and other keyboard
protocols; F13 and above as keys of their own.

## Known deviations from the reference
Not compared side by side yet. One session per window.
The reference has a setting for whether the IDE's shortcuts win in the terminal; here the rule of
behaviour 8 is fixed (v4). [DOC]
A paste never carries control characters (v3); xterm has a setting for it.
