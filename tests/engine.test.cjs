const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");

function loadEngine() {
  let stopped = false;
  const canvas = { id: "nexus-engine-surface" };
  const host = {
    isConnected: true,
    querySelector(selector) {
      assert.equal(selector, "#nexus-engine-surface");
      return { remove() { this.removed = true; } };
    }
  };
  const window = {
    NexusViewer: {
      mount(target, rendererFactory) {
        assert.equal(target, host);
        return { canvas, renderer: { stop() { stopped = true; } } };
      }
    }
  };
  const context = { window };
  const source = fs.readFileSync(path.join(__dirname, "../extension/nexus-engine.js"), "utf8");
  vm.runInNewContext(source, context);
  return { api: window.NexusEngine, host, canvas, stopped: () => stopped };
}

test("engine starts through the viewer adapter and reports diagnostics", () => {
  const engine = loadEngine();
  const started = engine.api.start(engine.host, () => ({}));
  assert.equal(started.surface, engine.canvas);
  assert.deepEqual(JSON.parse(JSON.stringify(engine.api.diagnostics())), {
    started: true, rendererAvailable: true, hostConnected: true
  });
});

test("engine rejects duplicate starts and stop releases renderer", () => {
  const engine = loadEngine();
  engine.api.start(engine.host, () => ({}));
  assert.throws(() => engine.api.start(engine.host, () => ({})), /already started/);
  engine.api.stop();
  assert.equal(engine.stopped(), true);
  assert.deepEqual(JSON.parse(JSON.stringify(engine.api.diagnostics())), {
    started: false, rendererAvailable: false, hostConnected: false
  });
});

test("engine requires the viewer adapter", () => {
  const window = {};
  const context = { window };
  const source = fs.readFileSync(path.join(__dirname, "../extension/nexus-engine.js"), "utf8");
  vm.runInNewContext(source, context);
  assert.throws(() => window.NexusEngine.start({}, () => ({})), /NexusViewer adapter/);
});
