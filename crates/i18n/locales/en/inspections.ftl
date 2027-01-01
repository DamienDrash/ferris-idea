### Names and descriptions of the inspections (SPEC-0315); the examples stay code.

inspection-language-java = Java
inspection-language-kotlin = Kotlin
inspection-language-javascript = JavaScript and TypeScript
inspection-language-python = Python
inspection-language-properties = Properties
inspection-language-prose = Natural language
inspection-language-general = General
inspection-disable-rule = Disable rule '{ $name }'
inspection-reported = Reported:
inspection-fixed = After the quick fix:
inspection-line-removed = After the quick fix the line is removed.
inspection-declaration-removed = After the quick fix the declaration is removed.
inspection-statement-deleted = After the quick fix the statement is deleted.

inspection-name-java-empty-catch = Empty 'catch' block
inspection-about-java-empty-catch = Reports a 'catch' block that contains nothing, not even a comment. An exception that is caught and dropped hides failures and makes bugs hard to find; handle it, log it or say in a comment why it can be ignored.

inspection-name-kotlin-empty-catch = Empty 'catch' block
inspection-about-kotlin-empty-catch = Reports a 'catch' block that contains nothing, not even a comment. Silently swallowing an exception hides failures; handle it, log it or explain in a comment why it is safe to ignore.

inspection-name-python-bare-except = Too broad exception clause
inspection-about-python-bare-except = Reports an 'except:' clause without an exception type. Such a clause also catches SystemExit and KeyboardInterrupt, so a program may refuse to stop; name the exceptions you expect, or at least 'Exception'.

inspection-name-python-shadows-name = Name shadows a name of an outer scope
inspection-about-python-shadows-name = Reports a parameter or local variable of a function that has the name of a variable, function, class or import of the module or of an enclosing function. Inside the function the outer name can no longer be read, and a reader may take one for the other; a later edit that removes the local name silently starts using the outer one. Rename one of the two. Names starting with an underscore, 'self', 'cls' and names declared 'global' or 'nonlocal' are not reported.

inspection-name-python-method-could-be-static = Method does not use 'self'
inspection-about-python-method-could-be-static = Reports a method of a class that never uses 'self'. Such a method does not depend on the instance: it can be a '@staticmethod' or a function of the module, and a reader then sees at once that it touches no state. Methods with a decorator, special methods such as '__len__', placeholder bodies ('pass', '...', a docstring, 'raise NotImplementedError'), methods of classes with a base class or metaclass and of test classes ('Test...') are not reported, because they may be required to take the instance. The quick fix 'Make method static' adds '@staticmethod' and removes 'self'; calls through an instance keep working.

inspection-name-python-unused-import = Unused import
inspection-about-python-unused-import = Finds an import of a Python module whose name nothing in the file reads, also not '__all__', a string annotation or a '# type:' comment. pyright marks the import as not accessed; this inspection gives the place its quick fixes: 'Remove unused import' removes the name, or the statement when none is left, by the rules of Optimize Imports without ruff (imports in a block or with a comment stay), and 'Optimize imports' runs Optimize Imports. By default it shows nothing and only offers the fixes; a package's '__init__.py' and files with 'import *', 'globals()' or 'exec' are left out.

inspection-name-python-unused-variable = Local variable is never read
inspection-about-python-unused-variable = Finds 'name = expression' in a function whose name the function never reads, also not in a nested function or by '+='. 'Remove assignment target' keeps the expression as a statement, so a call in it still runs; 'Remove statement' is offered only for a value that cannot do anything (literals, containers of them, a lambda) and removes the line, or leaves 'pass' in an otherwise empty block. Names starting with '_', parameters, 'global' and 'nonlocal' names and functions that use 'locals()' are left out. By default it shows nothing and only offers the fixes.

inspection-name-python-unresolved-name = Name is not defined
inspection-about-python-unresolved-name = Finds a name that a function reads and no scope defines: not the function, an enclosing function or class, the module (also further down) and not Python's built-in names. 'Import' adds a 'from module import name' for each module of the project that defines the name at its top level and each standard library module that offers it, or 'import name' for a standard library module. 'Create parameter' appends it to the function's parameters when they are plain names only; callers are not changed, so a call that does not pass it fails until it does. With a default value, '*', '/', '*args' or '**kwargs' no parameter is created, because the callers' arguments would move. By default it shows nothing and only offers the fix; pyright reports the name.

