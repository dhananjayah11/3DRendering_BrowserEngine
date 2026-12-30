const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..");
for (const file of [
  "extension/content.js", "extension/nexus-discovery.js",
  "extension/nexus-renderer.js", "extension/nexus-scene.js",
  "extension/nexus-selection.js"
]) {
  assert.ok(fs.existsSync(path.join(root, file)), `missing ${file}`);
  assert.doesNotThrow(() => new Function(fs.readFileSync(path.join(root, file), "utf8")), file);
}
console.log("Nexus source inventory/syntax smoke test: PASS");
