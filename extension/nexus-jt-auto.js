(() => {
  "use strict";
  function isJtCandidate(fileName, bytes) {
    const name = String(fileName || "").toLowerCase();
    if (name.endsWith(".jt")) return true;
    if (!(bytes instanceof Uint8Array) || bytes.length < 12) return false;
    const prefix = new TextDecoder().decode(bytes.subarray(0, 80)).trim();
    return /^Version 10\.(4|5)\b/.test(prefix);
  }
  async function inspectFile(file) {
    if (!(file instanceof File)) throw new TypeError("Expected a File selected by the user");
    const buffer = await file.arrayBuffer();
    const bytes = new Uint8Array(buffer);
    return { fileName: file.name, size: file.size, isJt: isJtCandidate(file.name, bytes), buffer };
  }
  window.NexusJtAuto = Object.freeze({ isJtCandidate, inspectFile });
})();
