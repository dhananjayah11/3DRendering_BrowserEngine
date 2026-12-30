# Video source audit — Nexus 0.5.2

## Expected and recovered inventory

The three uploaded archives contain 79 actual MOV recordings after excluding Apple `__MACOSX/._*.MOV` metadata sidecars.

| Archive | Actual MOV recordings | Complete recordings recovered | Missing |
|---|---:|---:|---:|
| `Archive1.zip` | 21 | 7 | 14 |
| `Archive2.zip` | 32 | 32 | 0 |
| `Archive3(1).zip` | 26 | 26 | 0 |
| **Total** | **79** | **65** | **14** |

Archive 2 and Archive 3 passed ZIP integrity checks. Archive 1 is truncated at 256 MiB and has no end-of-central-directory record; seven complete MOV members were recovered from local ZIP records and verified with size/CRC checks. Fourteen Archive 1 recordings are not present as complete members in the available upload copy.

## Review method

- All 65 recovered recordings were probed with FFprobe.
- QuickTime creation timestamps were used as the primary ordering key; filenames were used as a fallback.
- 567 frames were sampled at one frame per second.
- OCR was run on 85 selected frames, including representative frames across the recording set and extra frames from longer source sequences.
- The CSV `video_manifest.csv` records the recovered files, timestamps, durations, sampled-frame counts and OCR-frame counts in chronological order.

This is a frame-sampled code review, not a claim that every frame of every recording was manually transcribed.

## Source areas identified in the recordings

The recordings show:
- `core/crates/nexus-app/src/main.rs`: site selection, origin validation, WebView setup, IPC and logging.
- `core/crates/nexus-engine/src/lib.rs`, `agent.rs`, `page.js`, `performance.rs`, `renderer.rs`: engine lifecycle, page observation, performance tracking and WebGL renderer.
- `core/crates/nexus-jt`: JT reader/segment utilities and `jt_dump.rs`.
- `core/crates/nexus-network/src/lib.rs`: application row/structure map and relationship tracking.
- `core/crates/nexus-knowledge/src/lib.rs` and `saved.rs`: local cache profiles and saved model copies.
- `extension/`: acquisition, multipart transfer bridge, engine, scene, selection, renderer and CSS.
- `tests/`: engine, multipart, decoder, discovery, mesh and scene tests.
- `docs/`: architecture, implementation, setup and how-to documentation.

## Changes made in this checkpoint

- Reconstructed the desktop host `main.rs` from overlapping code images.
- Added a WebAssembly/wasm-bindgen build and embedding pipeline in `nexus-app/build.rs`.
- Expanded `nexus-engine/src/page.js` into a same-origin request metadata and Default Viewer draw observer.
- Added a normalized JT `Model` boundary and a container-only `decode` entry point.
- Updated `jt_dump.rs` to report container/model diagnostics without inventing geometry.
- Added a bounded saved-model codec and opt-in local knowledge cache.
- Added a `nexus-network::workmap` module for row identity, hierarchy, file grouping and transform parsing.
- Added page-observer and engine-lifecycle tests; updated Windows test runners and extension version.

## Important limitations

The 14 unavailable Archive 1 recordings may contain additional source and are not reviewed.

The complete Rust WebGL renderer and full WASM `Engine` wrapper visible in the recordings are not yet transcribed. The current `agent.rs` and `performance.rs` are still compact scaffolds; the network and knowledge modules are functional subsets, not line-for-line copies of their full recorded implementations.

The built-in JT reader is still container-only. It validates header/TOC/segment boundaries and returns unread segment counts. It does not decode LSG hierarchy, Shape LOD geometry, compressed vertex/index streams, PMI, assembly transforms or real CAD surfaces. Multipart transport bytes are not geometry.

The recordings show JT fixture names including `c211.jt`, `pmi_sample.jt`, `sample.jt`, `RsevolXscbolt.jt` and `Scbolt.jt`, but the actual binary fixture bytes were not present in the supplied project ZIPs. No fake fixtures were created.

## Completing the remaining video review

Re-upload the 14 missing Archive 1 recordings directly or in smaller ZIPs (preferably below 100 MB), preserving the original filenames.
