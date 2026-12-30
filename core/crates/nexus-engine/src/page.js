// Connects the engine to the page: hands it responses, eye icons and clicks, and does what it
// answers. All decisions are made in Rust. `GLUE`, `WASM` and `wasm_bindgen` come from build.rs.
"use strict";
const VIEWER = "#awStructureViewer", EYE = ".aw-epTables-imageCellSvg[iconid]";
const ROW = '.aw-splm-tableRow, [role="row"], tr, .ui-grid-row';
const TABLE = '.aw-splm-table, [role="grid"], [role="treegrid"], table, .ui-grid';
const tables = new WeakMap();
let lastTable = 0;

const tableId = table => {
  if (!table) return 0;
  if (!tables.has(table)) tables.set(table, ++lastTable);
  return tables.get(table);
};
const uidOf = element => {
  const uid = element.closest(".aw-splm-tableRow")?.vmo?.uid;
  return typeof uid === "string" ? uid : null;
};
const leaves = row => [...row.querySelectorAll("*")].filter(e => !e.childElementCount && e.textContent.trim());
// A table with fixed columns keeps the eye and the name in separate row elements at one height.
function textsBeside(element) {
  const box = element.getBoundingClientRect(), y = box.top + box.height / 2;
  const table = element.closest(TABLE) || element.closest(ROW)?.parentElement;
  if (!table) return [];
  return [...table.querySelectorAll(ROW)]
    .filter(row => { const r = row.getBoundingClientRect(); return r.height && r.height < 100 && y >= r.top && y <= r.bottom; })
    .flatMap(leaves).slice(0, 20).map(e => e.textContent.trim());
}

// ---- Network: the engine reads what the page receives anyway. This has to be in place before the page starts.
const early = [];
let engine = null;
const received = body => { if (typeof body === "string" && body) { if (engine) act(engine.response(body)); else early.push(body); } };
const own = url => { try { return new URL(url, document.baseURI).origin === location.origin; } catch { return false; } };
const isText = type => /json|^text\/plain/i.test(type || "");
// Everything the page asks for counts as network, except its regular look for messages.
const hasTickets = body => /(\.|%2e)jt/i.test(body || "");
const requested = (url, from, forFiles) => {
  if (!engine || !own(url) || /notification|collaboration|unread/i.test(url)) return;
  engine.requested(from, performance.now(), forFiles);
  showTimes();
};
const send = XMLHttpRequest.prototype.send;
XMLHttpRequest.prototype.send = function (...args) {
  const from = performance.now();
  this.addEventListener("loadend", () => {
    try {
      if (!own(this.responseURL)) return;
      let body = null;
      if (this.responseType === "json") body = JSON.stringify(this.response);
      else if ((!this.responseType || this.responseType === "text") && isText(this.getResponseHeader("content-type"))) body = this.responseText;
      requested(this.responseURL, from, hasTickets(body));
      received(body);
    } catch (error) { failed(error); }
  }, { once: true });
  return send.apply(this, args);
};
const pageFetch = window.fetch;
window.fetch = function (...args) {
  const from = performance.now(), answer = pageFetch.apply(this, args);
  answer.then(async r => {
    const body = own(r.url) && isText(r.headers.get("content-type")) ? await r.clone().text() : null;
    requested(r.url, from, hasTickets(body));
    received(body);
  }).catch(() => {});
  return answer;
};

