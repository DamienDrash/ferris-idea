### Refused layout actions and the kind of place a chooser names (SPEC-0369 behaviour 14).
f2-goto-what = { $kind ->
        [type] type declaration
        [impl] implementation
       *[decl] declaration
    }
f2-layout-empty = A layout name cannot be empty
f2-layout-long = A layout name has at most { $max } characters
f2-layout-separator = A layout name cannot contain / or \
f2-layout-control = A layout name cannot contain line breaks or other control characters
f2-layout-reserved = "Default" is the name of the default layout
f2-layout-taken = A layout named "{ $name }" already exists
f2-layout-unknown = There is no layout named "{ $name }"
f2-layout-default = The default layout cannot be changed; save the current layout under a new name
f2-layout-selected = Layout "{ $name }" is selected; select another layout before deleting it
f2-layout-full = At most { $max } layouts are kept; delete one first
f2-layout-newer = The saved layouts were written by a newer Ferris IDEA (format { $found }; this version reads up to { $read }); the default layout is used and the file is left as it is
f2-layout-broken = The saved layouts could not be read ({ $why }); the default layout is used
