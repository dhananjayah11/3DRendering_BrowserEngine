// The stand-alone file viewer. `WASM` and `wasm_bindgen` come from build.rs.
const canvas = document.querySelector("canvas"), status = document.getElementById("status");
const input = document.getElementById("file"), edges = document.getElementById("edges");
let engine = null, frame = 0, last = null;
const paint = () => { if (!frame) frame = requestAnimationFrame(() => { frame = 0; engine.paint(); }); };

const ready = (async () => {
  await wasm_bindgen({ module_or_path: Uint8Array.from(atob(WASM), c => c.charCodeAt(0)) });
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: true });
  if (!gl) throw new Error("this browser offers no WebGL2");
  engine = new wasm_bindgen.Engine(gl);
  const size = () => {
    canvas.width = Math.round(canvas.clientWidth * devicePixelRatio);
    canvas.height = Math.round(canvas.clientHeight * devicePixelRatio);
    engine.resize(canvas.width, canvas.height);
    engine.paint();
  };
  // At once: a file opened before the first observation is fitted to the right shape.
  size();
  new ResizeObserver(size).observe(canvas);
})();
ready.catch(error => { status.textContent = "Nexus could not start: " + error.message; });

async function open(file) {
  if (!file) return;
  await ready;
  status.textContent = `Reading ${file.name}…`;
  const bytes = new Uint8Array(await file.arrayBuffer());
  // Lets the message appear before decoding, which holds up the page.
  await new Promise(done => setTimeout(done, 30));
  try {
    const shown = JSON.parse(engine.open(bytes));
    status.textContent = `${file.name}: JT ${shown.version}, ${shown.parts} parts, ${shown.triangles.toLocaleString()} triangles, ${shown.annotations} annotations`
      + (shown.warnings.length ? ` — ${shown.warnings.join("; ")}` : "");
    paint();
  } catch (error) {
    status.textContent = `${file.name}: ${error.message || error}`;
  }
}

input.addEventListener("change", () => open(input.files[0]));
window.addEventListener("dragover", event => event.preventDefault());
window.addEventListener("drop", event => { event.preventDefault(); open(event.dataTransfer.files[0]); });
edges.addEventListener("click", () => { if (!engine) return; edges.textContent = engine.toggle_edges() ? "Edges ✓" : "Edges"; paint(); });

canvas.addEventListener("contextmenu", event => event.preventDefault());
canvas.addEventListener("pointerdown", event => { canvas.setPointerCapture(event.pointerId); last = event; });
canvas.addEventListener("pointerup", () => { last = null; });
canvas.addEventListener("pointercancel", () => { last = null; });
canvas.addEventListener("pointermove", event => {
  if (!last || !engine) return;
  const dx = event.clientX - last.clientX, dy = event.clientY - last.clientY;
  if (last.button === 0 && !event.shiftKey) engine.orbit(dx, dy); else engine.pan(dx * devicePixelRatio, dy * devicePixelRatio);
  last = { clientX: event.clientX, clientY: event.clientY, button: last.button };
  paint();
});
canvas.addEventListener("wheel", event => {
  event.preventDefault();
  if (!engine) return;
  const turned = event.deltaY * (event.deltaMode ? 30 : 1);
  engine.zoom(Math.exp(Math.max(-360, Math.min(360, turned)) * 0.0015));
  paint();
}, { passive: false });
canvas.addEventListener("dblclick", () => { if (engine) { engine.reset_view(); paint(); } });
