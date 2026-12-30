# Nexus 0.5.1 integration record

## Inputs used
- `nexus-release-0.4.9-jt-10.4-container(2).zip` — authoritative base project.
- `untitled folder.zip` — first screenshot archive (HEIC photographs of code).
- `2nd.zip` — supplied second screenshot archive; its uploaded byte stream has a ZIP local-file header but no end-of-central-directory record, so it cannot be reliably enumerated as an archive. Extracted images available in the working session were used only as visual references.
- `3rd.zip` — third screenshot archive (HEIC photographs of code).
- Five additional project-tree photographs supplied in chat.

## Reconstructed/added paths
- `core/crates/nexus-network/{Cargo.toml,src/lib.rs,tests/map.rs}`
- `core/crates/nexus-knowledge/src/saved.rs`
- `core/crates/nexus-knowledge/examples/replay.rs`
- `core/crates/nexus-jt/examples/jt_dump.rs`
- `core/crates/nexus-jt/tests/decode.rs`
- `core/crates/nexus-app/build.rs`
- `core/crates/nexus-engine/src/page.js`
- `tests/reference/nexus-jt-decoder.js`
- `tests/{auto,decoder,mesh}.test.cjs`
- `tests/{harness,viewer}.html`
- root `HOW-TO.md`, `run.cmd`, `run.ps1`

These files are functional reconstructions based on the visible project tree and readable code context, not byte-for-byte copies of obscured source in photographs.

## Not supplied / not fabricated
The screenshots show `tests/reference/c211.jt` and `pmi_sample.jt`, but the actual binary JT fixtures were not provided as usable files. No fake fixture files are included.

## Validation limits
JavaScript syntax and smoke tests are run with Node.js. Rust tests require a working Rust/Cargo toolchain. JT LSG, Shape LOD, codec/decompression, assembly transforms, PMI interpretation and real-file mesh rendering remain unverified and are not represented as complete.
