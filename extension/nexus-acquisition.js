(() => {
  "use strict";
  function detectFormat(name, bytes) {
    const ext = String(name || "").split(".").pop().toLowerCase();
    const prefix = new TextDecoder("latin1").decode(bytes.subarray(0, Math.min(bytes.length, 32)));
    if (ext === "jt" || prefix.startsWith("Version ")) return { format: "jt", confidence: ext === "jt" ? "extension" : "signature" };
    if (ext === "step" || ext === "stp" || /^ISO-10303-21/i.test(prefix)) return { format: "step", confidence: "signature-or-extension" };
    if (ext === "stl" || /^solid\s/i.test(prefix)) return { format: "stl", confidence: "heuristic" };
    if (ext === "pdf" || prefix.startsWith("%PDF-")) return { format: "pdf", confidence: "signature-or-extension" };
    return { format: "unknown", confidence: "none" };
  }
  async function fromFile(file) {
    if (!(file instanceof File)) throw new TypeError("Expected a user-selected file");
    const buffer = await file.arrayBuffer();
    const bytes = new Uint8Array(buffer);
    return { fileName: file.name, size: file.size, buffer, detection: detectFormat(file.name, bytes), authorization: "user-selected" };
  }
  window.NexusAcquisition = Object.freeze({ detectFormat, fromFile });
})();
