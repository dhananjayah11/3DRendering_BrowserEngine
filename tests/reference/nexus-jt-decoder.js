"use strict";

/**
 * Browser-side JT container header probe.
 * This is not a geometry decoder; it mirrors only the basic header checks
 * needed before handing bytes to the native/WASM decoder.
 */
function inspectJtHeader(input) {
  const bytes = input instanceof Uint8Array ? input : new Uint8Array(input);
  if (bytes.byteLength < 125) throw new Error("Truncated JT header");
  const version = new TextDecoder().decode(bytes.subarray(0, 80)).replace(/\0+$/g, "").trim();
  if (!/^Version 10\.(4|5)\b/.test(version)) throw new Error(`Unsupported JT version: ${version}`);
  const order = bytes[80];
  if (order !== 0 && order !== 1) throw new Error(`Invalid byte order: ${order}`);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tocOffset = Number(view.getBigUint64(85, order === 0));
  if (!Number.isSafeInteger(tocOffset) || tocOffset < 125 || tocOffset >= bytes.byteLength) {
    throw new Error("Invalid JT TOC offset");
  }
  return { version, byteOrder: order === 0 ? "little-endian" : "big-endian", tocOffset };
}

if (typeof module !== "undefined") module.exports = { inspectJtHeader };