inspection-name-js-coercing-equality = Equality operator may cause type coercion
inspection-about-js-coercing-equality = Reports '==' and '!=' in JavaScript and TypeScript, except comparisons with null or undefined. These operators convert the operands before comparing, so '0 == ""' is true; the strict operators '===' and '!==' compare without conversion.

inspection-name-any-conflict-marker = Merge conflict marker
inspection-about-any-conflict-marker = Reports the marker lines Git leaves in a file when a merge could not be completed. A file with markers usually does not compile and still holds both versions of the changed lines; resolve the conflict and remove the markers. Only files with an opening marker line are checked, so a Markdown heading underline is not reported.

inspection-name-java-unused-import = Unused import
inspection-about-java-unused-import = Reports a single-type or static import whose name is used nowhere in the file, also not in a Javadoc link. Unused imports clutter the file and can hide which types a class really depends on. Wildcard imports are left alone.

inspection-name-java-unused-local = Unused local variable
inspection-about-java-unused-local = Reports a local variable whose value is never read later in its block. It is either a leftover or a sign that the code meant to use it. The quick fix removes the declaration only when nothing with a side effect would disappear with it.

inspection-name-java-unused-private = Unused private member
inspection-about-java-unused-private = Reports a private field or method that nothing in the file uses. Private members cannot be reached from other files, so such a member is dead code. Annotated members and the serialization methods count as used.

inspection-name-java-unused-parameter = Unused parameter
inspection-about-java-unused-parameter = Reports a parameter of a private method or constructor that its body never mentions. The callers pass a value that is thrown away, which often points to a forgotten use. There is no quick fix, since removing the parameter changes every call.

inspection-name-java-boolean-literal-comparison = Comparison with boolean literal
inspection-about-java-boolean-literal-comparison = Reports a comparison of a boolean expression with 'true' or 'false'. The comparison adds nothing and reads worse than the expression itself or its negation.

inspection-name-java-size-zero = Size compared with zero
inspection-about-java-size-zero = Reports 'size()' or 'length()' compared with zero where the receiver is declared in the file as a String or a collection or map type. 'isEmpty()' says the same more directly and is never slower.

inspection-name-java-self-assignment = Variable assigned to itself
inspection-about-java-self-assignment = Reports a variable or field assigned to itself. The statement has no effect and usually means another value was meant, for example a parameter of the same name.

inspection-name-java-empty-if = 'if' statement with empty body
inspection-about-java-empty-if = Reports an 'if' statement whose body is a lone semicolon. The semicolon ends the statement, so the following block runs whatever the condition is.

inspection-name-java-constant-condition = Constant condition
inspection-about-java-constant-condition = Reports 'if (true)', 'if (false)' and 'while (false)'. A condition that never changes makes a branch dead or always taken, often after debugging; 'while (true)' as an endless loop is fine.

inspection-name-java-duplicate-condition = Duplicate condition in 'if' chain
inspection-about-java-duplicate-condition = Reports a condition that occurs twice in one chain of 'if' and 'else if'. The second branch can never run, so one of the conditions is probably wrong.

inspection-name-java-print-stack-trace = Call to printStackTrace()
inspection-about-java-print-stack-trace = Reports 'printStackTrace()' without arguments. The trace goes to standard error instead of the application's log, where it is easily lost; log the exception instead.

inspection-name-java-boxing-constructor = Deprecated boxing constructor
inspection-about-java-boxing-constructor = Reports 'new Integer(...)' and the constructors of the other seven boxed types. They are deprecated since Java 9 and always create a new object, while 'valueOf' can reuse cached ones.

inspection-name-java-empty-block = Empty 'finally' or 'synchronized' block
inspection-about-java-empty-block = Reports an empty 'finally' block or an empty 'synchronized' block without a comment. An empty 'finally' does nothing, and an empty 'synchronized' block is rarely what was intended.

