# Nexus 0.5.0 — engine architecture integration

This package layers a portable `nexus-engine`, `nexus-knowledge` and `nexus-web` crates, an optional `nexus-app` desktop shell, and separated JT reader/data-model modules over Nexus 0.4.9. The existing browser extension, multipart acquisition pipeline, WebGL renderer, scene graph and selection bridge are retained.

See `docs/SCREENSHOT-CODE-INTEGRATION.md` for the file-by-file summary and explicit implementation boundaries. This release is not a complete JT geometry decoder. Do not infer real JT geometry from container parsing alone.
