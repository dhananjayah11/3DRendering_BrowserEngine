# Nexus 0.5.2 — video-guided reconstruction checkpoint

This package combines the supplied 0.4.9 base with code reconstructed from overlapping screenshots and 65 recovered screen recordings.

Validation: 8 Node test files passed; 16 JavaScript files passed syntax checks. Rust compilation, the WebView runtime and real JT rendering were not tested because Rust is unavailable here.

The full Rust WebGL renderer and WASM engine wrapper still need reconstruction. JT decoding remains container-only; LSG/Shape-LOD geometry and PMI are not implemented.

Read `docs/INTEGRATION-0.5.2.md`, `docs/VIDEO-SOURCE-AUDIT.md` and `docs/REMAINING-RECONSTRUCTION.md`.