// ---- The Default Viewer: when it draws, and its camera. Its calls are passed on unchanged.
let defaultViewerSince = 0, defaultViewerClears = false, projection = null, view = null;
const cameras = new WeakSet();
const isDefaultViewer = canvas => canvas instanceof HTMLCanvasElement && !layer.contains(canvas) && !!canvas.closest(VIEWER) && !/navcube|pick/i.test(canvas.id + canvas.className);
const defaultViewerCanvas = () => [...document.querySelectorAll(`${VIEWER} canvas`)].find(isDefaultViewer);
function defaultViewerWorks(clears) {
  defaultViewerClears ||= clears;
  if (defaultViewerSince) return;
  defaultViewerSince = performance.now();
  // After its whole frame, but still before the browser shows it, so both pictures turn together.
  queueMicrotask(() => {
    const now = performance.now(), worked = now - defaultViewerSince, drew = defaultViewerClears;
    defaultViewerSince = 0;
    defaultViewerClears = false;
    if (!engine) return;
    engine.default_viewer_worked(worked);
    if (!drew) return;
    if (engine.default_viewer_drew(now)) showTimes();
    if (projection && view && engine.follow(projection, view)) {
      passMouse();
      if (showing) { cancelAnimationFrame(frame); frame = 0; draw(); }
    }
  });
}
// It hands its camera to the graphics card in a block of 144 bytes: projection, view and position.
const CAMERA_SIZE = 144;
function defaultViewerSends(gl, name, [target, a, b, start = 0, length]) {
  if (target !== gl.UNIFORM_BUFFER) { if (name === "bufferData") engine?.default_viewer_received(performance.now()); return; }
  const buffer = gl.getParameter(gl.UNIFORM_BUFFER_BINDING);
  if (name === "bufferData") {
    if ((typeof a === "number" ? a : a?.byteLength) === CAMERA_SIZE) cameras.add(buffer); else cameras.delete(buffer);
  } else if (cameras.has(buffer) && b instanceof Float32Array) {
    const values = b.subarray(start, length ? start + length : undefined);
    const part = at => { const from = (at - a) / 4; return from >= 0 && values.length >= from + 16 ? values.slice(from, from + 16) : null; };
    projection = part(0) || projection;
    view = part(64) || view;
  }
}
for (const { prototype } of [window.WebGL2RenderingContext, window.WebGLRenderingContext].filter(Boolean))
  for (const name of ["clear", "bufferData", "bufferSubData"]) {
    const original = prototype[name];
    if (!original) continue;
    prototype[name] = function (...args) {
      if (this.canvas !== canvas && isDefaultViewer(this.canvas)) {
        try { defaultViewerWorks(name === "clear"); if (name !== "clear") defaultViewerSends(this, name, args); } catch (error) { failed(error); }
      }
      return original.apply(this, args);
    };
  }
// Which viewer draws. "nexus" drops only the Default Viewer draw commands, so its camera and clicks still
// work. "default" leaves the engine only timing: it downloads and shows nothing.
const MODE_KEY = "nexusEngine.mode", LAST_KEY = "nexusEngine.last.";
const MODES = { both: "Both", nexus: "Nexus only", default: "Default Viewer only" };
const mode = Object.hasOwn(MODES, localStorage.getItem(MODE_KEY)) ? localStorage.getItem(MODE_KEY) : "both";
if (mode === "nexus")
  for (const { prototype } of [window.WebGL2RenderingContext, window.WebGLRenderingContext].filter(Boolean))
    for (const name of ["drawArrays", "drawElements", "drawArraysInstanced", "drawElementsInstanced", "drawRangeElements"]) {
      const original = prototype[name];
      if (!original) continue;
      prototype[name] = function (...args) {
        if (this.canvas === canvas || !isDefaultViewer(this.canvas)) return original.apply(this, args);
      };
    }
function showTimes() {
  const lines = JSON.parse(engine.times());
  if (!lines.length) return;
  if (mode === "nexus") lines[0] = lines[0].replace(/^Default Viewer rendering: .*? \/ /, "Default Viewer rendering: off / ");
  if (mode === "default") {
    lines[0] = lines[0].replace(/ \/ Nexus rendering: .*$/, " / Nexus rendering: off");
    lines[1] = lines[1].replace(/^.*Request time \(tickets \+ download\)/, "Request time (tickets only)");
  }
  localStorage.setItem(LAST_KEY + mode, lines[0]);
  for (const other of Object.keys(MODES)) {
    const last = other !== mode && localStorage.getItem(LAST_KEY + other);
    if (last) lines.push(`Last "${MODES[other]}": ${last}`);
  }
  times.textContent = lines.join("\n");
}

