//! Texts of the questions about security (SPEC-0369 behaviours 33 and 34): they come from the
//! bundled files only, whatever language of their own a person uses.

use std::fmt;

use crate::Arg;

/// The line in the head of an English file that protects every message in it.
pub const MARK: &str = "### protected: bundled texts only";

/// A text of a protected message, made by [`protected!`](crate::protected!).
///
/// The functions that draw a question about security take this type. The ordinary
/// [`t!`](crate::t!) gives a `String`, and there is no way from a `String` that is not named
/// [`Protected::english`], so an ordinary message in such a question does not compile:
///
/// ```compile_fail
/// let title: ferris_idea_i18n::Protected = ferris_idea_i18n::t!("welcome-open").into();
/// ```
///
/// ```
/// let title = ferris_idea_i18n::protected!("share-title");
/// assert_eq!(title.as_str(), "Share This Project");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Protected(String);

impl Protected {
    /// A text that is not a message: an English sentence with values in it that has not moved to
    /// a protected file yet, a name, or the words of another program. Never for the result of
    /// [`t!`](crate::t!); `scripts/check-locales.py` rejects that.
    pub fn english(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[doc(hidden)]
    pub fn message(id: &str, args: &[(&str, Arg<'_>)]) -> Self {
        Self(crate::current().format_bundled(id, args))
    }
}

/// A fixed English text: it cannot be changed, so it is protected already.
impl From<&'static str> for Protected {
    fn from(text: &'static str) -> Self {
        Self(text.to_owned())
    }
}

impl From<Protected> for String {
    fn from(text: Protected) -> Self {
        text.0
    }
}

impl fmt::Display for Protected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A protected message by id, with arguments as [`t!`](crate::t!) takes them. The id lives in an
/// English file with the line [`MARK`]; `scripts/check-locales.py` rejects any other.
#[macro_export]
macro_rules! protected {
    ($id:expr $(,)?) => {
        $crate::Protected::message($id, &[])
    };
    ($id:expr, $($key:ident = $value:expr),+ $(,)?) => {
        $crate::Protected::message($id, &[$((stringify!($key), $crate::Arg::from($value))),+])
    };
}
