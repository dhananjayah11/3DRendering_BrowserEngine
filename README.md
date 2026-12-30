# Nexus 0.5.2 — video-guided reconstruction checkpoint

See `README-0.5.2.md`, `HOW-TO.md`, `docs/INTEGRATION-0.5.2.md`, `docs/VIDEO-SOURCE-AUDIT.md` and `docs/REMAINING-RECONSTRUCTION.md`.

# Nexus 0.4.0 — acquisition-first rendering prototype

Nexus 0.4 moves beyond a Siemens-endpoint-specific prototype. It introduces an acquisition strategy registry, privacy-preserving resource metadata observation, user-authorized local file acquisition, format identification, multipart parsing, a strict JT decoder adapter contract, and a WebGL2 mesh upload path that renders decoder-produced triangle meshes green.

## Install on Windows

1. Extract this ZIP.
2. Open `extension/manifest.json` and replace `REPLACE-WITH-SIEMENS-HOST` in both `host_permissions` and `content_scripts.matches` with the actual host pattern used by your authorized test environment (for example, `http://10.22.134.58:3000/*`). Keep the scheme and port accurate.
3. Open `chrome://extensions` (or the compatible Chromium browser's extensions page).
4. Enable Developer mode, choose **Load unpacked**, and select the `extension` folder.
5. Reload the Easy Plan tab.

## Diagnostics

In the page Console:

```js
await window.__NEXUS__.diagnostics()
await window.__NEXUS__.discoverAcquisition()
```

The discovery result lists configured strategies and sanitized resource metadata candidates. It does not expose or replay query strings, tickets, cookies, or credentials.

## Importing a model

Use **Open model in Nexus** and select a file you are authorized to use. Nexus identifies the format. JT decoding requires a compatible decoder adapter installed as `window.NexusJTDecoder`; without one, Nexus reports the missing decoder rather than displaying fake geometry.

See `docs/ARCHITECTURE-0.4.md` for the acquisition design and decoder contract.

## Tests

```bash
node tests/multipart.test.cjs
node tests/discovery.test.cjs
node --check extension/content.js
node --check extension/nexus-renderer.js
node --check extension/nexus-discovery.js
node --check extension/nexus-acquisition.js
```

## Independent JT decoder work (0.4.1)

The `core/crates/nexus-jt` crate starts an independent Rust JT 10.5 container reader. It parses the 80-byte version field, byte-order marker, TOC offset, LSG GUID, TOC entries, segment attributes, and validates in-band segment headers and payload bounds. It intentionally rejects unsupported versions rather than guessing.

This is the first decoder layer, **not a complete JT geometry decoder**. It does not yet decode LSG graph elements, Shape LOD elements, quantized/compressed vertex arrays, normals, triangle topology, or assembly transforms. It also does not consume Siemens' observed `multijtsmultisegments` response as if it were a standalone JT file; that is a separate transport/acquisition adapter. The independent path begins with a standard authorized `.jt` file.

Run the Rust tests from `core/` with `cargo test -p nexus-jt` on a machine with the Rust toolchain installed.

## What is not complete

This is not yet a finished universal engine. It does not include a JT decoder or a Siemens-independent Teamcenter connector. The actual Siemens JT file/segment version and a licensed/validated decoder are required to decode real geometry. The current mesh renderer accepts triangle positions and optional indices; full JT assembly hierarchy, transforms, normals, materials, PMI, LOD, and streaming remain to be implemented. No licensing or authentication bypass is attempted.

## Component selection and tree synchronisation (experimental)

`extension/nexus-selection.js` adds a GPU color-ID picking pass for meshes uploaded to the Nexus renderer and a bidirectional selection bridge. A decoder adapter must preserve a stable Teamcenter occurrence identity on each mesh, for example:

```js
{
  id: "mesh-17",
  identity: { occurrenceUid: "<authorized-occurrence-uid>" },
  positions: new Float32Array([...]),
  indices: new Uint32Array([...])
}
```

The bridge looks for occurrence identifiers on tree nodes using `data-occurrence-uid`, `data-object-uid`, `data-uid`, `data-aw-uid`, or `data-model-object-uid`. A 3D selection is forwarded to the matching node's normal click handler; a tree selection highlights the corresponding Nexus mesh. The app-specific selector/identity contract must be verified against the deployed Teamcenter build. Nexus does not inspect or replay credentials/tickets.

Diagnostics: `window.__NEXUS__.diagnostics().selection`. Programmatic selection: `window.__NEXUS__.selectOccurrence("<uid>")`.

**Limitations:** the current JT reader still does not decode LSG/Shape LOD or produce real JT meshes. Therefore this selection path is implemented and testable with decoder-provided meshes, but cannot yet select real JT parts until the decoder supplies per-occurrence identities. The picking pass uses the current Nexus camera/model transform; per-instance assembly transforms and per-part scene transforms are the next renderer integration requirement. The Teamcenter tree attribute mapping is a configurable discovery assumption, not yet verified on the user's live Easy Plan build.


## 0.4.3 scene/selection increment
See `docs/IMPLEMENTATION-0.4.3.md` for implemented features and remaining JT/Siemens validation requirements.

## 0.4.8
Strict multipart byte-range reconstruction is available through `assembleCapturedJtFile()`. JT geometry decoding/rendering remains incomplete. See `README-0.4.8.md`.
\n\n## 0.4.9\nJT 10.4 container-header support added. This is not a geometry decoder or renderer; see `README-0.4.9.md`.\n

## 0.5.0 screenshot architecture integration
See `README-0.5.0.md` and `docs/SCREENSHOT-CODE-INTEGRATION.md`. A portable engine crate and separated JT module boundaries were added; full LSG/Shape-LOD decoding is still not implemented.


## 0.5.1 integration note

See `README-0.5.1.md` and `docs/INTEGRATION-0.5.1.md` for the screenshot-guided additions, validation results, and outstanding JT decoder work.
