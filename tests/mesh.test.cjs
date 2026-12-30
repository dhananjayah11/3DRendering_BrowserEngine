const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const source = fs.readFileSync(path.join(__dirname, "../extension/nexus-renderer.js"), "utf8");
assert.match(source, /WebGL2RenderingContext|webgl2/i);
assert.match(source, /create/i);
console.log("Nexus renderer source smoke test: PASS");
