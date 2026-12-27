//! The engine of the page on which people try the editor in the browser (SPEC-0390): a project held in memory, its open documents with the
//! desktop's editor commands and undo, colours and symbols from the desktop's syntax module, and search; and a SQLite database, used by a second instance.
//! The page calls it as it would call a session: a method and its parameters, a JSON answer. Offsets in
//! calls and answers count UTF-16 units, as the browser does.

#[cfg(any(target_arch = "wasm32", test))]
mod alloc;
mod database;
#[path = "../../../crates/languages/src/folding.rs"]
#[allow(dead_code)]
mod folding;
#[path = "../../../crates/core/src/fuzzy.rs"]
#[allow(dead_code)]
mod fuzzy;
#[path = "../../../crates/languages/src/java_reassigned.rs"]
mod java_reassigned;
mod project;
#[path = "../../../crates/database/src/script.rs"]
#[allow(dead_code)]
mod script;
mod sql;
#[path = "../../../crates/database/src/sql_colours.rs"]
mod sql_colours;

/// `crates/languages/src/syntax.rs`, with the grammars the sample project does not need left out.
#[allow(dead_code)]
mod syntax {
    include!(concat!(env!("OUT_DIR"), "/syntax.rs"));
}

/// Stands for a grammar that was left out. `project.rs` never asks for one: see `GRAMMARS`.
#[allow(dead_code)]
mod absent {
    use tree_sitter_language::LanguageFn;
    pub const LANGUAGE: LanguageFn = tree_sitter_json::LANGUAGE;
    pub const LANGUAGE_TSX: LanguageFn = LANGUAGE;
    pub const LANGUAGE_TYPESCRIPT: LanguageFn = LANGUAGE;
    pub const LANGUAGE_PHP: LanguageFn = LANGUAGE;
    pub const LANGUAGE_XML: LanguageFn = LANGUAGE;
    pub fn language() -> tree_sitter::Language {
        LANGUAGE.into()
    }
    pub const HIGHLIGHTS_QUERY: &str = "";
    pub const HIGHLIGHT_QUERY: &str = "";
    pub const JSX_HIGHLIGHT_QUERY: &str = "";
    pub const XML_HIGHLIGHT_QUERY: &str = "";
    pub const TAGS_QUERY: &str = "";
}

/// What `LanguageId::detect` asks on the desktop; the page has no settings that override a name.
mod file_types {
    pub struct Type {
        pub language: Option<crate::LanguageId>,
    }
    pub fn detect(path: &std::path::Path) -> Type {
        Type {
            language: crate::LanguageId::detect_by_name(path),
        }
    }
}

#[allow(dead_code)]
mod keys {
    include!(concat!(env!("OUT_DIR"), "/keys.rs"));
}

use std::cell::RefCell;
use std::path::Path;

pub use project::Project;
use serde_json::{Value, json};

include!(concat!(env!("OUT_DIR"), "/language.rs"));
include!(concat!(env!("OUT_DIR"), "/dialect.rs"));

/// The largest request, in bytes: far more than an edit of the sample needs.
pub const MOST: usize = 8 * 1024 * 1024;

#[derive(Default)]
struct Engine {
    input: Vec<u8>,
    output: Vec<u8>,
    project: Project,
    /// Filled only in the instance that runs in the page's worker.
    database: database::Database,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::default());
    /// Why the engine stopped, laid out as an answer of [`call`]; `null` until then.
    static FAULT: RefCell<Vec<u8>> = RefCell::new(laid_out("null"));
}

/// The length of a text as a little-endian `u32`, then the text.
fn laid_out(body: &str) -> Vec<u8> {
    let length = u32::try_from(body.len()).expect("an answer is shorter than 4 GB");
    [&length.to_le_bytes(), body.as_bytes()].concat()
}

/// Called once before anything else: from then on a fault leaves its reason for [`fault`].
// SAFETY: no other `start` is in the module, and the function takes nothing from its caller.
#[unsafe(no_mangle)]
pub extern "C" fn start() {
    std::panic::set_hook(Box::new(|info| {
        let reason = laid_out(&json!(info.to_string()).to_string());
        FAULT.with_borrow_mut(|out| *out = reason);
    }));
}

/// Where the reason of the fault is that stopped the engine; it takes no call after one.
// SAFETY: no other `fault` is in the module, and the function takes nothing from its caller.
#[unsafe(no_mangle)]
pub extern "C" fn fault() -> *const u8 {
    FAULT.with_borrow(Vec::as_ptr)
}

/// Room for one request of `len` bytes, or null for none and for more than [`MOST`]. The page writes the
/// request there and calls [`call`] with the same length; the room is good until then.
// SAFETY: no other `reserve` is in the module; every `len` is allowed.
#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    ENGINE.with_borrow_mut(|e| {
        e.input = Vec::new();
        if len == 0 || len > MOST {
            return std::ptr::null_mut();
        }
        e.input.resize(len, 0);
        e.input.as_mut_ptr()
    })
}

/// Carries out the request `{method, params}` in the room, or opens the database whose image is there, and answers where the reply is: its length as a
/// little-endian `u32`, then `{result}` or `{error}` as JSON. The room is given up: a second call without a new
/// [`reserve`], or a `len` other than the one asked for, is answered with an error.
// SAFETY: no other `call` is in the module; `len` is only compared and never used to reach memory.
#[unsafe(no_mangle)]
pub extern "C" fn call(len: usize) -> *const u8 {
    ENGINE.with_borrow_mut(|e| {
        let input = std::mem::take(&mut e.input);
        let answer = if input.is_empty() || input.len() != len {
            Err(format!(
                "a request of {len} bytes where {} were reserved",
                input.len()
            ))
        } else if input.starts_with(database::IMAGE) {
            e.database.restore(&input)
        } else {
            serde_json::from_slice::<Value>(&input)
                .map_err(|error| format!("not a request: {error}"))
                .and_then(|r| match r["method"].as_str().unwrap_or_default() {
                    method if method.starts_with("database.") => {
                        e.database.call(method, &r["params"])
                    }
                    method => e.project.call(method, &r["params"]),
                })
        };
        let answer = match answer {
            Ok(result) => json!({ "result": result }),
            Err(error) => json!({ "error": error }),
        };
        e.output = laid_out(&answer.to_string());
        e.output.as_ptr()
    })
}

#[cfg(test)]
mod calls;
