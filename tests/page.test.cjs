const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");

function makePage() {
  const messages = [];
  class FakeXHR {
    constructor() {
      this.responseURL = "https://example.test/model.jt?ticket=secret";
      this.responseType = "text";
      this.responseText = '{"file":"model.jt"}';
      this.status = 200;
    }
    addEventListener(name, callback) { if (name === "loadend") this.listener = callback; }
    getResponseHeader(name) { return name.toLowerCase() === "content-type" ? "application/json" : null; }
    send(...args) { this.sentArgs = args; return "xhr-result"; }
  }
  class FakeMutationObserver { observe() {} }
  class FakeCanvas {}
  const response = {
    url: "https://example.test/api/model?ticket=secret",
    status: 200,
    headers: { get: name => name === "content-type" ? "application/json" : null },
    clone() { return { text: async () => '{"ticket":"model.jt"}' }; }
  };
  const originalFetch = Promise.resolve(response);
  const document = {
    baseURI: "https://example.test/", documentElement: {}, title: "Test", readyState: "complete",
    contains: () => true, querySelector: () => null, querySelectorAll: () => [],
    addEventListener() {}
  };
  const location = { href: "https://example.test/app", origin: "https://example.test" };
  const window = {
    __NEXUS_SITE__: "https://example.test",
    ipc: { postMessage: value => messages.push(JSON.parse(value)) },
    fetch: () => originalFetch,
    addEventListener() {}
  };
  const context = {
    window, document, location, URL, XMLHttpRequest: FakeXHR,
    MutationObserver: FakeMutationObserver, HTMLCanvasElement: FakeCanvas,
    performance: { now: (() => { let n=10; return () => ++n; })() },
    queueMicrotask: callback => callback(), console
  };
  const source = fs.readFileSync(path.join(__dirname, "../core/crates/nexus-engine/src/page.js"), "utf8");
  vm.runInNewContext(source, context);
  return { window, messages, FakeXHR };
}

test("observer installs and reports startup metadata", () => {
  const page = makePage();
  assert.ok(page.window.__NEXUS_PAGE_OBSERVER__);
  assert.equal(page.messages[0].type, "observer-ready");
});

test("XHR is not modified and query signatures are redacted", () => {
  const page = makePage();
  const xhr = new page.FakeXHR();
  assert.equal(xhr.send("original"), "xhr-result");
  assert.deepEqual(xhr.sentArgs, ["original"]);
  xhr.listener();
  assert.ok(page.messages.some(message => message.type === "response"));
  assert.equal(JSON.stringify(page.messages).includes("secret"), false);
  assert.equal(JSON.stringify(page.messages).includes('{"file":"model.jt"}'), false);
});

test("fetch returns the original response and does not leak body or query", async () => {
  const page = makePage();
  const response = await page.window.fetch("/api/model");
  assert.equal(response.status, 200);
  await new Promise(resolve => setImmediate(resolve));
  assert.ok(page.messages.some(message => message.type === "response"));
  assert.equal(JSON.stringify(page.messages).includes("secret"), false);
  assert.equal(JSON.stringify(page.messages).includes('"ticket":"model.jt"'), false);
});
