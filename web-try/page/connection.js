// The connection of this page: the methods a session of `ferris-idea serve` answers over the network
// (`fs.list`, `doc.open`, …) are answered here by the engine in this page. Nothing is sent anywhere.
"use strict";

class PageConnection {
  static async open(engine, files) {
    if (typeof WebAssembly === "undefined") throw new Error("it has no WebAssembly, or it is switched off.");
    const part = async (name, read) => {
      try {
        const answer = await fetch(name);
        if (!answer.ok) throw new Error(answer.status);
        return await read(answer);
      } catch (error) { throw new Error(`${name} did not arrive whole. Load the page again. (${error.message})`); }
    };
    const [module, sample] = await Promise.all([
      part(engine, (answer) => WebAssembly.instantiateStreaming(answer)),
      part(files, (answer) => answer.json()),
    ]);
    const connection = new PageConnection(module.instance.exports);
    connection.call("project.load", { files: sample });
    Object.assign(connection, { module: module.module, sample });
    return connection;
  }

  constructor(engine) {
    this.engine = engine;
    engine.start();
    this.encoder = new TextEncoder();
    this.decoder = new TextDecoder();
  }

  read(at) {
    const length = new DataView(this.engine.memory.buffer).getUint32(at, true);
    return JSON.parse(this.decoder.decode(new Uint8Array(this.engine.memory.buffer, at + 4, length)));
  }

  // Answers at once: typed characters stay in order without a queue.
  call(method, params) {
    return this.send(this.encoder.encode(JSON.stringify({ method, params: params || {} })));
  }

  // One request as bytes: a call, or the image of a database.
  send(request) {
    if (this.stopped) throw new Error(this.stopped);
    const room = this.engine.reserve(request.length); // may grow the memory, which gives it a new buffer
    if (!room) throw new Error("this is too much text for the page.");
    new Uint8Array(this.engine.memory.buffer, room, request.length).set(request);
    let at;
    try {
      at = this.engine.call(request.length);
    } catch (error) {
      this.reason = this.read(this.engine.fault()) || error.message;
      this.stopped = "The editor has stopped. Copy what you want to keep, then load the page again. (" + this.reason + ")";
      throw new Error(this.stopped);
    }
    const answer = this.read(at);
    if (answer.error !== undefined) throw new Error(answer.error);
    return answer.result;
  }
}
