# Screenshot code integration — Nexus 0.5.0

This update ports the architectural additions visible in the supplied VS Code screenshots into the existing 0.4.9 JT project while retaining its acquisition, multipart, scene, selection and WebGL renderer implementation.

## Added

- `core/crates/nexus-app`: optional Tao/Wry desktop host, kept outside the default workspace because its webview dependencies are platform-specific.
- `core/crates/nexus-web`: web host adapter boundary.
- `core/crates/nexus-knowledge`: small host-independent knowledge record/index crate.
- `core/crates/nexus-engine`: portable lifecycle/orchestration crate with `agent`, `performance` and `renderer` modules. It depends on the existing contracts and JT crates, and does not depend on a browser or OS API.
- `core/crates/nexus-jt/src/{reader,scene,shape,compress,packet,pmi}.rs`: separated JT reader/data-model boundaries matching the screenshot project layout.
- `extension/viewer.js` and `extension/engine.js`: browser-side adapter boundary for a Nexus-owned canvas. It does not replace or mutate the Siemens viewer.
- Workspace registration and manifest script ordering.

## Important fidelity note

The source archive contains photographed editor screenshots rather than the original source files. Some code lines are obscured, cropped or too low-resolution to transcribe reliably. This port preserves the visible module layout and implements safe, explicit interfaces around the existing code. It does **not** claim to be a byte-for-byte transcription of every screenshot.

## JT implementation status

The existing `nexus-jt` header/TOC/segment parser remains intact. The new modules are typed boundaries and validation helpers, not a completed JT decoder. LZMA decompression, LSG record decoding, Shape LOD/codec decoding, PMI interpretation, assembly transforms from real JT fixtures and a full end-to-end real-file render remain future work. Unsupported compression is rejected rather than guessed; no synthetic geometry is presented as decoded JT content.

## Validation

Run from the project root:

```bash
node tests/multipart.test.cjs
node tests/discovery.test.cjs
node tests/scene.test.cjs
node --check extension/viewer.js
node --check extension/engine.js
node --check extension/content.js
```

If Rust is installed:

```bash
cd core
cargo test --workspace
```

The current execution environment used to prepare this ZIP did not have the Rust toolchain available, so Rust tests are included but not reported as executed.
