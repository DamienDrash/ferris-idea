//! `SPEC-0383` AK-16 (behaviour 35, ADR-0026 §9): streams on the page's connection (`assets/client.js`), in Node.

use serde_json::json;

mod page;
use page::run;

/// The page's connection carries streams beside its calls. Output
/// waits for whoever draws it, credit goes back only for what was drawn, input keeps to the server's credit, and a
/// sender that keeps to none is ended.
#[test]
fn output_waits_until_it_is_drawn_and_input_for_credit() {
    let steps = r#"
        const went = [];
        WebSocket.OPEN = 1;
        const ws = { readyState: 1, send: (b) => went.push(Array.from(b)) };
        const c = new Connection(ws, () => {}, () => {});
        clearInterval(c.ticker);
        const come = (...frames) => ws.onmessage({ data: new Uint8Array(frames.flatMap((f) => Array.from(f))).buffer });
        const text = (t) => encoder.encode(t);
        const four = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n); return b; };
        const end = (reason) => text(JSON.stringify({ reason }));
        const sizes = () => went.splice(0).map((b) => [b[4], b[8], b.length - 9]);

        // Output and even the end before the answer that names the stream.
        const asked = c.call("term.open");
        went.length = 0;
        come(framed(2, 7, text("he")), framed(2, 7, text("llo")), frame({ jsonrpc: "2.0", id: 1, result: { stream: 7 } }));
        const got = [];
        const one = c.stream((await asked).stream);
        one.read((b) => got.push(decoder.decode(b)), (why) => got.push(["end", why]));
        out.early = [got.splice(0), sizes()];
        one.drawn(5);
        out.credit = Array.from(went.splice(0)[0]);
        come(framed(4, 7, end("exited")), framed(2, 7, text("late")));
        one.drawn(4);
        out.ended = [got.splice(0), one.write(text("x")), sizes()];

        // Input: as much as the credit allows, in small frames, the rest when more credit comes.
        const two = c.stream(8);
        out.taken = [two.write(new Uint8Array(300 * 1024)), two.write(new Uint8Array(1024 * 1024))];
        const first = sizes();
        out.first = [first.length, first.every(([type, id, n]) => type === 2 && id === 8 && n <= 16384), first.reduce((a, s) => a + s[2], 0)];
        come(framed(3, 8, four(10)));
        out.more = sizes();
        come(framed(3, 8, four(1 << 20)));
        out.rest = sizes().reduce((a, s) => a + s[2], 0);

        // A frame in two messages, and a sender that keeps to no credit.
        const parts = framed(2, 8, text("cut"));
        two.read((b) => got.push(b.length), (why) => got.push(why));
        come(parts.slice(0, 6));
        come(parts.slice(6));
        come(framed(2, 8, new Uint8Array(256 * 1024)));
        come(framed(2, 8, text("still")));
        out.flood = [got.splice(0), sizes()];
        const three = c.stream(9);
        three.read(() => {}, (why) => got.push(why));
        ws.onclose({ reason: "" });
        out.closed = got;
        "#;
    let Some(out) = run(steps) else {
        return;
    };
    assert_eq!(
        out["early"],
        json!([["he", "llo"], []]),
        "no credit unasked"
    );
    assert_eq!(
        out["credit"],
        json!([0, 0, 0, 9, 3, 0, 0, 0, 7, 0, 0, 0, 5])
    );
    assert_eq!(out["ended"], json!([[["end", "exited"]], false, []]));
    assert_eq!(out["taken"], json!([true, false]));
    assert_eq!(out["first"], json!([16, true, 256 * 1024]));
    assert_eq!(out["more"], json!([[2, 8, 10]]));
    assert_eq!(out["rest"], 300 * 1024 - 256 * 1024 - 10);
    let refused = r#"{"reason":"too_large"}"#.len();
    assert_eq!(out["flood"], json!([[3, "too_large"], [[4, 8, refused]]]));
    assert_eq!(out["closed"], json!(["connection closed"]));
}
