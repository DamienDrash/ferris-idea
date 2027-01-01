### A language of the person's own (SPEC-0369 behaviours 30, 36 to 38): its mark, the way back to a bundled one, why one is not used.
### protected: bundled texts only

## $name is the name the person gave the language, $base the bundled language's own name
own-lang-mark = { $name } · yours
own-lang-menu = Your language “{ $name }” is in use: change to { $base }
own-lang-left = The window speaks { $base } again. Your language “{ $name }” is kept; choose it in Settings › Appearance › Language
own-lang-left-unsaved = The window speaks { $base } until you close it, but that could not be saved: { $why }
own-lang-not-used = Your language “{ $name }” is not used: { $why }
own-lang-started-bundled = Started with --bundled-language: your own languages are not read until the next start
own-lang-key-taken = { $keys } always leads back to a language of Ferris IDEA and cannot be given to another action

## Why it is not used: the folder and the file
own-lang-store-link = a link stands in the place of its file or folder
own-lang-store-rights = its file or folder belongs to somebody else, or others may read or change it
own-lang-store-too-large = the file is larger than 2 MiB
own-lang-store-changed = it was changed outside Ferris IDEA
own-lang-store-too-many = there are { $max } own languages already
own-lang-store-missing = its file is not there
own-lang-store-io = the file cannot be read or written: { $why }

## What is wrong in the file
own-lang-file-utf8 = line { $line }: the file is not UTF-8
own-lang-file-character = line { $line }: the character { $code } is not allowed, because nobody sees it
own-lang-file-deep = line { $line }: braces are nested too deep
own-lang-file-syntax = line { $line }: this is not Fluent
own-lang-file-many = the file has more than { $max } texts
own-lang-file-twice = line { $line }: { $id } stands there twice
own-lang-file-slow = checking the file took too long

## What is wrong with the lines it begins with
own-lang-head-none = the first line is not “### ferris-idea: language”
own-lang-head-missing = the line “{ $key }” is missing at the start of the file
own-lang-head-twice = the line “{ $key }” stands twice at the start of the file
own-lang-head-format = this version does not know the format “{ $value }”
own-lang-head-tag = “{ $value }” is no language tag
own-lang-head-name = the name must have 1 to { $max } visible characters

## The line under every question while the person uses a language of their own (behaviour 35)
own-lang-question = This question is always shown in Ferris IDEA’s own words.