// ---- Decoding, on background threads.
const bytesOf = text => Uint8Array.from(atob(text), c => c.charCodeAt(0));
const module = WebAssembly.compile(bytesOf(WASM));
const DECODER = `${GLUE}
  onmessage = ({ data }) => {
    if (data.module) { wasm_bindgen.initSync({ module: data.module }); return postMessage({ ready: true }); }
    try { const meshes = wasm_bindgen.decode(new Uint8Array(data.buffer)); postMessage({ meshes }, [meshes.buffer]); }
    catch (error) { postMessage({ error: String(error && error.message || error) }); }
  };`;
const threads = [], files = [], arrived = [];
let inPage = false, downloading = 0;

function startThreads(compiled) {
  const url = URL.createObjectURL(new Blob([DECODER], { type: "text/javascript" }));
  const count = Math.max(1, Math.min(6, (navigator.hardwareConcurrency || 4) - 2));
  for (let i = 0; i < count; i++) {
    const thread = { worker: null, key: null, ready: false };
    const lost = () => {
      threads.splice(threads.indexOf(thread), 1);
      // A thread that ran out of memory takes only its own file with it.
      if (thread.key) act(engine.undecodable(thread.key, "the decoder stopped"));
      if (!threads.length) inPage = true;
      decodeNext();
    };
    try { thread.worker = new Worker(url); } catch { inPage = !threads.length; break; }
    threads.push(thread);
    thread.worker.onerror = lost;
    thread.worker.onmessage = ({ data }) => {
      const key = thread.key;
      thread.ready = true;
      thread.key = null;
      decodeNext();
      if (data.meshes) act(engine.decoded(key, data.meshes));
      else if (data.error) act(engine.undecodable(key, data.error));
    };
    thread.worker.postMessage({ module: compiled });
  }
}
function decodeNext() {
  for (const thread of threads) {
    if (!arrived.length) return;
    if (!thread.ready || thread.key) continue;
    const { key, buffer } = arrived.shift();
    thread.key = key;
    thread.worker.postMessage({ buffer }, [buffer]);
  }
  while (inPage && arrived.length) {
    const { key, buffer } = arrived.shift();
    let meshes = null;
    try { meshes = wasm_bindgen.decode(new Uint8Array(buffer)); } catch (error) { act(engine.undecodable(key, String(error.message || error))); }
    if (meshes) act(engine.decoded(key, meshes));
  }
}

// ---- Files. The browser adds the user's own sign-in.
async function download(file) {
  downloading++;
  const from = performance.now();
  try {
    const response = await pageFetch.call(window, new URL(file.url, document.baseURI), { credentials: "same-origin" });
    if (!response.ok) throw new Error(`the server answered ${response.status}`);
    const buffer = await response.arrayBuffer();
    requested(file.url, from, true);
    if (!String.fromCharCode(...new Uint8Array(buffer, 0, Math.min(8, buffer.byteLength))).startsWith("Version ")) throw new Error("not a JT file");
    arrived[file.wanted ? "unshift" : "push"]({ key: file.key, buffer });
    decodeNext();
  } catch (error) {
    // The address is left out because it carries a ticket.
    failed(new Error(`download: ${error.message}`));
    act(engine.missing(file.key));
  } finally { downloading--; downloadNext(); }
}
function downloadNext() { while (downloading < 5 && files.length) download(files.shift()); }

