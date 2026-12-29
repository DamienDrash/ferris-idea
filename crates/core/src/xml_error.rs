//! Why a file is not readable as XML, for the message the person sees.

use std::error::Error;

/// The error with its causes: since `quick-xml` 0.43 the error itself only says "syntax error" or
/// "ill-formed XML", and what is wrong stands in its source.
pub fn xml_reason(error: &(dyn Error + 'static)) -> String {
    let mut out = error.to_string();
    let mut cause = error.source();
    while let Some(e) = cause {
        out.push_str(": ");
        out.push_str(&e.to_string());
        cause = e.source();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_names_what_is_wrong() {
        let mut reader = quick_xml::Reader::from_str("<a></b>");
        reader.read_event().unwrap();
        let reason = xml_reason(&reader.read_event().unwrap_err());
        assert!(reason.contains("`</a>`"), "{reason}");
        assert!(reason.contains("`</b>`"), "{reason}");
    }
}
