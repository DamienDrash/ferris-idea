//! A sentence a view keeps and words when it draws (`SPEC-0369` behaviour 14): it follows a change
//! of the language while it stands there. What another program or crate said stays as it was said.

use std::fmt;
use std::sync::Arc;

/// A kept sentence: `Said::new(move || t!("conn-removed", name = name.as_str()))`.
#[derive(Clone)]
pub struct Said(Arc<dyn Fn() -> String + Send + Sync>);

impl Said {
    /// The sentence `words` makes, in the language of the window at that moment.
    pub fn new(words: impl Fn() -> String + Send + Sync + 'static) -> Self {
        Self(Arc::new(words))
    }

    /// The sentence in the window's language.
    pub fn text(&self) -> String {
        (self.0)()
    }

    /// Whether `other` is this very sentence, not only one that reads the same.
    pub fn is(&self, other: &Said) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl From<String> for Said {
    fn from(text: String) -> Self {
        Self::new(move || text.clone())
    }
}

impl From<&str> for Said {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl fmt::Debug for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_sentence_is_worded_when_it_is_read() {
        let said = Said::new(|| ferris_idea_i18n::t!("common-close"));
        assert_eq!(said.text(), ferris_idea_i18n::t!("common-close"));
        assert!(said.is(&said.clone()));
        assert!(!said.is(&Said::from(said.text())));
        assert_eq!(
            Said::from("as it was said".to_owned()).text(),
            "as it was said"
        );
    }
}