inspection-name-java-equals-hash-code = equals() and hashCode() not paired
inspection-about-java-equals-hash-code = Reports a class that declares 'equals(Object)' without 'hashCode()', or the other way round. Equal objects must have equal hash codes, otherwise hash maps and sets lose or duplicate them.

inspection-name-java-string-equality = String comparison with '=='
inspection-about-java-string-equality = Reports '==' or '!=' between strings. These operators compare object identity, so two strings with the same characters can still be unequal; compare contents with 'equals'.

inspection-name-java-boxed-equality = Boxed values compared with '=='
inspection-about-java-boxed-equality = Reports '==' or '!=' between two boxed values of the same type, such as two Integer variables. The operators compare references, which only happens to work for small cached values.

inspection-name-java-ignored-result = Result of method call ignored
inspection-about-java-ignored-result = Reports a call on an immutable value whose result is dropped, such as 's.trim();'. The value itself does not change, so the call has no effect.

inspection-name-java-equals-incompatible = equals() between unrelated types
inspection-about-java-equals-incompatible = Reports 'equals()' between two value types that can never be equal, such as a String and an Integer. The result is always false, which is almost certainly a mistake.

inspection-name-java-array-to-string = Array printed as reference
inspection-about-java-array-to-string = Reports an array that is printed, concatenated or turned into a string directly. That gives its type and hash code, not its elements; 'Arrays.toString' shows the contents.

inspection-name-java-array-equals = Arrays compared with equals()
inspection-about-java-array-equals = Reports 'equals()' called on an array. Arrays inherit identity comparison, so two arrays with the same elements are not equal; 'Arrays.equals' compares the contents.

inspection-name-java-integer-division = Integer division in floating-point context
inspection-about-java-integer-division = Reports a division of two integers whose result is used as a floating-point value. The fraction is cut off before the conversion, so 'double d = 1 / 2' is 0.

inspection-name-java-redundant-cast = Redundant type cast
inspection-about-java-redundant-cast = Reports a cast of a variable to exactly the type it is declared with in the file. The cast changes nothing and only adds noise.

inspection-name-java-field-may-be-final = Field may be 'final'
inspection-about-java-field-may-be-final = Reports a private field with an initializer that is never assigned anywhere else in the file. Making it final documents that it does not change and lets the compiler keep it that way.

inspection-name-java-null-dereference = Dereference of a null value
inspection-about-java-null-dereference = Reports a method call or field access on a local variable that is still null: it was initialised with null (or with a conditional that can be null) and nothing assigned or checked it before. The call throws a NullPointerException at run time.

inspection-name-kotlin-ignored-result = Result of method call ignored
inspection-about-kotlin-ignored-result = Reports a call on an immutable value whose result is dropped, such as 's.trim()' as a statement. The value does not change, so the call has no effect.

inspection-name-kotlin-identity-equality = Identity comparison of values
inspection-about-kotlin-identity-equality = Reports '===' or '!==' between values such as strings or numbers. Identity says whether two references point to the same object, not whether the values are equal; use '==' and '!='.

inspection-name-kotlin-array-equality = Arrays compared with '=='
inspection-about-kotlin-array-equality = Reports '==' or 'equals()' between arrays. Arrays compare by identity, so two arrays with the same elements are not equal; 'contentEquals' compares the elements.

inspection-name-kotlin-array-to-string = Array printed as reference
inspection-about-kotlin-array-to-string = Reports an array that is printed, put into a string template or converted with 'toString()'. That shows its type and hash code, not its elements; 'contentToString()' shows the contents.

inspection-name-kotlin-equals-incompatible = equals() between unrelated types
inspection-about-kotlin-equals-incompatible = Reports 'equals()' between two value types that can never be equal, such as a String and an Int. The result is always false.

inspection-name-kotlin-integer-division = Integer division converted to floating point
inspection-about-kotlin-integer-division = Reports an integer division that is converted to a floating-point number afterwards. The fraction is already lost when the conversion happens; convert an operand first.

inspection-name-kotlin-unused-private = Unused private declaration
inspection-about-kotlin-unused-private = Reports a private class, function or property whose name appears nowhere else in the file. Private declarations cannot be reached from other files, so such a declaration is dead code. Annotated declarations, declarations inside an annotated class, overrides, operators and 'main' are not reported.