// ---- Picture, over the Default Viewer.
const layer = document.createElement("div"), canvas = document.createElement("canvas"), bar = document.createElement("div");
const text = document.createElement("span"), times = document.createElement("div"), button = document.createElement("button");
layer.id = "nexus-engine";
// The picture lies between the canvas of the Default Viewer (1) and its view cube (100).
Object.assign(layer.style, { position: "absolute", inset: "0", zIndex: "30", display: "none", pointerEvents: "none" });
Object.assign(canvas.style, { position: "absolute", inset: "0", width: "100%", height: "100%", touchAction: "none", pointerEvents: "auto" });
Object.assign(bar.style, { position: "absolute", right: "6px", bottom: "6px", zIndex: "101", display: "flex", flexDirection: "column", gap: "3px", alignItems: "flex-end", font: "10px sans-serif", color: "#345", pointerEvents: "none" });
button.type = "button";
Object.assign(button.style, { pointerEvents: "auto", font: "11px sans-serif", padding: "3px 8px" });
const edgesButton = button.cloneNode();
edgesButton.textContent = "Edges";
edgesButton.addEventListener("click", () => { edgesButton.textContent = engine.toggle_edges() ? "Edges ✓" : "Edges"; paint(); });
const modeList = document.createElement("select");
Object.assign(modeList.style, { pointerEvents: "auto", font: "11px sans-serif" });
modeList.title = "Which viewer draws. The page is reloaded.";
for (const [value, name] of Object.entries(MODES)) modeList.add(new Option(`Rendering: ${name}`, value, false, value === mode));
modeList.addEventListener("change", () => { localStorage.setItem(MODE_KEY, modeList.value); location.reload(); });
const words = document.createElement("div");
words.style.display = mode === "default" ? "" : "none";
button.style.display = edgesButton.style.display = "none";
Object.assign(words.style, { textAlign: "right", background: "#ffffffb0", padding: "1px 4px", borderRadius: "3px" });
Object.assign(times.style, { whiteSpace: "pre-line", fontVariantNumeric: "tabular-nums" });
words.append(text, times);
bar.append(words, button, edgesButton, modeList);
const labels = document.createElement("div");
Object.assign(labels.style, { position: "absolute", inset: "0", overflow: "hidden" });
layer.append(canvas, labels);
let frame = 0, showing = false;
// Once its camera is known, the Default Viewer gets the mouse, so that its own controls move both pictures.
const passMouse = () => { canvas.style.pointerEvents = engine.follows() ? "none" : "auto"; };
const context = () => canvas.getContext("webgl2", { antialias: true, alpha: true, powerPreference: "high-performance" });
const paint = () => { if (!frame) frame = requestAnimationFrame(() => { frame = 0; if (engine && canvas.isConnected) draw(); }); };
function draw() {
  const start = performance.now();
  engine.paint();
  engine.nexus_worked(performance.now() - start);
  if (engine.nexus_drew(performance.now())) showTimes();
  const wanted = JSON.parse(engine.labels(7 * devicePixelRatio));
  while (labels.childElementCount > wanted.length) labels.lastChild.remove();
  wanted.forEach(([name, x, y, selected], i) => {
    const label = labels.children[i] || labels.appendChild(document.createElement("span"));
    if (label.textContent !== name) label.textContent = name;
    Object.assign(label.style, { position: "absolute", left: "0", top: "0", padding: "0 4px", borderRadius: "3px", font: "11px sans-serif", whiteSpace: "nowrap",
      color: "#fff", background: selected ? "#d60" : "#25508a", transform: `translate(${x / devicePixelRatio}px, ${y / devicePixelRatio}px) translate(-50%, -110%)` });
  });
}
const resized = new ResizeObserver(() => {
  const w = Math.round(canvas.clientWidth * devicePixelRatio), h = Math.round(canvas.clientHeight * devicePixelRatio);
  if (!w || !h || !engine || canvas.width === w && canvas.height === h) return;
  canvas.width = w; canvas.height = h;
  engine.resize(w, h);
  draw();
});
function mount() {
  const viewer = defaultViewerCanvas()?.parentElement || document.querySelector(VIEWER);
  if (!viewer || layer.parentNode === viewer) return;
  if (getComputedStyle(viewer).position === "static") viewer.style.position = "relative";
  viewer.append(layer, bar);
  // The background of the Default Viewer differs between servers.
  let behind = viewer;
  const style = () => getComputedStyle(behind);
  const empty = () => style().backgroundImage === "none" && /^(transparent|rgba\(.*, 0\))$/.test(style().backgroundColor);
  while (behind.parentElement && !behind.matches(VIEWER) && empty()) behind = behind.parentElement;
  layer.style.background = empty() ? "#fff" : style().background;
  layer.style.backgroundColor = empty() || /, 0\)$/.test(style().backgroundColor) ? "#fff" : style().backgroundColor;
}

