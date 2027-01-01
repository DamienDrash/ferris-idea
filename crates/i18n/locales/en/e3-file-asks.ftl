### Questions before a reload or a conversion that can lose text
### protected: bundled texts only

e3-ask-reload-same = Reload reads the file again as { $to }; its text stays the same.
e3-ask-reload-changes = Reload reads the bytes of the file again as { $to }: the text in the editor changes, the file does not.
e3-ask-reload-not = Reload is not possible: { $why }.
e3-ask-convert-lossy = Convert writes the text in { $to } and loses characters: { $why }.
e3-ask-convert-same = Convert keeps the text; the file's bytes stay the same.
e3-ask-convert = Convert writes the text of the editor to the file in { $to }.
e3-ask-reload = Reload
e3-ask-convert-button = Convert
e3-ask-cancel = Cancel
e3-ask-encoding = Change the encoding of { $name } to { $to }?
e3-ask-reload-unsaved = Reload { $name } in { $to } and lose its unsaved changes?
e3-ask-reload-unsaved-detail = The editor's text is replaced by the file on disk. The file is not changed.
e3-ask-reload-discard = Reload and Discard Changes
e3-ask-lossy = Convert { $name } to { $to } and lose characters?
e3-ask-lossy-detail = { $why }. Each of them is written as ? and becomes ? in the editor.
e3-ask-convert-anyway = Convert Anyway
e3-ask-lost =
    { $n ->
        [one] { $n } character cannot be written in { $to } (the first is '{ $first }', { $code })
       *[other] { $n } characters cannot be written in { $to } (the first is '{ $first }', { $code })
    }
