//! The problems of one document as the editor shows them (`SPEC-0042` v32 behaviour 51): the list
//! the server published last together with the one it handed out on request.

use serde_json::Value;

/// What a server has said about a document.
#[derive(Debug, Default)]
pub(crate) struct DocProblems {
    /// Version of the text the server was sent last; 0 for a file that is not open.
    version: i64,
    published: Vec<Value>,
    /// The list handed out on request, with the version of the text it is about.
    asked: Option<(i64, Vec<Value>)>,
}

impl DocProblems {
    /// The text `version` is about to be sent.
    pub(crate) fn sent(&mut self, version: i64) {
        self.version = version;
    }

    /// Takes a published list. One that names an older version adds nothing, it only removes
    /// what it no longer has (behaviour 51d).
    pub(crate) fn publish(&mut self, version: Option<i64>, list: &[Value]) {
        if version.is_some_and(|v| v < self.version) {
            self.published.retain(|p| list.contains(p));
        } else {
            self.published = list.to_vec();
        }
    }

    /// Takes the answer to a request sent for `version`; returns whether it is news for the
    /// current text (behaviour 51b).
    pub(crate) fn answer(&mut self, version: i64, list: Vec<Value>) -> bool {
        let answer = Some((version, list));
        if version != self.version || self.asked == answer {
            return false;
        }
        self.asked = answer;
        true
    }

    /// Whether the current text has been asked about.
    pub(crate) fn answered(&self) -> bool {
        self.asked.as_ref().is_some_and(|(v, _)| *v == self.version)
    }

    /// Everything known about the current text, a problem in both lists once (behaviour 51c).
    pub(crate) fn shown(&self) -> Vec<Value> {
        let mut all = self.published.clone();
        if let Some((version, asked)) = &self.asked
            && *version == self.version
        {
            let new = |d: &&Value| !self.published.iter().any(|p| same(p, d));
            all.extend(asked.iter().filter(new).cloned());
        }
        all
    }
}

fn same(a: &Value, b: &Value) -> bool {
    a.pointer("/range/start") == b.pointer("/range/start")
        && a["severity"] == b["severity"]
        && (a["message"] == b["message"] || (!a["code"].is_null() && a["code"] == b["code"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(line: u32, code: &str, message: &str) -> Value {
        json!({"range": {"start": {"line": line, "character": 0}}, "severity": 1,
               "code": code, "message": message})
    }

    /// SPEC-0042 AK-58 (v32, behaviour 51c): the compiler's and the server's own word for one
    /// error are one problem; another line or another code is another one.
    #[test]
    fn a_problem_in_both_lists_is_shown_once() {
        let mut p = DocProblems::default();
        p.sent(1);
        let compiler = at(3, "E0308", "mismatched types");
        p.publish(Some(1), std::slice::from_ref(&compiler));
        let (line, code) = (at(4, "E0308", "own"), at(3, "E0583", "own"));
        assert!(p.answer(1, vec![at(3, "E0308", "own"), line.clone(), code.clone()]));
        assert_eq!(p.shown(), [compiler, line, code]);
    }
}
