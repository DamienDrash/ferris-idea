; Ferris IDEA's colour roles for Java (SPEC-0027 v6), placed before the grammar's own query: for
; the same node the earlier pattern wins.

; An annotation in one colour from `@` to the end of its name, as the reference draws
; `@RestController` (SPEC-0060 v15 behaviour 20, OBS-0122 L9). The grammar's query makes the `@` an
; operator and, through its first pattern `(identifier) @variable`, the name a variable, so until
; the language server's tokens arrived the name was drawn in the text colour.
(annotation
  "@" @attribute)
(marker_annotation
  "@" @attribute)
(annotation
  name: (identifier) @attribute)
(marker_annotation
  name: (identifier) @attribute)
(annotation
  name: (scoped_identifier) @attribute)
(marker_annotation
  name: (scoped_identifier) @attribute)
