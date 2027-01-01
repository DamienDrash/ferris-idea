//! The messages of Ferris IDEA's own inspections and the titles of their fixes in the window's
//! language (SPEC-0369 behaviour 14). `crates/languages` keeps its English: MCP answers,
//! suppressions, exports and the comparisons of findings read it, and a finding of a remote
//! document arrives from the host as a finished sentence. So the words are chosen only where the
//! window draws them, by the sentence with its names cut out. Only Ferris IDEA's own findings are
//! looked up; what a language server, a linter or a plugin says stays as it is.

use ferris_idea_i18n::{Arg, message, message_with};

use crate::crate_words::parts;

// not-shown-from: the sentences of the languages crate, compared; shown are the messages
// i18n-id: finding-*
// i18n-id: fix-*
// TABLES
const MESSAGES: &[(&str, &str)] = &[
    (
        "Empty 'catch' block: the exception is ignored",
        "finding-empty-catch",
    ),
    (
        "Too broad exception clause: a bare 'except:' also catches SystemExit and KeyboardInterrupt",
        "finding-bare-except",
    ),
    (
        "'==' and '!=' convert types before comparing; use '===' or '!=='",
        "finding-coercion",
    ),
    (
        "Unresolved merge conflict marker",
        "finding-conflict-marker",
    ),
    (
        "Strings compared with '{}' compare references, not values",
        "finding-strings-compared",
    ),
    (
        "boxed values compared with '{}' compare references, not values",
        "finding-boxed-compared",
    ),
    (
        "Integer division in a {} context: the fraction is lost",
        "finding-int-division",
    ),
    (
        "Result of '{}.{}()' is ignored: {} values do not change",
        "finding-ignored-result",
    ),
    (
        "equals() on an array compares references, not contents",
        "finding-array-equals",
    ),
    (
        "'equals()' between {} and {} is always false",
        "finding-equals-false",
    ),
    (
        "'toString()' on an array prints its type and hash, not '{}'",
        "finding-tostring-prints",
    ),
    (
        "'toString()' on an array gives its type and hash; use '{}'",
        "finding-tostring-gives",
    ),
    (
        "The array is printed as its type and hash; use '{}'",
        "finding-array-printed",
    ),
    (
        "The array is concatenated as its type and hash; use '{}'",
        "finding-array-concatenated",
    ),
    (
        "The array is put into the string as its type and hash",
        "finding-array-in-string",
    ),
    (
        "Arrays compared with '==' compare references, not contents",
        "finding-arrays-compared",
    ),
    (
        "'{}' compares the identity of {} values, not their value",
        "finding-identity",
    ),
    ("'{}' can be simplified to '{}'", "finding-simplify"),
    (
        "'{}()' compared with 0 can be replaced with '{}'",
        "finding-size-zero",
    ),
    ("'{}' is assigned to itself", "finding-self-assigned"),
    (
        "'if' statement has an empty body: the ';' ends it",
        "finding-empty-if",
    ),
    ("Condition is always {}", "finding-condition-always"),
    (
        "Condition '{}' was already checked above in this 'if' chain",
        "finding-condition-twice",
    ),
    (
        "Condition is always false: the loop never runs",
        "finding-never-loops",
    ),
    (
        "Call to printStackTrace(): the trace goes to standard error, not to the log",
        "finding-stack-trace",
    ),
    (
        "'new {}(…)' is deprecated; use '{}.valueOf(…)'",
        "finding-deprecated-new",
    ),
    ("Empty '{}' block", "finding-empty-block"),
    ("Unused import '{}'", "finding-unused-import"),
    ("Field '{}' may be 'final'", "finding-may-be-final"),
    ("Parameter '{}' is never used", "finding-parameter-unused"),
    (
        "Casting '{}' to '{}' is redundant",
        "finding-redundant-cast",
    ),
    (
        "'{}' may be null here: calling '{}()' may throw NullPointerException",
        "finding-may-null-call",
    ),
    (
        "'{}' may be null here: reading '{}' may throw NullPointerException",
        "finding-may-null-read",
    ),
    (
        "'{}' is null here: calling '{}()' throws NullPointerException",
        "finding-is-null-call",
    ),
    (
        "'{}' is null here: reading '{}' throws NullPointerException",
        "finding-is-null-read",
    ),
    (
        "Private method '{}()' is never used",
        "finding-private-method",
    ),
    ("Private field '{}' is never used", "finding-private-field"),
    ("Private class '{}' is never used", "finding-private-class"),
    (
        "Private property '{}' is never used",
        "finding-private-property",
    ),
    (
        "Private function '{}' is never used",
        "finding-private-function",
    ),
    (
        "Class overrides equals() but not hashCode(): equal objects may get different hash codes",
        "finding-equals-no-hash",
    ),
    (
        "Class overrides hashCode() but not equals()",
        "finding-hash-no-equals",
    ),
    ("Variable '{}' is never used", "finding-variable-unused"),
    (
        "Statement lambda can be an expression lambda: {}",
        "finding-statement-lambda-result",
    ),
    (
        "Statement lambda can be an expression lambda",
        "finding-statement-lambda",
    ),
    (
        "Lambda can be a method reference: {}",
        "finding-method-reference",
    ),
    ("Anonymous {} can be a lambda", "finding-anonymous"),
    (
        "Integer division before '{}()': the fraction is lost",
        "finding-division-before",
    ),
    (
        "Parameter '{}' shadows the name '{}' of the enclosing function '{}' (line {})",
        "finding-shadows-param-function",
    ),
    (
        "Parameter '{}' shadows the name '{}' of the module (line {})",
        "finding-shadows-param-module",
    ),
    (
        "Local variable '{}' shadows the name '{}' of the enclosing function '{}' (line {})",
        "finding-shadows-local-function",
    ),
    (
        "Local variable '{}' shadows the name '{}' of the module (line {})",
        "finding-shadows-local-module",
    ),
    (
        "Method '{}' does not use 'self'; it could be a static method or a function",
        "finding-no-self",
    ),
    ("Name '{}' is not defined", "finding-name-undefined"),
    (
        "Local variable '{}' is never read",
        "finding-local-never-read",
    ),
    (
        "Duplicate property key `{}` (also on line {})",
        "finding-duplicate-key-line",
    ),
    (
        "Duplicate property key `{}` (also on lines {})",
        "finding-duplicate-key-lines",
    ),
    (
        "Trailing spaces in the value of `{}`",
        "finding-trailing-spaces",
    ),
    (
        "`{}` is missing in the bundle's {}",
        "finding-missing-in-bundle",
    ),
    ("Method '{}()' is never used", "finding-never-used-method"),
    ("Class '{}' is never used", "finding-never-used-class"),
    (
        "Interface '{}' is never used",
        "finding-never-used-interface",
    ),
    ("Enum '{}' is never used", "finding-never-used-enum"),
    ("Record '{}' is never used", "finding-never-used-record"),
    (
        "Annotation type '{}' is never used",
        "finding-never-used-annotation-type",
    ),
    ("Field '{}' is never used", "finding-never-used-field"),
    ("Function '{}' is never used", "finding-never-used-function"),
    ("Property '{}' is never used", "finding-never-used-property"),
    ("Object '{}' is never used", "finding-never-used-object"),
    (
        "Enum class '{}' is never used",
        "finding-never-used-enum-class",
    ),
    (
        "Annotation class '{}' is never used",
        "finding-never-used-annotation-class",
    ),
    ("No bean named '{}' of type {}", "finding-no-bean-named"),
    ("No bean of type {} found", "finding-no-bean"),
    (
        "{} beans of type {} ({}); mark one @Alternative @Priority or add @Named",
        "finding-beans-alternative",
    ),
    (
        "{} beans of type {} ({}); mark one @Primary or add @Named",
        "finding-beans-named",
    ),
    (
        "{} beans of type {} ({}); mark one @Primary or add @Qualifier",
        "finding-beans-qualifier",
    ),
    (
        "Property '{}' is not defined in the application configuration",
        "finding-key-undefined",
    ),
    (
        "Field injection: constructor injection is recommended",
        "finding-field-injection",
    ),
    ("Repeated word \"{}\"", "finding-repeated-word"),
    ("Use \"{}\" before \"{}\"", "finding-use-before"),
    ("Typo: \"{}\" (did you mean \"{}\"?)", "finding-typo-meant"),
    ("Typo: \"{}\"", "finding-typo"),
    (
        "Mixed spelling: \"{}\" here, \"{}\" elsewhere in this text",
        "finding-mixed-spelling",
    ),
    (
        "American spelling \"{}\" (British English: \"{}\")",
        "finding-american",
    ),
    (
        "British spelling \"{}\" (American English: \"{}\")",
        "finding-british",
    ),
];
const TITLES: &[(&str, &str)] = &[
    ("Replace with '{}'", "fix-replace-with"),
    (
        "Replace with method reference",
        "fix-replace-method-reference",
    ),
    (
        "Replace with expression lambda",
        "fix-replace-expression-lambda",
    ),
    ("Replace with lambda", "fix-replace-lambda"),
    ("Remove the repeated word", "fix-remove-repeated-word"),
    ("Assign the result to '{}'", "fix-assign-result"),
    ("Add 'final' modifier", "fix-add-final"),
    ("Make method static", "fix-make-static"),
    ("Import '{}' from '{}'", "fix-import-from"),
    ("Import '{}'", "fix-import"),
    ("Remove unused import", "fix-remove-unused-import"),
    ("Create parameter '{}'", "fix-create-parameter"),
    ("Remove assignment target", "fix-remove-target"),
    ("Remove statement", "fix-remove-statement"),
    ("Remove property", "fix-remove-property"),
    ("Remove trailing spaces", "fix-remove-trailing-spaces"),
    ("Add missing translation to {}", "fix-add-translation"),
    ("Save '{}' to project dictionary", "fix-save-word"),
    ("Ignore '{}'", "fix-ignore"),
    ("Apply all writing suggestions in file", "fix-apply-writing"),
    ("Safe delete '{}'", "fix-safe-delete"),
    ("Simplify to '{}'", "fix-simplify-to"),
    ("Delete the assignment", "fix-delete-assignment"),
    ("Remove redundant cast", "fix-remove-cast"),
    ("Remove variable '{}'", "fix-remove-variable"),
    ("Optimize imports", "fix-optimize-imports"),
    ("ESLint: Fix current file", "fix-eslint-current-file"),
    ("ESLint: Fix '{}'", "fix-eslint-rule"),
];
// TABLES-END
// not-shown-to-here

