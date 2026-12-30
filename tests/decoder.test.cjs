const assert = require("node:assert");
const zlib = require("node:zlib");
global.window = {};
require("./reference/nexus-jt-decoder.js");
const { decode, _internals: jt } = window.NexusJTDecoder;

const text = Buffer.from("JT scene graph ".repeat(500) + Math.PI);
for (const level of [0, 1, 9]) assert.deepStrictEqual(Buffer.from(jt.inflateZlib(new Uint8Array(zlib.deflateSync(text, { level })))), text);
assert.deepStrictEqual(Buffer.from(jt.inflateZlib(new Uint8Array(zlib.deflateSync(text, { strategy: zlib.constants.Z_FIXED })))), text);

const read = (hex, major) => {
  const r = new jt.Reader(new Uint8Array(Buffer.from(hex.replace(/ /g, ""), "hex")));
  r.major = major;
  const values = Array.from(jt.packet(r));
  assert.strictEqual(r.p, r.end, "packet must consume exactly its own bytes");
  return values;
};
assert.deepStrictEqual(read("00000000", 10), []);
assert.deepStrictEqual(read("02000000 00 40000000 05000000 ffffffff", 10), [5, -1]);
// JT 9 fixed-width bit-length packet: 6-bit widths for min and max, then the range-coded values.
assert.deepStrictEqual(read("07000000 01 2a000000 4d432b06 0000002a", 9), [6, 5, 6, 5, 5, 8, 3]);
assert.throws(() => read("ffffff7f 00 40000000", 10));
assert.throws(() => read("02000000 09 00000000", 10), /codec 9/);

const header = v => { const b = new Uint8Array(200); b.set(Buffer.from(`Version ${v} JT`.padEnd(80))); return b; };
assert.throws(() => decode(header("8.1")), /JT 8\.1 is not supported/);
assert.throws(() => decode(new Uint8Array(200)), /not a JT file/);
assert.throws(() => decode(header("10.5")));
console.log("decoder tests passed");
