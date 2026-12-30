# Remaining reconstruction and verification

| Path | Current state | Remaining work |
|---|---|---|
| `core/crates/nexus-app/src/main.rs` | Reconstructed from overlapping screenshots | Compile and run on supported desktop OSes |
| `core/crates/nexus-app/build.rs` | WASM + wasm-bindgen embedding pipeline added | Verify nested Cargo build and WebView module loading |
| `core/crates/nexus-engine/src/lib.rs` | Existing engine API plus minimal WASM version export | Reconstruct the full WASM `Engine` wrapper visible in the recordings |
| `core/crates/nexus-engine/src/agent.rs` | Compact scaffold retained | Reconstruct the complete page/report/row/download workflow |
| `core/crates/nexus-engine/src/performance.rs` | Compact monitor retained | Reconstruct full Default Viewer timing and comparison logic |
| `core/crates/nexus-engine/src/renderer.rs` | Capability/status scaffold retained | Reconstruct the full Rust WebGL renderer, camera, mesh upload, edges, picking and annotation labels |
| `core/crates/nexus-engine/src/page.js` | Expanded page observer added | Verify against the full recording and a live Easy Plan page |
| `core/crates/nexus-network/src/workmap.rs` | Functional subset added | Reconcile all original JSON properties and incremental update paths |
| `core/crates/nexus-knowledge/src/{lib.rs,saved.rs}` | Functional cache and codec added | Compare exact original index/profile fields and test with real decoded meshes |
| `core/crates/nexus-jt` | Container model boundary and diagnostic example added | Implement/validate LSG, Shape LOD, decompression, topology, transforms and PMI |
| `extension/nexus-renderer.js` | Browser WebGL2 renderer retained | Verify actual decoder-produced mesh input |
| `extension/content.js` | Acquisition/diagnostics bridge retained | Verify target Easy Plan selectors and occurrence identity |

## Video review completion

- 79 actual MOV recordings were identified across the three archives.
- 65 complete recordings were recovered, timestamp-sorted and frame-sampled.
- 14 recordings from the truncated Archive 1 upload remain unavailable.

## Required runtime checks

The current environment has Node.js but no Rust toolchain. On a machine with Rust installed:

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131
cd core
cargo test --workspace
cd ..
cargo build --manifest-path core/crates/nexus-app/Cargo.toml --release
```

Then test the desktop host against an authorized Easy Plan instance. Confirm that the WASM module initializes, same-origin IPC updates the title/log, the Default Viewer remains untouched, and the renderer accepts only decoder-produced mesh data.

Passing JavaScript tests does not establish that the Rust host, WASM build or real JT decoding works.
