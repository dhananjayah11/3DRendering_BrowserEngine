# Nexus 0.4.3 — Scene and Selection Integration

## Implemented in this increment
- Scene graph registry with parent validation, cycle detection, and world-transform composition.
- Mesh-to-occurrence identity propagation through the scene graph.
- GPU picking path now applies per-mesh world transforms.
- Multi-selection state, additive selection, clear selection, ambiguity reporting, and tree-node miss diagnostics.
- Bidirectional DOM selection bridge using observed identity attributes and the application's existing click handler. This is a best-effort adapter, not a verified Siemens public API.
- Deterministic identity candidate search; it does not guess when multiple occurrences match.
- Public test API: `window.__NEXUS__.loadScene(sceneData)`, `resolveIdentity(query)`, `selectOccurrence(uid)`, `clearSelection()`.

## Scene input contract
`sceneData.nodes` contains `{id,parent?,transform?,visible?,identity?,name?}`. Matrices are 16-element column-major arrays. `sceneData.meshes` contains `{id,nodeId,positions:Float32Array,indices?:Uint16Array|Uint32Array}`. Each mesh inherits the node's identity and composed world transform.

## Explicitly not complete
- This release does not decode JT LSG, Shape LOD, LZMA/compressed segments, quantized geometry, or JT geometry codecs.
- It cannot load a real JT file unless a compatible `window.NexusJTDecoder.decode(buffer)` adapter is supplied.
- Siemens tree identifiers and supported selection APIs have not been validated against the live Easy Plan deployment. DOM attributes are probed, not assumed to exist.
- AI-assisted discovery is not an autonomous AI agent. Candidate resolution here is deterministic and evidence-based.
- Camera interaction, hover highlighting, cross-browser certification, large-assembly performance, and end-to-end regression coverage remain.

## Security and correctness
No auth headers, cookies, signed tickets, or protected viewer endpoints are extracted or replayed. If occurrence identity is missing or ambiguous, selection reports unresolved rather than selecting a guessed component.
