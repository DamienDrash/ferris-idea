# gpui 0.3.0, vendored with changes

Made by `scripts/gpui-vendor.sh`; do not edit anything here by hand. Each folder is the crate as
published on crates.io (Apache-2.0, Zed Industries; the `LICENSE-APACHE` of each folder), checked
against the SHA-256 crates.io publishes, without its examples, tests and test fonts:

| Crate | SHA-256 of the `.crate` file |
|---|---|
| [`gpui`](gpui) | `92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c` |
| [`gpui_platform_macos`](gpui_platform_macos) | `c824aeadb7d718d6407c7cb61912844a89e948085419446b641af737657d3afd` |
| [`gpui_platform_apple`](gpui_platform_apple) | `40c66e5c761edd470af0006b280667165bc660767e4baf1f426eed6315ee7c52` |
| [`gpui_platform_linux`](gpui_platform_linux) | `661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51` |
| [`gpui_platform_windows`](gpui_platform_windows) | `95287a8a84146797f782a341fabb59650cb433cb24c5b02711406c3a5b30b700` |

What differs from the published crates, and nothing else, each place marked with a comment
"Ferris IDEA change" and described at the head of its patch:

- Change 2: the answer of a prompt that holds the keyboard focus ([`0002-prompt-focused-answer.patch`](../gpui-patches/0002-prompt-focused-answer.patch))
- Change 3: the prompt gpui draws itself (Linux) works with the keyboard and keeps the focus ([`0003-drawn-prompt.patch`](../gpui-patches/0003-drawn-prompt.patch))
- Change 6: a last resort font the application sets ([`0006-last-resort-font.patch`](../gpui-patches/0006-last-resort-font.patch))
- Change 7: a prompt can be withdrawn without an answer ([`0007-withdraw-prompt.patch`](../gpui-patches/0007-withdraw-prompt.patch))
- Change 8: the window's own frame as an image, outside of tests ([`0008-frame-capture.patch`](../gpui-patches/0008-frame-capture.patch))
- Change 9: a macOS alert and assistive technology ([`0009-prompt-announcement.patch`](../gpui-patches/0009-prompt-announcement.patch))
- Change 11: zoom of the whole window ([`0011-window-zoom.patch`](../gpui-patches/0011-window-zoom.patch))
- Change 12: where a key press came from ([`0012-key-origin.patch`](../gpui-patches/0012-key-origin.patch))
- Change 13: a window opened at once ([`0013-open-window-at-once.patch`](../gpui-patches/0013-open-window-at-once.patch))
- Change 15: the app of a test ends with the test ([`0015-test-context-ends.patch`](../gpui-patches/0015-test-context-ends.patch))
- Change 16: a view describes itself to screen readers in one place ([`0016-window-subtree.patch`](../gpui-patches/0016-window-subtree.patch))
- Change 17: an element can be told where a child filling it would be, without the child ([`0017-children-notes.patch`](../gpui-patches/0017-children-notes.patch))
- Change 18: what a view told screen readers is kept, and only changes go to the system ([`0018-kept-subtree.patch`](../gpui-patches/0018-kept-subtree.patch))
- Change 19: a character typed with AltGr is text, not a chord ([`0019-altgr-types.patch`](../gpui-patches/0019-altgr-types.patch))
- Change 20: a window comes to the front without a press of Alt ([`0020-foreground-without-alt.patch`](../gpui-patches/0020-foreground-without-alt.patch))
- Change 21: a window in front gets back the keyboard focus it lost ([`0021-missing-focus.patch`](../gpui-patches/0021-missing-focus.patch))
- Change 22: the desktop portals on Linux speak zbus 6 ([`0022-portals-zbus6.patch`](../gpui-patches/0022-portals-zbus6.patch))
- Change 23: the content view of a macOS window keeps its class ([`0023-content-view-class.patch`](../gpui-patches/0023-content-view-class.patch))
- Change 24: a new window on Wayland fits the usable area of its screen ([`0024-first-size.patch`](../gpui-patches/0024-first-size.patch))
- Change 25: the Window menu of macOS may have a translated name ([`0025-window-menu-name.patch`](../gpui-patches/0025-window-menu-name.patch))

`scripts/gpui-vendor.sh --verify` shows that the folders are the release plus these patches.
Why the crates are vendored: `docs/architecture/GPUI_UPSTREAM_MIGRATION.md`, sections 3 and 4.
