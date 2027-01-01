### What screen readers are told about Find in Files (SPEC-0066 behaviour 21).

find-query = Text to find
find-replacement = Replacement
find-mask = File mask
find-folder = Folder
find-count = { $count ->
    [one] { $count } match
   *[other] { $count } matches
}
find-held-back = Text not given, the file may hold keys or passwords
