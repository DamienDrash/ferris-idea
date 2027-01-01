### Java and Kotlin: generating, overriding, delegating, the type and method hierarchy (SPEC-0082, SPEC-0122, SPEC-0132).

## What can be generated
java-secondary-constructor = Secondary Constructor
java-constructor = Constructor
java-getter = Getter
java-setter = Setter
java-getter-setter = Getter and Setter
java-equals-hash-code = equals() and hashCode()
java-test = Test…
java-copyright = Copyright
java-no-fields = (no fields)
java-without-override = { $template }, without @Override
java-choose-fields = Choose Fields
java-fields-need-default = Unchecked fields must implement Default
java-template = Template
java-file-changed = The file changed. Open Generate again.
java-read-only = The file is read-only
java-test-not-created = The test class { $path } could not be created: { $why }
java-test-opened = Opened the test class { $path }
java-test-created = Created the test class { $path }

## Actions by their names
java-name-delegate = Delegate Methods
java-name-implement = Implement Methods
java-name-override = Override Methods
java-name-goto-super = Go to Super Method
java-name-surround = Surround With
java-only-java = { $action } works in Java files
java-only-jvm = { $action } works in Java and Kotlin files
java-action-failed = { $action } failed: { $why }

## Delegating, implementing, overriding
java-delegate-none = No field to delegate to
java-delegate-field = Delegate to Field
java-delegate-to = Delegate to { $field }
java-added = Added { $names }
java-not-added = Adding the methods failed: { $why }
java-none-to-implement = No methods to implement
java-none-to-override = No methods to override
java-no-members-to-implement = No members to implement
java-no-members-to-override = No members to override
java-select-implement = Select Methods to Implement
java-select-override = Select Methods to Override/Implement
java-implement-members = Implement Members
java-override-members = Override Members
java-import = Import { $name }
java-surrounded = Surrounded with { $what }

## Hierarchies
java-types-building = Building the type hierarchy…
java-types-none = No type at the caret.
java-types-failed = Type hierarchy failed: { $why }
java-methods-building = Building the method hierarchy…
java-methods-none = No method at the caret.
java-methods-failed = Method hierarchy failed: { $why }
java-super-looking = Looking for the super method…
java-super-library = { $name } is a library type; Ferris IDEA cannot open library sources yet.
java-super-none = No super method or supertype found.
