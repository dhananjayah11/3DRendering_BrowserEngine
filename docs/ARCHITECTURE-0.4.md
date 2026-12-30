# Nexus 0.4 — acquisition-first architecture

## Implemented in this release

- `nexus-discovery.js`: strategy registry and discovery runner. Strategies must declare a probe and an acquire function. Built-in strategies cover user-selected files, configured official APIs, and configured authorized exports.
- Resource observation uses the browser Performance Resource Timing API and stores only origin/path metadata. Query strings and fragments are deliberately removed; resource timing does not expose response bodies.
- `nexus-acquisition.js`: local-file acquisition and conservative format identification for JT, STEP, STL and PDF.
- `nexus-multipart.js`: binary-safe MIME multipart/byteranges parser.
- `nexus-jt-pipeline.js`: validates decoder output and supports multipart-to-decoder handoff.
- `nexus-renderer.js`: uploads decoder-produced triangle meshes into Nexus-owned WebGL2 buffers and draws them green. The rotating cube remains only as an explicit test fallback when no mesh has been loaded.
- `content.js`: exposes diagnostics/discovery/import APIs and a user-selected-file button.

## Deliberate boundaries

Nexus does not scrape or replay signed tickets, cookies, authorization headers, or private viewer endpoints. Observed resource paths are evidence only, not permission to call them. Acquisition strategies execute only when explicitly configured and authorized.

A browser extension cannot universally inspect arbitrary response bodies from every application. The Performance API exposes resource metadata, not response bytes. Browser-specific adapters, official APIs, or user-authorized exports are needed where response access is unavailable.

## JT decoder contract

A decoder adapter must be installed as `window.NexusJTDecoder` before importing a JT file. It must implement:

```js
window.NexusJTDecoder = {
  async decode(arrayBuffer) {
    // Return an array of meshes:
    // [{ positions: Float32Array, indices?: Uint16Array|Uint32Array }]
  }
};
```

For a multipart response, use `NexusJTPipeline.decodeMultipart(arrayBuffer, contentType, adapter)` where the adapter's `decode(parts)` understands the exact JT segment/container version.

The current project does not include a JT decoder. JT is a complex, versioned format; a production decoder must come from a validated implementation with compatible licensing (for example, an appropriately licensed JT Open Toolkit integration or another independently validated decoder). Do not treat multipart bytes as meshes.

## Known renderer limitations

The current mesh renderer accepts triangle positions and optional indices. It does not yet implement JT assembly hierarchy, per-part transforms, normals, materials, PMI, LOD, tessellation, or progressive segment streaming. These require decoder output extensions and scene graph work.

## Validation

Run:

```bash
node tests/multipart.test.cjs
node tests/discovery.test.cjs
node --check extension/content.js
node --check extension/nexus-renderer.js
node --check extension/nexus-discovery.js
node --check extension/nexus-acquisition.js
```