function act(answer) {
  const todo = JSON.parse(answer);
  if (mode === "default") {
    if (todo.problem) failed(new Error(todo.problem));
    return;
  }
  for (const { key, url, wanted } of todo.downloads) {
    if (url) { files[wanted ? "unshift" : "push"]({ key, url, wanted }); continue; }
    for (const list of [files, arrived]) {
      const at = list.findIndex(f => f.key === key);
      if (at > 0) list.unshift(...list.splice(at, 1));
    }
  }
  downloadNext();
  showing = todo.shown;
  edgesButton.style.display = todo.shown ? "" : "none";
  layer.style.display = todo.shown || todo.dismissed ? "block" : "none";
  layer.style.visibility = todo.shown ? "visible" : "hidden";
  bar.firstChild.style.display = todo.shown || todo.dismissed ? "" : "none";
  button.style.display = mode === "both" && (todo.shown || todo.dismissed) ? "" : "none";
  passMouse();
  const words = todo.shown ? [`${todo.files} ${todo.files === 1 ? "file" : "files"}, ${todo.triangles.toLocaleString()} triangles`] : [];
  if (todo.shown && todo.annotations) words.push(`${todo.annotations} PMI`);
  if (todo.loading) words.push(`loading ${todo.loading}`);
  if (todo.unreadable) words.push(`${todo.unreadable} cannot be read`);
  text.textContent = todo.dismissed ? "This is the Default Viewer" : ["This is the Nexus view", ...words].join(" · ");
  button.textContent = todo.dismissed ? "Switch to Nexus" : "Switch to Default Viewer";
  window.ipc?.postMessage(JSON.stringify({ status: todo.dismissed ? "Default Viewer" : words.join(", ") }));
  if (todo.problem) failed(new Error(todo.problem));
  if (todo.rows) { if (engine.follows()) afterDefaultViewer(todo.rows); else selectRows(todo.rows); }
  if (todo.paint) paint();
}

const last = { x: 0, y: 0, moved: 0, button: -1 };
const deaf = event => event.stopPropagation();
for (const type of ["pointerdown", "pointermove", "pointerup", "mousedown", "mousemove", "mouseup", "click", "dblclick", "wheel", "contextmenu"]) for (const part of [layer, bar]) part.addEventListener(type, deaf);
button.addEventListener("click", () => act(engine.toggle_view()));
canvas.addEventListener("contextmenu", event => event.preventDefault());
canvas.addEventListener("pointerdown", event => {
  canvas.setPointerCapture(event.pointerId);
  Object.assign(last, { x: event.clientX, y: event.clientY, moved: 0, button: event.button });
});
canvas.addEventListener("pointermove", event => {
  if (last.button < 0) return;
  const dx = event.clientX - last.x, dy = event.clientY - last.y;
  Object.assign(last, { x: event.clientX, y: event.clientY, moved: last.moved + Math.abs(dx) + Math.abs(dy) });
  if (last.button === 0 && !event.shiftKey) engine.orbit(dx, dy); else engine.pan(dx * devicePixelRatio, dy * devicePixelRatio);
  paint();
});
canvas.addEventListener("pointerup", event => {
  const click = last.button === 0 && last.moved < 4;
  last.button = -1;
  if (click) act(engine.clicked(Math.round(event.offsetX * devicePixelRatio), Math.round(event.offsetY * devicePixelRatio)));
});
canvas.addEventListener("pointercancel", () => { last.button = -1; });
canvas.addEventListener("dblclick", () => { engine.reset_view(); paint(); });
canvas.addEventListener("wheel", event => {
  event.preventDefault();
  const turned = event.deltaY * (event.deltaMode ? 30 : 1);
  engine.zoom(Math.exp(Math.max(-360, Math.min(360, turned)) * 0.0015));
  paint();
}, { passive: false });

