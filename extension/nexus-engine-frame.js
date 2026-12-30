(() => {
  "use strict";
  function createFrameLoop(render) {
    if (typeof render !== "function") throw new TypeError("render callback required");
    let raf = 0, running = false, previous = 0;
    function frame(now) {
      if (!running) return;
      const delta = previous ? Math.min(now - previous, 100) : 0;
      previous = now;
      render({ now, delta });
      raf = requestAnimationFrame(frame);
    }
    return Object.freeze({
      start() { if (!running) { running = true; previous = 0; raf = requestAnimationFrame(frame); } },
      stop() { running = false; if (raf) cancelAnimationFrame(raf); raf = 0; },
      get running() { return running; }
    });
  }
  window.NexusEngineFrame = Object.freeze({ createFrameLoop });
})();
