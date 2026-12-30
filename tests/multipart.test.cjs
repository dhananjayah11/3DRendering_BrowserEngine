const assert = require("node:assert/strict");
global.window = {};
require("../extension/nexus-multipart.js");

const boundary = "nexus-test-boundary";
const body = [
  `--${boundary}\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes 0-2/6\r\n\r\n`,
  "ABC\r\n",
  `--${boundary}\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes 3-5/6\r\n\r\n`,
  "DEF\r\n",
  `--${boundary}--\r\n`
].join("");
const result = window.NexusMultipart.parse(
  new TextEncoder().encode(body).buffer,
  `multipart/byteranges; boundary="${boundary}"`
);
assert.equal(result.parts.length, 2);
assert.equal(result.parts[0].contentRange, "bytes 0-2/6");
assert.equal(new TextDecoder().decode(result.parts[0].bytes), "ABC");
assert.equal(new TextDecoder().decode(result.parts[1].bytes), "DEF");
console.log("Nexus multipart parser fixture: PASS");

const assembled = window.NexusMultipart.assembleByteRanges([
  { contentRange: "bytes 3-5/6", bytes: new TextEncoder().encode("DEF") },
  { contentRange: "bytes 0-2/6", bytes: new TextEncoder().encode("ABC") }
]);
assert.equal(new TextDecoder().decode(assembled), "ABCDEF");
assert.throws(() => window.NexusMultipart.assembleByteRanges([{contentRange:"bytes 0-2/6",bytes:new TextEncoder().encode("ABC")}]), /Incomplete JT response|Missing JT bytes/);
console.log("Nexus byte-range reconstruction: PASS");
