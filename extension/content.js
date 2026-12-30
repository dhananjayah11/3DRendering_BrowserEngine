(() => {
  "use strict";

  const VIEWER_SELECTOR = "#awStructureViewer";
  const CANVAS_ID = "nexus-renderer-canvas";
  let renderer = null;
  let resizeObserver = null;
  let mutationObserver = null;
  let selection = null;
  const scene = window.NexusScene.create();
  let latestJtTransferCapture = null;

  // Receives only responses to Siemens' own authenticated JT transfer requests.
  window.addEventListener("message", (event) => {
    if (event.source !== window || !event.data || event.data.__NEXUS_JT_TRANSFER__ !== true) return;
    const { url, contentType, buffer } = event.data;
    if (!(buffer instanceof ArrayBuffer) || !/multipart\//i.test(String(contentType))) return;
    try {
      const parsed = window.NexusMultipart.parse(buffer, contentType);
      latestJtTransferCapture = { url, contentType, buffer, parts: parsed.parts, capturedAt: new Date().toISOString() };
      console.info("[Nexus] captured authorised Siemens JT transfer response", {
        bytes: buffer.byteLength, parts: parsed.parts.length,
        ranges: parsed.parts.map(p => p.contentRange).filter(Boolean)
      });
      if (window.__NEXUS__) window.__NEXUS__.lastJtTransferCapture = {
        bytes: buffer.byteLength, partCount: parsed.parts.length,
        ranges: parsed.parts.map(p => p.contentRange).filter(Boolean), capturedAt: latestJtTransferCapture.capturedAt
      };
    } catch (error) {
      console.error("[Nexus] JT transfer multipart response could not be parsed", error);
    }
  });

  function findViewer() {
    return document.querySelector(VIEWER_SELECTOR);
  }

  function mount() {
    const viewer = findViewer();
    if (!viewer) return false;

    let canvas = document.getElementById(CANVAS_ID);
    if (canvas && canvas.isConnected) return true;

    canvas = document.createElement("canvas");
    canvas.id = CANVAS_ID;
    canvas.dataset.renderer = "nexus";
    canvas.dataset.nexusVersion = "0.4.7";
    canvas.setAttribute("aria-label", "Nexus experimental rendering surface");

    // Keep the Siemens canvas untouched. Nexus is first tested in parallel mode.
    viewer.appendChild(canvas);

    try {
      renderer = window.NexusRenderer.create(canvas);
      resizeObserver = new ResizeObserver(() => resize());
      resizeObserver.observe(viewer);
      resize();
      selection = window.NexusSelection.create({ canvas, renderer, viewer });
      window.__NEXUS__ = {
        version: "0.4.8",
        mode: "parallel",
        startTestScene() { renderer.start(); this.mode = "test-scene"; },
        stopTestScene() { renderer.stop(); this.mode = "parallel"; },
        diagnostics() {
          const siemensCanvas = viewer.querySelector('canvas[data-engine*="three.js"]');
          return {
            version: this.version,
            mode: this.mode,
            viewerFound: !!viewer,
            siemensCanvasFound: !!siemensCanvas,
            nexusCanvasFound: !!canvas.isConnected,
            webgl2: !!renderer.gl,
            width: canvas.width,
            height: canvas.height,
            takeoverEnabled: false,
            acquisitionDiscoveryAvailable: !!window.NexusDiscovery,
            fileAcquisitionAvailable: !!window.NexusAcquisition,
            jtDecoderAvailable: !!(window.NexusJTDecoder && typeof window.NexusJTDecoder.decode === "function"),
            geometryLoaded: renderer.geometryCount > 0,
            selection: selection.diagnostics(),
            scene: scene.diagnostics(),
            decoderStatus: "No complete JT LSG/Shape-LOD decoder is bundled; import requires a compatible decoder adapter."
          };
        },
        async discoverAcquisition() { return window.NexusDiscovery.discover(); },
        jtTransferDiagnostics() {
          return latestJtTransferCapture ? { bytes: latestJtTransferCapture.buffer.byteLength,
            partCount: latestJtTransferCapture.parts.length,
            ranges: latestJtTransferCapture.parts.map(p => p.contentRange).filter(Boolean),
            capturedAt: latestJtTransferCapture.capturedAt } : null;
        },
        assembleCapturedJtFile() {
          if (!latestJtTransferCapture) throw new Error("No Siemens JT transfer response captured yet.");
          const buffer = window.NexusMultipart.assembleByteRanges(latestJtTransferCapture.parts);
          const bytes = new Uint8Array(buffer);
          const signature = new TextDecoder("latin1").decode(bytes.subarray(0, 16));
          if (!signature.startsWith("Version ")) throw new Error("Reassembled bytes do not have a recognised JT header; Siemens may be returning individual JT segments rather than contiguous file ranges.");
          const blob = new Blob([buffer], { type: "application/octet-stream" });
          const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = "nexus-acquired-model.jt"; a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 30000);
          return { bytes: buffer.byteLength, signature, fileName: a.download };
        },
        exportCapturedJtTransferResponse() {
          if (!latestJtTransferCapture) throw new Error("No Siemens JT transfer response captured yet. Expand/load a JT component in Siemens first.");
          const blob = new Blob([latestJtTransferCapture.buffer], { type: "application/octet-stream" });
          const a = document.createElement("a");
          a.href = URL.createObjectURL(blob);
          a.download = "nexus-siemens-jt-transfer.multipart";
          a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 30000);
          return { bytes: latestJtTransferCapture.buffer.byteLength, parts: latestJtTransferCapture.parts.length,
            note: "Raw authorised multipart response saved; attempt assembleCapturedJtFile() only when parts are complete file byte ranges." };
        },
        selectOccurrence(uid) { return selection.selectIdentity(uid, "api"); },
        clearSelection() { selection.clear(); },
        loadScene(sceneData) {
          const info = scene.load(sceneData);
          const meshes = (sceneData.meshes || []).map(m => { const resolved = scene.getMesh(m.id); return { ...m, identity: resolved.identity, worldTransform: resolved.worldTransform }; });
          renderer.setMeshes(window.NexusJTPipeline.validateMeshes(meshes));
          selection.registerMeshes(meshes); canvas.style.pointerEvents = "auto"; renderer.start();
          return { ...info, rendererGeometryCount: renderer.geometryCount };
        },
        resolveIdentity(query) { return scene.candidates(query); },
        async importFile(file) {
          const acquired = await window.NexusAcquisition.fromFile(file);
          if (acquired.detection.format !== "jt") throw new Error(`Expected JT; detected ${acquired.detection.format}`);
          if (!window.NexusJTDecoder) throw new Error("No compatible JT decoder is installed");
          const meshes = await window.NexusJTDecoder.decode(acquired.buffer);
          const validated = window.NexusJTPipeline.validateMeshes(meshes);
          renderer.setMeshes(validated);
          selection.registerMeshes(validated);
          canvas.style.pointerEvents = "auto";
          renderer.start();
          return { fileName: acquired.fileName, meshCount: meshes.length };
        }
      };
      const fileInput = document.createElement("input");
      fileInput.type = "file";
      fileInput.accept = ".jt,.step,.stp,.stl,.pdf,application/octet-stream";
      fileInput.hidden = true;
      fileInput.id = "nexus-model-file-input";
      const importButton = document.createElement("button");
      importButton.type = "button";
      importButton.textContent = "Open model in Nexus";
      importButton.id = "nexus-import-model";
      importButton.addEventListener("click", () => fileInput.click());
      fileInput.addEventListener("change", async () => {
        const file = fileInput.files && fileInput.files[0];
        if (!file) return;
        try {
          const result = await window.__NEXUS__.importFile(file);
          console.info("[Nexus] imported model", result);
          alert(`Nexus loaded ${result.meshCount} mesh(es) from ${result.fileName}.`);
        } catch (error) {
          console.error("[Nexus] import failed", error);
          alert(`Nexus: ${error.message}`);
        }
      });
      viewer.appendChild(importButton);
      viewer.appendChild(fileInput);

      console.info("[Nexus] mounted; Siemens renderer has not been modified.");
      return true;
    } catch (err) {
      console.error("[Nexus] renderer initialization failed", err);
      canvas.remove();
      renderer = null;
      return false;
    }
  }

  function resize() {
    const viewer = findViewer();
    const canvas = document.getElementById(CANVAS_ID);
    if (!viewer || !canvas || !renderer) return;
    const rect = viewer.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.round(rect.width * dpr));
    const height = Math.max(1, Math.round(rect.height * dpr));
    renderer.resize(width, height);
  }

  mutationObserver = new MutationObserver(() => {
    if (!document.getElementById(CANVAS_ID)) mount();
  });
  mutationObserver.observe(document.documentElement, { childList: true, subtree: true });
  mount();
})();
