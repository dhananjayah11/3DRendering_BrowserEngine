# Nexus 0.5.1 — screenshot-guided integration

This release consolidates the supplied 0.4.9 base project with the screenshot-visible
module layout and reconstructed adapter/test scaffolding. See
`docs/INTEGRATION-0.5.1.md` for exact provenance and limitations.

## Important
This is not a complete JT 10.4 geometry decoder. The current parser handles the
container header/TOC/segment boundaries. Real LSG, Shape LOD, codec/decompression,
assembly, PMI and full mesh-rendering validation require genuine JT fixtures and
a complete decoder implementation.