// While the Default Viewer has the mouse, the engine only watches.
const press = { x: 0, y: 0, moved: true };
let resting = 0, selectedBefore = new Set();
const pixel = event => { const r = canvas.getBoundingClientRect(); return [(event.clientX - r.left) * devicePixelRatio, (event.clientY - r.top) * devicePixelRatio].map(Math.round); };
const watched = event => engine && showing && engine.follows() && isDefaultViewer(event.target);
const hoverOver = () => { clearTimeout(resting); if (engine?.hover_over()) paint(); };
window.addEventListener("pointerdown", event => {
  Object.assign(press, { x: event.clientX, y: event.clientY, moved: !(event.isTrusted && event.button === 0 && watched(event)) });
  if (!press.moved) selectedBefore = new Set(selectedRows());
}, true);
window.addEventListener("pointermove", event => {
  if (!engine) return;
  if (event.buttons && Math.abs(event.clientX - press.x) + Math.abs(event.clientY - press.y) >= 4) press.moved = true;
  if (isDefaultViewer(event.target)) engine.touched(performance.now());
  clearTimeout(resting);
  if (event.buttons || !watched(event)) return hoverOver();
  const at = pixel(event);
  resting = setTimeout(() => { if (showing && engine.hover(...at)) paint(); }, 60);
}, true);
window.addEventListener("wheel", event => { if (engine && isDefaultViewer(event.target)) { engine.touched(performance.now()); hoverOver(); } }, { capture: true, passive: true });
window.addEventListener("pointerup", event => {
  if (press.moved || !watched(event)) return;
  press.moved = true;
  hoverOver();
  act(engine.clicked(...pixel(event)));
}, true);
canvas.addEventListener("webglcontextlost", event => event.preventDefault());
canvas.addEventListener("webglcontextrestored", () => act(engine.restored(context())));

// ---- What the page shows.
let sent = "", timer = 0, settling = 0;
function report() {
  timer = 0;
  if (!engine) return;
  mount();
  const eyes = [];
  for (const eye of document.querySelectorAll(EYE)) {
    const icon = eye.getAttribute("iconid");
    // Lines without a JT have a disabled eye.
    if (!/^indicator(Shown|Hidden|PartiallyShown)$/.test(icon) || eye.classList.contains("aw-ep-indicatorHidden")) continue;
    if (!eye.getBoundingClientRect().height) continue;
    eyes.push({ u: uidOf(eye), t: textsBeside(eye), b: tableId(eye.closest(TABLE)), i: icon });
  }
  const page = (location.hash.match(/[?&]uid=([^&]*)/) || [])[1] || "";
  const message = JSON.stringify({ page, eyes });
  if (message !== sent) { sent = message; act(engine.report(message)); }
}
const soon = () => { if (!timer) timer = setTimeout(report, 60); };

