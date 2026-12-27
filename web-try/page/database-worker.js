// The worker of the database: a second instance of the engine, so that a long statement leaves the page free and
// can be ended with the worker (SPEC-0390 behaviour 23). It gets the compiled engine and loads nothing itself but
// connection.js.
"use strict";
importScripts("connection.js");
let connection = null;

onmessage = ({ data }) => {
  try {
    if (data.module) connection = new PageConnection(new WebAssembly.Instance(data.module, {}).exports);
    const start = performance.now();
    const result = data.image ? connection.send(data.image) : connection.call(data.method, { ...data.params, now: Date.now() });
    const time = performance.now() - start;
    const place = result.image;
    const image = place && new Uint8Array(connection.engine.memory.buffer, place.at, place.length).slice();
    postMessage({ result, time, image }, image ? [image.buffer] : []);
  } catch (error) {
    postMessage({ fault: connection?.reason || error.message });
  }
};