/// What stands before an own finding's words in the editor: the product, or the framework whose
/// checks report it. None of these is a language server's source name.
// not-shown-from: names of products, compared
const SOURCES: [&str; 5] = [
    "Ferris IDEA: ",
    "Spring: ",
    "Quarkus: ",
    "Micronaut: ",
    "Jakarta EE: ",
];
// not-shown-to-here

/// `english` in the words of `table`: of all sentences that fit, the one that says most. The
/// values are names from the code and are never looked up themselves.
fn of(table: &[(&str, &str)], english: &str) -> Option<String> {
    let (_, id, values) = table
        .iter()
        .filter_map(|(pattern, id)| {
            let values = parts(pattern, english)?;
            Some((pattern.len() - 2 * values.len(), *id, values))
        })
        .max_by_key(|(literal, ..)| *literal)?;
    if values.is_empty() {
        return Some(message(id));
    }
    let args: Vec<(&str, Arg<'_>)> = ["a", "b", "c", "d"]
        .into_iter()
        .zip(&values)
        .map(|(name, value)| (name, Arg::from(*value)))
        .collect();
    Some(message_with(id, &args))
}

/// The message of an own inspection in the window's language; anything else stays.
pub(crate) fn said(english: &str) -> String {
    of(MESSAGES, english).unwrap_or_else(|| english.to_owned())
}

/// A problem's message as the window shows it: `inspection` is the own inspection that found it,
/// if that is known. Without one, only a message with an own source in front is looked up.
pub(crate) fn problem(message: &str, inspection: Option<&str>) -> String {
    let own = SOURCES
        .iter()
        .find_map(|s| Some((*s, message.strip_prefix(s)?)));
    match own {
        // not-shown: the product's or framework's name before the message
        Some((source, rest)) => format!("{source}{}", said(rest)),
        None if inspection.is_some() => said(message),
        None => message.to_owned(),
    }
}

/// The title of an own fix as the window shows it. The English title stays the key it is applied
/// by. A title that names an inspection names it in the window's language.
pub(crate) fn title(english: &str) -> String {
    of(TITLES, english).unwrap_or_else(|| crate::inspection_words::action_title(english))
}

#[cfg(test)]
#[path = "finding_words_tests.rs"]
mod tests;
