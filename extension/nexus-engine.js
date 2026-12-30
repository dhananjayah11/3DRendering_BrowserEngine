(() => {
  "use strict";
  if (window.NexusEngine) return;
  const state = { started: false, host: null, renderer: null };
  function start(host, rendererFactory) {
    if (state.started) throw new Error("Nexus engine is already started");
    if (!window.NexusViewer || typeof window.NexusViewer.mount !== "function") {
      throw new Error("NexusViewer adapter is not loaded");
    }
    const mounted = window.NexusViewer.mount(host, rendererFactory);
    state.started = true; state.host = host; state.renderer = mounted.renderer;
    return { surface: mounted.canvas, diagnostics };
  }
  function diagnostics() {
    return { started: state.started, rendererAvailable: !!state.renderer,
      hostConnected: !!state.host?.isConnected };
  }
  function stop() {
    state.renderer?.stop?.();
    state.host?.querySelector("#nexus-engine-surface")?.remove();
    state.started = false; state.host = null; state.renderer = null;
  }
  window.NexusEngine = Object.freeze({ start, stop, diagnostics });
})();
