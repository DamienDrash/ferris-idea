#!/usr/bin/env node
// The built engine as the browser loads it, called the wrong way: no size and no address from outside may harm it
// (SPEC-0390 behaviour 6). Run by web-try/engine.sh.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const file = new URL("../parts/engine.wasm", import.meta.url);
const module = new WebAssembly.Module(readFileSync(file));
assert.deepEqual(WebAssembly.Module.imports(module), [], "the engine asks the page for nothing");
assert.deepEqual(WebAssembly.Module.exports(module).map((e) => e.name).sort(), ["call", "calloc", "fault", "free", "malloc", "memory", "realloc", "reserve", "start"]);
const { memory, start, reserve, call, fault, malloc, realloc, free } = new WebAssembly.Instance(module, {}).exports;
start();

const answer = (at) => {
  const length = new DataView(memory.buffer).getUint32(at, true);
  return JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, at + 4, length)));
};
const ask = (method, params, off = 0) => {
  const request = new TextEncoder().encode(JSON.stringify({ method, params }));
  const room = reserve(request.length);
  new Uint8Array(memory.buffer, room, request.length).set(request);
  return answer(call(request.length + off));
};
const files = { "a.java": "class A {}\n", "b.yaml": "a: 1\n", "c.md": "# A\n", "d.xml": "<a/>", "e.py": "x = 1\n", "f.sql": "select 1", "g.json": '{"a": 1}', "h.js": "let a = 1;" };
assert.equal(ask("project.load", { files }).result.files, 8);
for (const path of Object.keys(files)) assert.ok(ask("doc.open", { path }).result.spans.length, path);

for (const size of [0, 8 * 1024 * 1024 + 1, -1]) {
  assert.equal(reserve(size), 0, "room for " + size);
  assert.match(answer(call(size)).error, /reserved/);
}
for (const off of [-1, 1, 1 << 30]) assert.match(ask("fs.list", { path: "." }, off).error, /reserved/);

const block = malloc(64);
for (const wrong of [0, 1, 8, block + 16, memory.buffer.byteLength + 16, -16]) {
  free(wrong);
  if (wrong) assert.equal(realloc(wrong, 8), 0, "address " + wrong);
}
assert.equal(malloc(-1), 0);
free(block);
free(block);

// All of it did no harm: an edit still works in every language.
for (const path of Object.keys(files)) assert.equal(ask("doc.type", { path, text: " ", anchor: 0, head: 0 }).result.text, " " + files[path]);

// The database in the same module, after and beside the grammars (SPEC-0390 v2).
const sample = (name) => readFileSync(new URL("../sample/data/" + name, import.meta.url), "utf8");
const day = Date.UTC(2026, 11, 26, 12);
const run = (sql) => { const { result, error } = ask("database.run", { sql, now: day }); assert.equal(error, undefined, sql); return result; };
const random = () => [...crypto.getRandomValues(new Uint8Array(64))];
assert.match(ask("database.run", { sql: "SELECT 1" }).error, /not open/);
const first = ask("database.open", { sql: sample("schema.sql") + sample("rows.sql"), now: day, random: random() }).result;
assert.deepEqual(first.tables.map((t) => [t.name, t.rows]), [["books", 6], ["order_lines", 14], ["orders", 8]]);
assert.deepEqual(run("SELECT date('now')").rows, [[["t", "2026-12-26"]]]);
assert.match(run("SELECT datetime('now', 'localtime')").error, /local time/);
const [[a, b]] = run("SELECT random(), random()").rows;
assert.notEqual(a[1], b[1]);
const endless = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT ";
assert.equal(run("CREATE TABLE big AS " + endless + "randomblob(1000) AS b FROM n").error, "database or disk is full");
assert.equal(run("SELECT count(*) FROM (" + endless + "randomblob(900000) AS b FROM n ORDER BY b)").error, "out of memory");
assert.ok(memory.buffer.byteLength < 160 * 1024 * 1024, "memory " + memory.buffer.byteLength);
const image = run("DELETE FROM order_lines").image;
const kept = new Uint8Array(memory.buffer, image.at, image.length).slice();
run("DROP TABLE order_lines");
const restore = (bytes) => { const room = reserve(bytes.length); new Uint8Array(memory.buffer, room, bytes.length).set(bytes); return answer(call(bytes.length)); };
assert.deepEqual(restore(kept).result.tables.map((t) => t.rows), [6, 0, 8]);
assert.match(restore(kept.slice(0, 700).fill(9, 16)).error, /./);
assert.match(ask("database.run", { sql: "SELECT 1" }).error, /not open/);
assert.equal(ask("doc.type", { path: "a.java", text: "x", anchor: 0, head: 0 }).result.text, "x " + files["a.java"]);
assert.equal(answer(fault()), null);
console.log("engine.wasm: ok");
