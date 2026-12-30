const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");

async function makePage() {
  const responses = [];
  const messages = [];
  const requests = [];
  const engine = {
    response(body) { responses.push(body); return JSON.stringify({ problem: null }); },
    report() { return JSON.stringify({ problem: null }); },
    requested(...args) { requests.push(args); },
    times() { return "[]"; }
  };
  class Element {
    constructor() { this.style = {}; this.children = []; this.classList = { contains: () => false }; }
    addEventListener() {}
    cloneNode() { return new Element(); }
    append(...children) { this.children.push(...children); this.firstChild = this.children[0]; }
    add() {}
    getContext() { return {}; }
    closest() { return null; }
    contains() { return false; }
  }
  class XHR {
    addEventListener(name, callback) { if (name === "loadend") this.finished = callback; }
    getResponseHeader() { return "application/json"; }
    send(...args) { this.args = args; return "sent"; }
  }
  const response = {
    url: "https://example.test/api",
    headers: { get: () => "application/json" },
    clone: () => ({ text: async () => '{"file":"model.jt"}' })
  };
  const originalFetch = Promise.resolve(response);
  const document = {
    baseURI: "https://example.test/",
    createElement: () => new Element(),
    querySelector: () => null,
    querySelectorAll: () => []
  };
  const window = {
    fetch: () => originalFetch,
    ipc: { postMessage: value => messages.push(JSON.parse(value)) },
    addEventListener() {}
  };
  const context = {
    window, document, Element, HTMLCanvasElement: Element, XMLHttpRequest: XHR, URL,
    location: { origin: "https://example.test", hash: "" },
    localStorage: { getItem: () => "default", setItem() {} },
    performance: { now: () => 10 },
    WebAssembly: { compile: async () => ({}) },
    wasm_bindgen: { initSync() {}, Engine: class { constructor() { return engine; } } },
    WASM: "", GLUE: "", atob: value => value,
    navigator: { hardwareConcurrency: 1 },
    Blob: class {}, Worker: class { constructor() { throw new Error("unavailable"); } },
    ResizeObserver: class { observe() {} },
    MutationObserver: class { observe() {} },
    Option: class {},
    setTimeout() { return 1; }, clearTimeout() {}, setInterval() {},
    queueMicrotask, console
  };
  context.URL = class extends URL { static createObjectURL() { return "blob:test"; } };
  const source = fs.readFileSync(path.join(__dirname, "../core/crates/nexus-engine/src/page.js"), "utf8");
  vm.runInNewContext(source, context);
  await new Promise(resolve => setImmediate(resolve));
  return { window, XHR, responses, requests, response, originalFetch, messages };
}

test("same-origin fetch forwards text to the engine and preserves the response", async () => {
  const page = await makePage();
  assert.equal(page.window.fetch("/api"), page.originalFetch);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(page.responses, ['{"file":"model.jt"}']);
  assert.deepEqual(page.messages, []);
});

test("XHR forwards same-origin text without changing its arguments", async () => {
  const page = await makePage();
  const xhr = new page.XHR();
  xhr.responseURL = "https://example.test/api";
  xhr.responseType = "text";
  xhr.responseText = '{"file":"another.jt"}';
  assert.equal(xhr.send("original"), "sent");
  assert.deepEqual(xhr.args, ["original"]);
  xhr.finished();
  assert.deepEqual(page.responses, ['{"file":"another.jt"}']);
  assert.deepEqual(page.messages, []);
});

test("cross-origin response bodies are not forwarded", async () => {
  const page = await makePage();
  page.response.url = "https://other.test/api";
  await page.window.fetch("/api");
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(page.responses, []);
  assert.deepEqual(page.requests, []);
});

test("XHR forwards JSON responses and marks JT requests", async () => {
  const page = await makePage();
  const xhr = new page.XHR();
  xhr.responseURL = "https://example.test/api";
  xhr.responseType = "json";
  xhr.response = { file: "part%2ejt" };
  xhr.send();
  xhr.finished();
  assert.deepEqual(page.responses, ['{"file":"part%2ejt"}']);
  assert.deepEqual(page.requests, [[10, 10, true]]);
});

test("notification responses reach the engine without counting as requests", async () => {
  const page = await makePage();
  const xhr = new page.XHR();
  xhr.responseURL = "https://example.test/notification";
  xhr.responseType = "text";
  xhr.responseText = '{"file":"model.jt"}';
  xhr.send();
  xhr.finished();
  assert.deepEqual(page.responses, ['{"file":"model.jt"}']);
  assert.deepEqual(page.requests, []);
});

test("non-text fetch responses are not read and are counted without JT tickets", async () => {
  const page = await makePage();
  page.response.headers.get = () => "application/octet-stream";
  page.response.clone = () => { throw new Error("binary response must not be read"); };
  assert.equal(page.window.fetch("/api"), page.originalFetch);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(page.responses, []);
  assert.deepEqual(page.requests, [[10, 10, false]]);
});
