// The API of response handler scripts (SPEC-0046 v7 behaviour 13): `client` and `response`.
// Evaluated before the script; returns a function that takes the input as JSON text and returns
// the function that reads the results. Nothing here reaches outside the engine: the only way out
// is the result text, which the process checks and limits before it is used.
(function (input) {
  "use strict";
  const parse = JSON.parse;
  const stringify = JSON.stringify;
  const toText = String;
  const keys = Object.keys;
  const has = Object.prototype.hasOwnProperty;
  const freeze = Object.freeze;
  const define = Object.defineProperty;
  const data = parse(input);
  const state = { tests: [], log: [], globals: data.globals, changed: [] };

  function text(value) {
    if (typeof value === "string") {
      return value;
    }
    try {
      if (typeof value === "object" && value !== null) {
        return stringify(value);
      }
      return toText(value);
    } catch (e) {
      return "[value that cannot be shown]";
    }
  }

  function changed(name) {
    for (let i = 0; i < state.changed.length; i++) {
      if (state.changed[i] === name) {
        return;
      }
    }
    state.changed[state.changed.length] = name;
  }

  const global = freeze({
    set(name, value) {
      const n = text(name);
      state.globals[n] = text(value);
      changed(n);
    },
    get(name) {
      const n = text(name);
      return has.call(state.globals, n) ? state.globals[n] : null;
    },
    isEmpty() {
      return keys(state.globals).length === 0;
    },
    clear(name) {
      const n = text(name);
      if (has.call(state.globals, n)) {
        delete state.globals[n];
        changed(n);
      }
    },
    clearAll() {
      const all = keys(state.globals);
      for (let i = 0; i < all.length; i++) {
        delete state.globals[all[i]];
        changed(all[i]);
      }
    },
  });

  const client = freeze({
    global: global,
    test(name, check) {
      const entry = { name: text(name), passed: true, message: null };
      state.tests[state.tests.length] = entry;
      try {
        if (typeof check === "function") {
          check();
        }
      } catch (e) {
        entry.passed = false;
        entry.message =
          e !== null && typeof e === "object" && "message" in e ? text(e.message) : text(e);
      }
    },
    assert(condition, message) {
      if (!condition) {
        throw new Error(message === undefined ? "Assertion failed" : text(message));
      }
    },
    log() {
      let line = "";
      for (let i = 0; i < arguments.length; i++) {
        line += (i > 0 ? " " : "") + text(arguments[i]);
      }
      state.log[state.log.length] = line;
    },
  });

  const list = data.response.headers;
  function lower(s) {
    return toText(s).toLowerCase();
  }
  const headers = freeze({
    valueOf(name) {
      const n = lower(name);
      for (let i = 0; i < list.length; i++) {
        if (lower(list[i][0]) === n) {
          return list[i][1];
        }
      }
      return null;
    },
    valuesOf(name) {
      const n = lower(name);
      const out = [];
      for (let i = 0; i < list.length; i++) {
        if (lower(list[i][0]) === n) {
          out[out.length] = list[i][1];
        }
      }
      return out;
    },
  });
  let body = data.response.body;
  if (body !== null && data.response.json) {
    try {
      body = parse(body);
    } catch (e) {
      // Not valid JSON: the script gets the text.
    }
  }
  const response = freeze({
    status: data.response.status,
    headers: headers,
    body: body,
    contentType: freeze({ mimeType: data.response.mimeType, charset: data.response.charset }),
  });
  define(globalThis, "client", { value: client, writable: false, configurable: false });
  define(globalThis, "response", { value: response, writable: false, configurable: false });
  return function () {
    return stringify({
      tests: state.tests,
      log: state.log,
      globals: state.globals,
      changed: state.changed,
    });
  };
})
