// The page's side of the database: one statement at a time goes to the worker. Ending a statement ends the worker;
// the next one opens the image of what was last committed (SPEC-0390 behaviour 23).
"use strict";

const LONGEST = 30_000; // ms a statement may take
// Trusted Types: the policy knows one address and gives it whatever it is asked for.
const WORKER = window.trustedTypes
  ? trustedTypes.createPolicy("database-worker", { createScriptURL: () => "database-worker.js" }).createScriptURL("")
  : "database-worker.js";
const KEPT = " What was committed is still there.";
// Why there is no database here; the page then also links to the installation.
class NoDatabase extends Error {}

class Database {
  // `script` makes the tables and their rows.
  constructor(module, script) {
    Object.assign(this, { module, script, worker: null, spares: [], image: null, waiting: null });
  }

  // The answer of the worker, or an error whose text says what happened to the database.
  ask(message) {
    return new Promise((done, fail) => {
      const timer = setTimeout(() => this.stop(`Stopped after ${LONGEST / 1000} seconds.` + KEPT), LONGEST);
      this.waiting = { done, fail, timer };
      try {
        this.worker.postMessage(message);
      } catch (error) { this.stop(new NoDatabase("This browser cannot give the engine to the database: " + error.message)); }
    });
  }

  settle(how, value) {
    const waiting = this.waiting;
    this.waiting = null;
    clearTimeout(waiting?.timer);
    waiting?.[how](value);
  }

  // Ends whatever runs, at once.
  stop(why) {
    this.worker?.terminate();
    this.worker = null;
    this.settle("fail", why instanceof Error ? why : new Error(why));
  }
  cancel() {
    this.stop("Cancelled." + KEPT);
  }

  // Loads the next two workers before they are needed: a cancel then asks nothing of the network.
  ahead() {
    if (typeof Worker === "undefined") return;
    while (this.spares.length < 2) this.spares.push(this.loaded());
  }
  loaded() {
    const worker = new Worker(WORKER);
    worker.onerror = (event) => {
      event.preventDefault();
      this.spares = this.spares.filter((spare) => spare !== worker);
      if (this.worker === worker) this.stop(new NoDatabase("The database did not arrive whole, or does not start in this browser. Load the page again."));
    };
    return worker;
  }

  // Starts a worker when there is none, with the last image or from the script.
  async ready() {
    if (this.worker) return null;
    if (typeof Worker === "undefined") throw new NoDatabase("This browser has no workers, which the database needs. The editor works without.");
    this.worker = this.spares.shift() || this.loaded();
    this.ahead();
    this.worker.onmessage = ({ data }) => {
      if (data.fault) return this.stop(`The database stopped (${data.fault}).` + KEPT);
      if (data.image) this.image = data.image;
      this.settle("done", data);
    };
    const random = [...crypto.getRandomValues(new Uint8Array(64))];
    const start = this.image ? { image: this.image } : { method: "database.open", params: { sql: this.script, random } };
    return (await this.ask({ module: this.module, ...start })).result;
  }

  // The tables as they are now.
  async tables() {
    return (await this.ready() || await this.run("SELECT 1")).tables;
  }
  async run(sql) {
    await this.ready();
    const { result, time } = await this.ask({ method: "database.run", params: { sql } });
    return { ...result, time };
  }
  // As the sample has it.
  async startOver() {
    this.stop("Stopped.");
    this.image = null;
    return this.tables();
  }
}
