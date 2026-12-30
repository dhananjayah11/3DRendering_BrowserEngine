# Nexus independent JT decoder roadmap

## Scope decision

Implement a native, independent JT reader in Rust. Initial target is JT 10.5 / JTIAP Edition 3 container structure. The browser extension remains a host/integration layer; it must not own the binary format implementation.

## Implemented in 0.4.1

- Header parsing: version string, byte order, TOC offset and root LSG segment GUID.
- TOC parsing with bounded entry counts and checked arithmetic.
- Segment ID, offset, length and type extraction.
- In-band segment header validation against TOC metadata.
- Segment payload slicing with bounds checks.
- Synthetic unit tests for the header, TOC, segment validation and truncation.

## Next decoder milestones

1. **Segment reader and decompression**: implement the exact compression flags and LZMA stream handling specified for the supported segment classes. Reject unknown algorithms.
2. **LSG parser**: decode logical element headers, object GUIDs/base types/object IDs, graph nodes, references, transforms, properties and late-loaded references. Preserve unknown object payloads safely for forward compatibility.
3. **Shape LOD parser**: decode supported tri-strip/polygon/primitive shape elements, quantization parameters, vertex coordinates, normals, indices and per-face attributes.
4. **Codec layer**: implement the format-defined bitlength/arithmetic coding and Deering normal codec; validate against reference fixtures and property-based tests.
5. **Scene graph**: resolve references, detect cycles, compose transforms, resolve shape/LOD nodes and create stable part instances.
6. **Renderer bridge**: emit normalized mesh buffers and scene nodes to the existing Nexus GPU renderer; initially force a diagnostic green material.
7. **Compatibility**: add additional JT versions and legacy segment types only after fixture-backed tests.

## Required fixtures

- Small, non-confidential JT 10.5 file with a single tessellated part.
- Multi-part assembly with instance transforms and at least two LODs.
- Files exercising LZMA-compressed LSG and quantized/compressed geometry.
- Expected bounds, node count, triangle count and transforms from a trusted independent reference.

## Acceptance criteria

A release must not claim JT support based only on a parsed header or TOC. For each supported profile, tests must prove: valid header/TOC; valid segment decompression; resolved LSG graph; decoded finite vertex coordinates; valid indices; expected bounds; and rendered geometry in Nexus-owned GPU buffers.

## Non-goals

- Do not call Siemens' viewer endpoints as the core decoder.
- Do not replay or fabricate file tickets.
- Do not bypass Teamcenter authorization or viewer licensing.
- Do not label unknown proprietary payloads as standard JT without format evidence.
