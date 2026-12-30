/* Runs in the Siemens page's MAIN world. Observes responses to requests the
 * Siemens application itself makes; it does not create/replay ticket requests. */
(() => {
  if (window.__NEXUS_JT_TRANSFER_BRIDGE__) return;
  window.__NEXUS_JT_TRANSFER_BRIDGE__ = true;
  const target = /multijtsmultisegments/i;
  const send = (url, headers, buffer) => {
    if (!target.test(String(url)) || !(buffer instanceof ArrayBuffer)) return;
    const ct = headers && (headers.get ? headers.get('content-type') : headers['content-type']);
    if (!ct || !/multipart\//i.test(ct)) return;
    const copy = buffer.slice(0);
    window.postMessage({ __NEXUS_JT_TRANSFER__: true, url: String(url).split('?')[0], contentType: ct, buffer: copy }, '*', [copy]);
  };
  const originalFetch = window.fetch;
  window.fetch = async function(...args) {
    const response = await originalFetch.apply(this, args);
    try {
      const url = typeof args[0] === 'string' ? args[0] : args[0]?.url;
      if (target.test(String(url))) response.clone().arrayBuffer().then(b => send(url, response.headers, b)).catch(() => {});
    } catch (_) {}
    return response;
  };
  const originalOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function(method, url, ...rest) {
    this.__nexusJtTransferUrl = url;
    return originalOpen.call(this, method, url, ...rest);
  };
  const originalSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function(...args) {
    if (target.test(String(this.__nexusJtTransferUrl || ''))) {
      this.addEventListener('load', () => {
        try {
          if (this.response instanceof ArrayBuffer) {
            const ct = this.getResponseHeader('content-type');
            send(this.__nexusJtTransferUrl, { 'content-type': ct }, this.response);
          } else if (this.response instanceof Blob) {
            this.response.arrayBuffer().then(b => send(this.__nexusJtTransferUrl, { 'content-type': this.getResponseHeader('content-type') }, b));
          }
        } catch (_) {}
      }, { once: true });
    }
    return originalSend.apply(this, args);
  };
})();
