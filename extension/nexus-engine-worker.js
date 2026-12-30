"use strict";
/* Worker protocol: accepts metadata-only ping/echo messages. Decoder workers
   can be added behind this boundary once a real JT decoder is available. */
self.addEventListener("message", (event) => {
  const message = event.data;
  if (!message || typeof message !== "object" || typeof message.id !== "string") return;
  if (message.type === "ping") {
    self.postMessage({ id: message.id, type: "pong", timestamp: Date.now() });
  } else if (message.type === "echo-metadata") {
    const value = message.value || {};
    self.postMessage({ id: message.id, type: "metadata", value: {
      byteLength: Number.isSafeInteger(value.byteLength) ? value.byteLength : null,
      contentType: typeof value.contentType === "string" ? value.contentType : null
    }});
  } else {
    self.postMessage({ id: message.id, type: "error", error: "Unsupported worker message type" });
  }
});