window.addEventListener("pointerdown", event => {
  if (!engine || !event.isTrusted || !(event.target instanceof Element)) return;
  // A transparent tooltip lies over the eye. Lines without a JT have a disabled eye.
  const eye = event.target.closest(EYE) || event.target.closest(".aw-mfe-clickableTableCellIcon")?.querySelector(EYE);
  if (eye && !eye.classList.contains("aw-ep-indicatorHidden") && event.button === 0) {
    act(engine.eye_clicked(JSON.stringify({ u: uidOf(eye), i: eye.getAttribute("iconid") }), event.timeStamp));
    showTimes();
    clearTimeout(settling);
    settling = setTimeout(() => act(engine.clicks_over()), 5000);
  } else engine.other_click(event.timeStamp);
  if (event.target.closest(`${VIEWER}, ${EYE}, .aw-mfe-clickableTableCellIcon, svg, button`)) return;
  const words = event.target.textContent.trim();
  act(engine.row_clicked(JSON.stringify({ u: uidOf(event.target), t: words.length < 300 ? [words] : [] })));
}, true);
const isSelected = element => {
  const row = element.closest(".aw-splm-tableRow") || element.closest(ROW);
  return row.getAttribute("aria-selected") === "true" || /selected/i.test(row.className);
};
const selectedRows = () => [...document.querySelectorAll(".aw-splm-tableRow")].filter(row => row.getBoundingClientRect().height && isSelected(row)).map(uidOf).filter(Boolean);
// The same click selects a row in the Default Viewer's own way. Only when it does not, such as for
// an annotation, the engine selects one.
let following = 0;
const afterDefaultViewer = wanted => {
  clearTimeout(following);
  following = setTimeout(() => {
    const now = selectedRows(), isWanted = uid => wanted.some(w => w.u === uid || w.ids?.some(id => uid.includes(id)));
    if (now.some(isWanted)) return;
    const annotation = wanted.some(w => w.ids), chosen = now.find(uid => !selectedBefore.has(uid));
    if (chosen && !annotation) act(engine.row_clicked(JSON.stringify({ u: chosen, t: [] }))); else selectRows(wanted);
  }, 500);
};
// Clicks the name cell of the first row for one of the lines, as a user would. Only one tree or table
// is touched, because others, such as the process tree, decide what further tabs of the page list.
const selectRows = wanted => {
  const names = new Set(wanted.map(w => w.n));
  const wantedBy = row => { const uid = uidOf(row); return uid && wanted.find(w => w.u === uid || w.ids?.some(id => uid.includes(id))); };
  const collect = match => {
    const cells = new Map();
    for (const row of document.querySelectorAll(ROW)) {
      if (!row.getBoundingClientRect().height || row.closest(VIEWER)) continue;
      const cell = match(row), table = row.closest(TABLE) || row.parentElement;
      if (cell && (!cells.has(table) || cell.named && !cells.get(table).named)) cells.set(table, cell);
    }
    return [...cells.values()].map(c => c.element);
  };
  let elements = collect(row => {
    const line = wantedBy(row);
    if (!line) return null;
    const all = leaves(row), name = all.find(e => e.textContent.trim() === line.n);
    return name || all[0] ? { element: name || all[0], named: !!name } : null;
  });
  // A name can belong to something else, so it only serves pages whose rows carry no ids.
  if (!elements.length && ![...document.querySelectorAll(ROW)].some(uidOf)) elements = collect(row => {
    const name = leaves(row).find(e => names.has(e.textContent.trim()));
    return name ? { element: name, named: true } : null;
  });
  const element = elements[0];
  if (!element) return;
  element.scrollIntoView({ block: "nearest" });
  // Easy Plan takes a click on a selected row as the wish to edit the cell.
  if (isSelected(element)) return;
  const r = element.getBoundingClientRect();
  const at = { bubbles: true, cancelable: true, view: window, clientX: r.left + 2, clientY: r.top + r.height / 2 };
  for (const type of ["pointerdown", "mousedown", "pointerup", "mouseup", "click"])
    element.dispatchEvent(new (type.startsWith("pointer") ? PointerEvent : MouseEvent)(type, at));
};

const failed = error => {
  console.warn("[Nexus]", error.message);
  window.ipc?.postMessage(JSON.stringify({ problem: error.message }));
};

(async () => {
  const compiled = await module;
  wasm_bindgen.initSync({ module: compiled });
  const gl = context();
  if (!gl) throw new Error("this computer's browser engine offers no WebGL2");
  engine = new wasm_bindgen.Engine(gl);
  startThreads(compiled);
  resized.observe(canvas);
  for (const body of early.splice(0)) act(engine.response(body));
  new MutationObserver(soon).observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["iconid", "class", "style", "hidden"] });
  for (const type of ["resize", "scroll", "hashchange"]) window.addEventListener(type, soon, true);
  // Layout can also change without any of the above, such as while a panel slides open.
  setInterval(soon, 500);
  soon();
})().catch(failed);
