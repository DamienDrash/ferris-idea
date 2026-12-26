//! `SPEC-0383` AK-5: the client's text operations (`assets/ot.js`) agree with the backend's on
//! random documents with characters outside the BMP. The script runs in Node; without Node the test
//! is skipped, unless `FERRIS_IDEA_REQUIRE_TOOLS` is set (the CI), where it fails.

use std::io::Write;
use std::process::{Command, Stdio};

use ferris_idea_session::ot::{Op, TextOp};
use ferris_idea_session::testing::Rng;
use serde_json::{Value, json};

const OT_JS: &str = include_str!("../assets/ot.js");
const ALPHABET: [&str; 6] = ["a", "b", "ü", "日", "😀", "\n"];

fn text(rng: &mut Rng, n: usize) -> String {
    (0..n)
        .map(|_| ALPHABET[rng.below(ALPHABET.len())])
        .collect()
}

/// A random edit of a text of `len` scalars: sorted ranges that do not overlap.
fn edit(rng: &mut Rng, len: usize) -> TextOp {
    let mut ops = Vec::new();
    let mut at = 0;
    while at <= len && rng.below(3) != 0 {
        let start = at + rng.below(len - at + 1);
        let delete = rng.below((len - start).min(3) + 1);
        let count = rng.below(3);
        let insert = text(rng, count);
        ops.push(Op {
            at: start,
            delete,
            insert,
        });
        at = start + delete + 1;
    }
    TextOp::from_ops(len, &ops).unwrap()
}

/// Whether a missing Node fails the test instead of skipping it: the CI sets
/// `FERRIS_IDEA_REQUIRE_NODE=1` (or `FERRIS_IDEA_REQUIRE_TOOLS` for every tool).
fn node_required() -> bool {
    std::env::var_os("FERRIS_IDEA_REQUIRE_NODE").is_some_and(|v| !v.is_empty() && v != "0")
        || std::env::var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_some()
}

#[test]
fn spec0383_ak5_the_clients_text_operations_agree_with_the_backend() {
    let mut rng = Rng::new(383);
    let mut cases = Vec::new();
    for _ in 0..300 {
        let n = rng.below(12);
        let base = text(&mut rng, n);
        let m = rng.below(12);
        let after = text(&mut rng, m);
        let a = edit(&mut rng, n);
        let b = edit(&mut rng, n);
        let next = edit(&mut rng, a.target_len());
        let (a2, b2) = TextOp::transform(&a, &b).unwrap();
        let composed = a.compose(&next).unwrap();
        cases.push(json!({
            "base": base, "after": after, "len": n,
            "a": a.to_ops(), "b": b.to_ops(), "next": next.to_ops(),
            "expect": {
                "a_applied": a.apply_str(&base).unwrap(),
                "a2": a2.to_ops(), "b2": b2.to_ops(), "composed": composed.to_ops(),
                "diff_applied": after,
            },
        }));
    }
    let script = format!(
        "{OT_JS}\n;const cases = JSON.parse(require('fs').readFileSync(0, 'utf8'));\n\
         const out = cases.map((c) => {{\n\
           const a = ot.fromOps(c.len, c.a), b = ot.fromOps(c.len, c.b);\n\
           const aLen = Array.from(ot.apply(c.base, a)).length;\n\
           const [a2, b2] = ot.transform(a, b);\n\
           return {{ a_applied: ot.apply(c.base, a), a2: ot.toOps(a2), b2: ot.toOps(b2),\n\
             composed: ot.toOps(ot.compose(a, ot.fromOps(aLen, c.next))),\n\
             diff_applied: ot.apply(c.base, ot.diff(c.base, c.after)) }};\n\
         }});\n\
         process.stdout.write(JSON.stringify(out));"
    );
    let child = Command::new("node")
        .arg("-e")
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) if !node_required() => {
            eprintln!("skipped: node not found ({e})");
            return;
        }
        Err(e) => panic!("required tool missing: node ({e})"),
    };
    let input = serde_json::to_vec(&cases).unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let got: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    for (case, got) in cases.iter().zip(&got) {
        let normal = |v: &Value| -> Value {
            v.as_array().map_or(v.clone(), |ops| {
                ops.iter()
                    .map(|o| {
                        json!({"at": o["at"], "delete": o["delete"].as_u64().unwrap_or(0),
                        "insert": o["insert"].as_str().unwrap_or("")})
                    })
                    .collect()
            })
        };
        for key in ["a_applied", "a2", "b2", "composed", "diff_applied"] {
            assert_eq!(
                normal(&got[key]),
                normal(&case["expect"][key]),
                "{key} of {case}"
            );
        }
    }
}