inspection-name-kotlin-unused-declaration = Unused declaration
inspection-about-kotlin-unused-declaration = Reports Kotlin classes, objects, functions and properties that are not private and that nothing in the project uses, counted over Java and Kotlin files with the project-wide reference index; a property also counts as used through its Java getter and setter. Entry points such as main functions, annotated declarations, overrides, operator functions and the properties of data classes count as used; remove unused code or keep it with @Suppress("unused").

inspection-name-kotlin-unused-parameter = Unused parameter
inspection-about-kotlin-unused-parameter = Reports a parameter of a private function that its body never mentions. The callers pass a value that is thrown away, which often points to a forgotten use. Functions passed as a reference ('::name') keep their parameters.

inspection-name-grazie-repeated-word = Repeated word
inspection-about-grazie-repeated-word = Reports the same word written twice in a row in comments, Markdown or text files. Such doubles are almost always typing slips.

inspection-name-grazie-article = Article before a vowel or consonant
inspection-about-grazie-article = Reports 'a' before a word that starts with a vowel sound, or 'an' before a consonant sound. The wrong article reads like a typo.

inspection-name-grazie-typo = Typo
inspection-about-grazie-typo = Reports words in comments, Markdown and text files that are not in the dictionary, with suggestions. Words of the project dictionary and names used in the code are not reported; a word can be saved to the project dictionary from the quick fixes.

inspection-name-grazie-other-variant = Spelling of the other English variant
inspection-about-grazie-other-variant = Reports a word in comments, Markdown and text files spelt the way of the other English variant than the dictionary chosen, for example an American spelling with English (United Kingdom). The quick fix writes the chosen spelling. Only applies while one of the two built-in English dictionaries is chosen alone.

inspection-name-grazie-mixed-spelling = Mixed English spelling
inspection-about-grazie-mixed-spelling = Reports the less used of two spellings of one word in the same file, such as 'organise' where 'organize' is used more often. The quick fix writes the other spelling, so the text reads alike throughout.

inspection-name-properties-duplicate-key = Duplicate property key
inspection-about-properties-duplicate-key = Reports a key that occurs more than once in a .properties file. Only the last value is used when the file is loaded, so the earlier one is silently lost.

inspection-name-properties-missing-in-bundle = Property missing in other files of its resource bundle
inspection-about-properties-missing-in-bundle = Reports a key that is missing in other files of the same resource bundle, such as a key of Messages.properties that Messages_de.properties lacks. Users of that locale then see the fallback text.

inspection-name-properties-trailing-spaces = Trailing spaces in property value
inspection-about-properties-trailing-spaces = Reports spaces at the end of a property value. They become part of the value, which is rarely intended and invisible in most editors.

inspection-name-java-anonymous-to-lambda = Anonymous class can be a lambda
inspection-about-java-anonymous-to-lambda = Reports an anonymous class of a functional interface (Runnable, Comparator, the interfaces of java.util.function or an interface of the same file with one abstract method) whose only member is that method and which does not use this or super. A lambda says the same in less code. The quick fix gives the shortest form at once: an expression lambda for a single statement, a method reference where that statement allows one.

inspection-name-java-statement-lambda = Statement lambda can be an expression lambda
inspection-about-java-statement-lambda = Reports a lambda whose block holds a single return or expression statement and no comment. The expression alone is shorter and reads as a value. Not reported where a Runnable and a Callable overload could tell the two forms apart, such as submit.

inspection-name-java-lambda-to-method-ref = Lambda can be a method reference
inspection-about-java-lambda-to-method-ref = Reports a lambda that only passes its parameters, in order, to one method or constructor, so a method reference can stand in its place. The receiver must be a plain name, this or super, or the first parameter with a declared type; a receiver with a call is left alone because a method reference would evaluate it only once. The message names the reference.

inspection-name-java-unused-declaration = Unused declaration
inspection-about-java-unused-declaration = Reports classes, methods and fields that are not private and that nothing in the project uses. It is a global inspection: it runs in Inspect Code over the project-wide reference index and not while typing. Entry points such as main methods, annotated members, test classes and methods that may implement a library method count as used; remove unused code or keep it with @SuppressWarnings("unused").
