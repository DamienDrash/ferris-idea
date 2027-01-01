### The preview beside the code (SPEC-0394).

preview-area = Preview
preview-of = Preview of { $file }
preview-preparing = Preparing preview…
preview-none = No preview of this file
preview-too-large = The text is larger than { $limit }. The code is there as always.
preview-too-slow = The text takes too long to read. The code is there as always.
preview-empty = { $file } is empty
preview-empty-detail = What you type in the code appears here as the finished document.
preview-no-choice = This file has no preview: Code, Split and Preview are for Markdown, JSON, CSV and SVG.
preview-not-kept = The choice is not saved: { $why }
preview-setting = { $kind ->
    [markdown] View of Markdown files
    [json] View of JSON files
    [csv] View of CSV files
   *[svg] View of SVG files
}

preview-truth-none = Nothing is shown yet
preview-truth-nothing = Nothing of the text is shown
preview-truth-typed = Shows what you typed, not saved yet
preview-truth-typed-short = Up to date, not saved
preview-truth-saved = Shows the present text, same as saved
preview-truth-saved-short = Up to date
preview-cut = Only the first { $blocks } blocks
preview-links = { $count ->
    [one] 1 link
   *[other] { $count } links
}

preview-divider = Line between code and preview
preview-divider-keys = Arrows move the line, Enter makes both halves equal

preview-heading-level = Level { $level }
preview-task-done = done
preview-task-open = to do
preview-rule = Line
preview-table = { $count ->
    [one] Table with 1 row
   *[other] Table with { $count } rows
}
preview-block-cut = Only the beginning is shown.

preview-link-heading = Goes to line { $line }
preview-refused-long = the address is too long
preview-refused-invisible = the address has invisible characters
preview-refused-space = the address has a space or a backslash
preview-refused-scheme = only web and mail addresses are opened
preview-refused-heading = there is no such heading
preview-refused-file = there is no such file
preview-refused-outside = it leads out of the project
preview-refused-other = this address is not opened

preview-show-pictures = Show Pictures
preview-pictures = { $count ->
    [one] 1 picture
   *[other] { $count } pictures
}
preview-picture-not-loaded = Not loaded: { $why }
preview-picture-web = from the web
preview-picture-not-here = pictures are not drawn at this place
preview-picture-elsewhere = the project is on another computer
preview-picture-too-many = the pictures of this document take too much memory
preview-picture-outside = it is not inside the project
preview-picture-unreadable = the file cannot be read
preview-picture-large = the file is larger than { $most } MiB
preview-picture-none = it is no PNG, JPEG, GIF, WebP or SVG picture
preview-picture-pixels = { $width } x { $height } pixels are more than the preview draws
preview-picture-damaged = the picture is damaged
preview-svg-line = line { $line } is not well-formed XML
preview-svg-none = the file has no drawing
preview-svg-elements = the drawing has too many parts
preview-svg-deep = the drawing is nested too deep
preview-svg-work = the drawing takes too much work

preview-as-tree = Tree
preview-as-table = Table
preview-go-to-line = Go to Line { $line }
preview-put-comma = Put the Comma In
preview-separator-comma = Separated by commas
preview-separator-semicolon = Separated by semicolons
preview-separator-tab = Tab
preview-separator-bar = Separated by bars
preview-header-row = First row is the header
preview-json-value = A value is missing
preview-json-key = A name in quotes is missing
preview-json-colon = A colon is missing
preview-json-comma = A comma is missing
preview-json-end = A comma or a closing bracket is missing
preview-json-open = What begins here is not closed
preview-json-escape = This escape is not valid
preview-json-after = Nothing is expected after the value
preview-json-fault = Fault in line { $line }
preview-json-nothing = Nothing can be shown before line { $line }.
preview-json-many = The text has more than { $most } values. The code is there as always.
preview-json-deep = The text is nested more than { $most } levels deep. The code is there as always.
preview-json-again = name given twice
preview-json-not-strict = Not strict JSON
preview-json-value-column = Value
preview-no-table = No list for a table
preview-no-table-detail = Choose a list in the tree, then Table.
preview-empty-data = What you type in the code appears here.
preview-column = Column { $number }
preview-cell-missing = not given
preview-more-rows = More rows are not shown
preview-csv-open = Quote from line { $line } is not closed
preview-truth-older = Older than the text, from before the fault
preview-truth-older-short = Older than the text
preview-truth-part = Only what stands before the fault
preview-truth-part-short = Only a part
preview-rows = { $count ->
    [one] 1 row
   *[other] { $count } rows
}
preview-more-columns = { $count ->
    [one] 1 column is not shown
   *[other] { $count } columns are not shown
}
preview-csv-uneven = { $count ->
    [one] 1 cell, not as many as the header
   *[other] { $count } cells, not as many as the header
}

preview-truth-disk = Shows the file on the disk
preview-fit = Fit
preview-own-size = Own size, 100 %
preview-smaller = Smaller
preview-larger = Larger
preview-picture-first = First picture of an animation
preview-svg-left-out = { $count ->
    [one] 1 picture from outside left out
   *[other] { $count } pictures from outside left out
}
preview-svg-fault = The text is not well-formed XML
preview-svg-nothing = The drawing appears as soon as the text is whole.
preview-only-picture = A picture has no text to show.

show-as-name = Show this file as: { $view }
show-as-title = Show { $file } as
show-as-code = Code
show-as-code-line = Only the text, as it is written
show-as-split = Split
show-as-split-line = The text and its finished result together
show-as-preview = Preview
show-as-preview-line = Only the finished result
show-as-off = Turn Off Previews
show-as-off-line = Removes this button and its keys. Settings brings them back
previews-off = Previews are off: no button, no keys, no menu entries. Settings turns them on again.
previews-back = Previews are back, as they were.
previews-undo = Undo

preview-json-names = { $count ->
    [one] {"{"}1 name{"}"}
   *[other] {"{"}{ $count } names{"}"}
}
preview-json-entries = { $count ->
    [one] [1 entry]
   *[other] [{ $count } entries]
}
