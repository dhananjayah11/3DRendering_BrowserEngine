# Nexus 0.5.2 integration record

## Inputs
- Base: supplied `nexus-release-0.4.9-jt-10.4-container(2).zip`.
- Prior checkpoint: `nexus-release-0.5.1-integrated.zip`.
- Video archives: `Archive1.zip`, `Archive2.zip`, `Archive3(1).zip`.
- Earlier still-image code screenshots and project-tree photographs.

## Implemented changes
- Reconstructed `nexus-app/src/main.rs`: origin validation, site selection, platform data folder, Tao/Wry host, same-origin IPC, logging and origin tests.
- Added WebAssembly build/embedding in `nexus-app/build.rs`; requires `wasm-bindgen-cli` 0.2.131.
- Expanded `nexus-engine/src/page.js` with same-origin XHR/fetch metadata, query redaction, table/row helpers and Default Viewer draw cadence observation.
- Added a wasm-bindgen version export to `nexus-engine`.
- Added a normalized `nexus_jt::Model` boundary and container-only `decode`/`decode_with_threads`.
- Updated `jt_dump.rs` to report container/model diagnostics without fabricating meshes.
- Added a bounded saved-model codec and local cache in `nexus-knowledge`.
- Added `nexus-network::workmap` for row identity, hierarchy, file groups and transforms.
- Added `tests/page.test.cjs`, `tests/engine.test.cjs`, `tests/README.md`, updated Windows runners and extension version.
- Added a timestamp-ordered 65-video manifest and source audit.

## Validation performed
- 8 Node test files passed.
- 16 JavaScript files passed `node --check`.
- Extension manifest JSON parsed successfully.
- All 65 recovered MOV recordings were probed; 567 frames sampled and 85 selected frames OCR-reviewed.
- Rust compilation/unit tests were not run because `cargo` and `rustc` are not installed.
- Full WebView runtime and real JT model rendering were not tested.

## Remaining limitations
- 14 of 79 recordings were unavailable because Archive 1 was truncated.
- The full ~600-line Rust WebGL renderer and complete WASM `Engine` wrapper are not transcribed.
- `agent.rs` and `performance.rs` remain compact scaffolds.
- Network and knowledge modules are functional subsets, not exact 499-line/233-line transcriptions.
- JT LSG, Shape LOD, decompression, mesh topology, assembly transforms and PMI are not implemented/validated.
- Binary JT fixtures visible in the recordings were not included in the uploaded project archives.

See `docs/VIDEO-SOURCE-AUDIT.md` and `docs/REMAINING-RECONSTRUCTION.md` before use.
