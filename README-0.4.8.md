# Nexus 0.4.8 — JT acquisition

Adds strict reconstruction of standalone JT files from multipart HTTP byte ranges. In the Nexus extension context, run `window.__NEXUS__.assembleCapturedJtFile()` after Siemens has loaded the model. It downloads `nexus-acquired-model.jt` only when all ranges are contiguous, complete, and the result begins with a JT `Version ` header. `exportCapturedJtTransferResponse()` remains available for raw multipart export.

**Rendering status:** actual JT geometry rendering is not implemented in this release. The renderer accepts decoded meshes, but this project does not yet include a complete JT Logical Scene Graph / Shape LOD decoder. Siemens segment payloads without file byte ranges are not falsely concatenated or treated as geometry.
